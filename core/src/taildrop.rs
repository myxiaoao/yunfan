//! Files that devices of the Tailscale network send to this Mac. The kernel takes them all by itself and keeps them
//! where only it can read, so they are brought to where the user looks for them.

use crate::api::Api;
use crate::kernel;
use crate::tailscale::{ask, command};
use crate::tr;
use anyhow::{Context, Result, bail};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// A file that waits at the kernel.
#[derive(Debug, Clone, PartialEq)]
pub struct Received {
    /// Without a folder: the kernel takes no others.
    pub name: String,
    /// The device that sent it; empty for one from before the kernel started.
    pub from: String,
}

/// Whether a line of the kernel's log tells of a new one.
pub fn is_news(line: &str) -> bool {
    line.contains("taildrop: received ")
}

/// Those that are there as a whole.
pub fn list(binary: &Path, api: &Api) -> Result<Vec<Received>> {
    Ok(read_list(&ask(binary, api, &["taildrop", "list"])?))
}

fn read_list(text: &str) -> Vec<Received> {
    let file = |line: &str| {
        // From the end, as only a name can have a tab of its own.
        let mut parts = line.rsplitn(4, '\t');
        let (_at, from, _size, name) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        // A dash stands for nothing.
        Some(Received { name: name.to_owned(), from: if from == "-" { String::new() } else { from.to_owned() } })
    };
    text.lines().filter_map(file).collect()
}

/// Brings one into a folder, as a file of the user, and has the kernel forget it. Gives where it is now.
pub fn save(binary: &Path, api: &Api, file: &Received, folder: &Path) -> Result<PathBuf> {
    let (path, to) =
        create(folder, &file.name).with_context(|| tr!("无法写入 {}", "Could not write to {}", folder.display()))?;
    // The kernel's program can run as root, and what it creates would be root's.
    let fetch = || {
        let output = command(binary, api, &["taildrop", "get", "--", &file.name, "-"]).stdout(to).output()?;
        if !output.status.success() {
            bail!(kernel::fatal(&output.stderr));
        }
        ask(binary, api, &["taildrop", "delete", "--", &file.name]).map(drop)
    };
    // What the kernel still has comes again, and would be here twice.
    fetch().inspect_err(|_| drop(fs::remove_file(&path)))?;
    Ok(path)
}

/// A new file with this name, or with a number as the Finder has it when there is one.
fn create(folder: &Path, name: &str) -> std::io::Result<(PathBuf, File)> {
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    let names = std::iter::once(name.to_owned()).chain((2..).map(|n| format!("{stem} {n}{extension}")));
    for path in names.map(|name| folder.join(name)) {
        match File::create_new(&path) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            file => return file.map(|file| (path, file)),
        }
    }
    unreachable!("there always is another number")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn reads_what_waits() {
        let text = "a b.jpg\t1.20 MB\tphone\t2027-01-02 09:00\nx\ty.txt\t3 B\t-\t2027-01-02 08:00\n";
        let file = |name: &str, from: &str| Received { name: name.into(), from: from.into() };
        assert_eq!(read_list(text), [file("a b.jpg", "phone"), file("x\ty.txt", "")]);
        assert!(read_list("").is_empty());
        assert!(is_news("endpoint/tailscale[TAILSCALE]: taildrop: received a.jpg (5 bytes) from phone"));
        assert!(!is_news("inbound/mixed[mixed]: inbound connection to taildrop.example:443"));
    }

    #[test]
    fn brings_each_file_once() {
        let dir = tempfile::tempdir().unwrap();
        let (binary, folder) = (dir.path().join("sing-box"), dir.path().join("Downloads"));
        fs::create_dir(&folder).unwrap();
        // It gives what it is asked for, and deletes only as long as there is no file `stuck`.
        let script = "#!/bin/sh\ncd \"${0%/*}\"\n[ \"$5\" = -- ] || exit 2\ncase $4 in\n\
            get) printf 'of %s' \"$6\" ;;\ndelete) [ ! -e stuck ] && printf '%s\\n' \"$6\" >> deleted ;;\nesac\n";
        fs::write(&binary, script).unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
        let api = Api { port: 1, secret: String::new() };
        let bring = |name: &str| save(&binary, &api, &Received { name: name.into(), from: String::new() }, &folder);
        let name = |path: PathBuf| path.file_name().unwrap().to_str().unwrap().to_owned();
        let saved: Vec<String> =
            ["a.jpg", "a.jpg", "a.jpg", "-n", ".env", ".env"].map(|n| name(bring(n).unwrap())).into();
        assert_eq!(saved, ["a.jpg", "a 2.jpg", "a 3.jpg", "-n", ".env", ".env 2"]);
        assert_eq!(fs::read_to_string(folder.join("a 2.jpg")).unwrap(), "of a.jpg");
        assert_eq!(fs::read_to_string(dir.path().join("deleted")).unwrap().lines().count(), 6);
        // One that stays at the kernel is not here as well.
        fs::write(dir.path().join("stuck"), "").unwrap();
        assert!(bring("b.jpg").is_err() && !folder.join("b.jpg").exists());
        assert!(
            save(&binary, &api, &Received { name: "c".into(), from: String::new() }, Path::new("/nowhere")).is_err()
        );
    }
}
