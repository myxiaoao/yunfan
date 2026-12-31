//! The kernel's log file.

use crate::traffic::date;
use anyhow::Result;
use fancy_regex::Regex;
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

const FILE: &str = "kernel.log";
/// How long files of earlier runs are kept, and how large all of them may be: a day of many restarts is
/// not to push out the one before.
const KEPT_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const KEPT_SIZE: u64 = 25 << 20;
/// The kernel logs every connection, so the file is kept from growing without end.
const MAX_SIZE: u64 = 5 << 20;
/// The lines at the start of a file, one of which has a date.
const FEW: usize = 50;
const TAIL_SIZE: u64 = 256 << 10;
/// The warnings and errors of earlier files. A day of many connections pushes out the files, but not these.
const PROBLEMS_FILE: &str = "problems.log";
const MAX_PROBLEMS_SIZE: usize = 10 << 20;
const PROBLEMS: [&str; 4] = ["WARN", "ERROR", "FATAL", "PANIC"];
/// What a connection says that this Mac itself closed, as all are after a sleep: no problem.
const CLOSED_HERE: &str = "use of closed network connection";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    /// `YYYY-MM-DD`, empty when the line has none.
    pub date: String,
    /// `HH:MM:SS`, empty when the line has none.
    pub time: String,
    pub level: String,
    /// The number of the connection it is about, which all its lines have. Empty when it is about none.
    pub id: String,
    /// How long that connection had been there, as `4.5s`.
    pub after: String,
    pub message: String,
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// The file of an earlier run, 1 for the one before this.
fn earlier(dir: &Path, age: usize) -> PathBuf {
    dir.join(format!("kernel.{age}.log"))
}

/// All there are, the oldest first.
pub fn files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = (1..).map(|age| earlier(dir, age)).take_while(|f| f.exists()).collect();
    files.reverse();
    files.extend(Some(path(dir)).filter(|f| f.exists()));
    files
}

/// Makes room for one more earlier file, and lets go of those that are too old or too much.
fn shift(dir: &Path) -> Result<()> {
    let last = (1..).take_while(|age| earlier(dir, *age).exists()).last().unwrap_or(0);
    let mut size = fs::metadata(path(dir)).map_or(0, |m| m.len());
    let mut kept = 0;
    for age in 1..=last {
        let file = fs::metadata(earlier(dir, age))?;
        size += file.len();
        if size > KEPT_SIZE || file.modified()?.elapsed().is_ok_and(|ago| ago > KEPT_FOR) {
            break;
        }
        kept = age;
    }
    (kept + 1..=last).try_for_each(|age| fs::remove_file(earlier(dir, age)))?;
    (1..=kept).rev().try_for_each(|age| fs::rename(earlier(dir, age), earlier(dir, age + 1)))?;
    Ok(())
}

/// Starts a new file and keeps those before, which tell why earlier runs ended.
pub fn create(dir: &Path) -> Result<File> {
    if path(dir).exists() {
        keep_problems(dir)?;
        shift(dir)?;
        fs::rename(path(dir), earlier(dir, 1))?;
    }
    // Appending lets `trim` empty the file while the kernel writes to it.
    Ok(OpenOptions::new().create(true).append(true).open(path(dir))?)
}

/// Takes out what is older than a week, from the app's own log too. What the kernel writes to is only put
/// aside when it begins that long ago, and is cut then.
pub fn expire(dir: &Path) -> Result<()> {
    let days = KEPT_FOR.as_secs() / (24 * 60 * 60);
    expire_before(dir, &date(days as u32))
}

fn expire_before(dir: &Path, first: &str) -> Result<()> {
    let is_old = |line: &str| Some(parse(line).date).filter(|d| !d.is_empty()).map(|d| d.as_str() < first);
    let begins_old = |file: &Path| -> Result<bool> {
        let lines = BufReader::new(File::open(file)?).lines().map_while(std::result::Result::ok);
        Ok(lines.take(FEW).find_map(|l| is_old(&l)).unwrap_or(false))
    };
    if path(dir).exists() && begins_old(&path(dir))? {
        put_aside(dir)?;
    }
    let own = [PROBLEMS_FILE, crate::journal::FILE].map(|name| dir.join(name));
    let all = (1..).map(|age| earlier(dir, age)).take_while(|f| f.exists()).chain(own);
    for file in all.collect::<Vec<_>>() {
        if !file.exists() || !begins_old(&file)? {
            continue;
        }
        let text = end_of(&file, u64::MAX)?;
        // They are in order. One without a date goes with that before it.
        let kept: Vec<&str> = text.lines().skip_while(|l| is_old(l) != Some(false)).collect();
        let modified = fs::metadata(&file)?.modified()?;
        fs::write(&file, kept.iter().flat_map(|l| [l, "\n"]).collect::<String>())?;
        File::options().write(true).open(&file)?.set_modified(modified)?;
    }
    Ok(())
}

/// How far the kernel's file goes now.
pub fn size(dir: &Path) -> u64 {
    fs::metadata(path(dir)).map_or(0, |m| m.len())
}

/// What the kernel says since `from` of reading its config again: that it did, or why it did not. `None`
/// before it says so.
pub fn reloaded(dir: &Path, from: u64) -> Option<std::result::Result<(), String>> {
    let now = size(dir);
    // The file may have been emptied meanwhile.
    // With the end of the line before it, or the first line would be taken for half of one.
    let text = end_of(&path(dir), if now < from { now } else { now - from + 1 }).ok()?;
    text.lines().rev().map(parse).find_map(|line| match line.message {
        m if m.starts_with("sing-box started") => Some(Ok(())),
        m => m.strip_prefix("reload service: ").map(|why| Err(why.to_owned())),
    })
}

pub fn trim(dir: &Path) -> Result<()> {
    if fs::metadata(path(dir))?.len() > MAX_SIZE { put_aside(dir) } else { Ok(()) }
}

/// Empties the file that the kernel writes to, and keeps what was in it.
fn put_aside(dir: &Path) -> Result<()> {
    keep_problems(dir)?;
    shift(dir)?;
    fs::copy(path(dir), earlier(dir, 1))?;
    Ok(OpenOptions::new().write(true).open(path(dir))?.set_len(0)?)
}

/// The last lines, oldest first.
pub fn tail(dir: &Path, limit: usize) -> Result<Vec<Line>> {
    Ok(last(end_of(&path(dir), TAIL_SIZE)?.lines(), limit))
}

/// What a search finds in whole lines, with their date, level and number: `error -apple` is what has the one
/// word and not the other. The same as in `search.ts`.
pub struct Search(Vec<(Regex, bool)>);

impl Search {
    pub fn new(text: &str) -> Self {
        let word = |word: &str| {
            let (word, is_wanted) = word.strip_prefix('-').map_or((word, true), |rest| (rest, false));
            let pattern = Regex::new(&format!("(?i){}", fancy_regex::escape(word))).expect("valid pattern");
            (!word.is_empty()).then_some((pattern, is_wanted))
        };
        Self(text.split_whitespace().filter_map(word).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn finds(&self, line: &str) -> bool {
        self.0.iter().all(|(word, is_wanted)| word.is_match(line).unwrap_or(false) == *is_wanted)
    }
}

/// The last lines of all files that a search finds, oldest first.
pub fn search(dir: &Path, search: &Search, limit: usize) -> Result<Vec<Line>> {
    if search.is_empty() {
        return tail(dir, limit);
    }
    let mut found = vec![];
    for file in files(dir).iter().rev() {
        let text = end_of(file, u64::MAX)?;
        let lines = text.lines().rev().filter(|l| search.finds(l));
        found.extend(lines.take(limit - found.len()).map(|l| parse(&hide(l))));
        if found.len() == limit {
            break;
        }
    }
    found.reverse();
    Ok(found)
}

/// The number that the last connection from this address and port has in the log.
pub fn number_of(dir: &Path, source: &str) -> Result<Option<String>> {
    let end = format!("connection from {source}");
    for file in files(dir).iter().rev() {
        if let Some(line) = end_of(file, u64::MAX)?.lines().rev().find(|l| l.ends_with(&end)) {
            return Ok(Some(parse(line).id).filter(|id| !id.is_empty()));
        }
    }
    Ok(None)
}

/// The last warnings and errors that a search finds, those of earlier files included, oldest first.
pub fn problems(dir: &Path, search: &Search, limit: usize) -> Result<Vec<Line>> {
    let size = if search.is_empty() { TAIL_SIZE } else { u64::MAX };
    let text = end_of(&dir.join(PROBLEMS_FILE), size)? + &problems_in(&path(dir))?;
    // Those that closed here were kept by earlier versions.
    let is_wanted = |l: &&str| !l.contains(CLOSED_HERE) && search.finds(l);
    Ok(last(text.lines().filter(is_wanted), limit))
}

pub(crate) fn last<'a>(lines: impl Iterator<Item = &'a str>, limit: usize) -> Vec<Line> {
    let lines: Vec<&str> = lines.filter(|l| !l.is_empty()).collect();
    lines[lines.len().saturating_sub(limit)..].iter().map(|l| parse(&hide(l))).collect()
}

/// The whole lines in the last `size` bytes; nothing of a file that is not there.
pub(crate) fn end_of(path: &Path, size: u64) -> Result<String> {
    if !path.exists() {
        return Ok(String::new());
    }
    let mut file = File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(size);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = vec![];
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    // Reading from the middle of the file starts in the middle of a line.
    let whole = if start > 0 { text.split_once('\n').map_or("", |(_, rest)| rest) } else { &text };
    Ok(whole.to_owned())
}

/// A problem that repeats is there once an hour, or one program that keeps trying hides the rest.
fn problems_in(path: &Path) -> Result<String> {
    // The level is the first word, or follows the zone, the date and the time.
    let is_bad = |l: &str| l.split(' ').take(4).any(|word| PROBLEMS.iter().any(|p| word.starts_with(p)));
    let is_problem = |l: &&str| is_bad(l) && !l.contains(CLOSED_HERE);
    let mut seen = HashSet::new();
    let mut is_new = |l: &&str| {
        let line = parse(l);
        seen.insert((line.date, line.time.split(':').next().map(str::to_owned), line.message))
    };
    Ok(end_of(path, u64::MAX)?.lines().filter(is_problem).filter(|l| is_new(l)).flat_map(|l| [l, "\n"]).collect())
}

/// Moves the problems of the file that is about to go to the one that stays.
fn keep_problems(dir: &Path) -> Result<()> {
    let file = dir.join(PROBLEMS_FILE);
    let new = problems_in(&path(dir))?;
    if fs::metadata(&file).is_ok_and(|m| m.len() as usize + new.len() > MAX_PROBLEMS_SIZE) {
        fs::write(&file, end_of(&file, MAX_PROBLEMS_SIZE as u64 / 2)?)?;
    }
    OpenOptions::new().create(true).append(true).open(&file)?.write_all(new.as_bytes())?;
    Ok(())
}

/// A text without what gives access: people paste logs where others read them. Of a web address only
/// the host stays, as the rest of a subscription's is its password.
pub fn hide(text: &str) -> String {
    static SECRETS: LazyLock<[(Regex, &str); 5]> = LazyLock::new(|| {
        [
            (r"(?i)(\b[a-z][a-z0-9+.-]*://)[^\s/@]+@", "$1…@"),
            // Of a node the password may have a slash in it. In the address of a page an `@` can come later, too.
            (r"(?i)(\b(?!https?:)[a-z][a-z0-9+.-]*://)[^\s@]+@", "$1…@"),
            (r#"(?i)(\bhttps?://[^\s/"'?#]+)[/?#][^\s"']+"#, "$1/…"),
            (r"(?i)\b[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}\b", "…"),
            (r#"(?i)\b((?:password|passwd|token|secret|uuid|private_key|auth)["']?\s*[=:]\s*["']?)[^\s"',&]+"#, "$1…"),
        ]
        .map(|(pattern, shown)| (Regex::new(pattern).expect("valid pattern"), shown))
    });
    SECRETS.iter().fold(text.to_owned(), |text, (pattern, shown)| pattern.replace_all(&text, *shown).into_owned())
}

/// A text to show to strangers: without what gives access, and without names of the user's own, addresses and
/// domains, which tell where they go.
pub fn scrub(text: &str, names: &[String]) -> String {
    static PRIVATE: LazyLock<[(Regex, &str); 8]> = LazyLock::new(|| {
        [
            // Also of nodes that are gone by now, whose names nobody can look for.
            (r"(outbound/[\w-]+)\[.*?\](?=:|$)", "$1[…]"),
            // The app has names it was given in quotes.
            (r"「[^」]*」|“[^”]*”", "“…”"),
            (r"/Users/[^/\s]+", "~"),
            (r"\b\d{1,3}(?:\.\d{1,3}){3}\b", "<ip>"),
            // Four parts at least, as a time has three.
            (r"(?i)\b[0-9a-f:]*::[0-9a-f:]+|(?:\b[0-9a-f]{1,4}:){3,}[0-9a-f:]*", "<ip>"),
            (r"(?i)\b[\w.+-]+@[\w-]+(?:\.[\w-]+)+", "<mail>"),
            (r"(?i)\b(?:[\w-]+\.)+(?<!Yunfan\.)(?!(?:json|log|srs|db)\b)[a-z][a-z0-9-]+\b", "<host>"),
            // The port at this end is another each time.
            (r"<ip>\]?:\d+->", "<ip>->"),
        ]
        .map(|(pattern, shown)| (Regex::new(pattern).expect("valid pattern"), shown))
    });
    let mut names: Vec<&String> = names.iter().filter(|n| !n.trim().is_empty()).collect();
    // One may be a part of another.
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let text = names.iter().fold(hide(text), |text, name| text.replace(name.as_str(), "…"));
    PRIVATE.iter().fold(text, |text, (pattern, shown)| pattern.replace_all(&text, *shown).into_owned())
}

/// `+0800 2026-01-02 03:04:05 INFO [123 4ms] message`, or `FATAL[0000] message` before the kernel
/// has read its config.
pub fn parse(line: &str) -> Line {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:\S+ (\S+) (\d\d:\d\d:\d\d) )?([A-Z]{4,5})(?:\[\d+\])? (?:\[(\d+) ([^\]]*)\] )?(.*)$")
            .expect("valid pattern")
    });
    let Ok(Some(found)) = PATTERN.captures(line) else {
        return Line { message: line.to_owned(), ..Line::default() };
    };
    let part = |i| found.get(i).map_or(String::new(), |m| m.as_str().to_owned());
    Line { date: part(1), time: part(2), level: part(3), id: part(4), after: part(5), message: part(6) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_strangers_nothing_of_the_user() {
        let names = ["Tokyo".to_owned(), "Main / Tokyo".to_owned(), String::new()];
        for (text, shown) in [
            (
                "open connection to www.a.example:443 using outbound/vless[Main / Tokyo]: dial tcp 192.0.2.1:443: i/o timeout",
                "open connection to <host>:443 using outbound/vless[…]: dial tcp <ip>:443: i/o timeout",
            ),
            (
                "using outbound/anytls[Gone / [HK] 01]: failed, outbound/direct[DIRECT]: outbound connection",
                "using outbound/anytls[…]: failed, outbound/direct[…]: outbound connection",
            ),
            ("dial tcp [2001:db8::1]:443, fe80::1 at 08:20:55", "dial tcp [<ip>]:443, <ip> at 08:20:55"),
            ("离开网络「公司」，恢复", "离开网络“…”，恢复"),
            ("read udp 192.0.2.1:50429->192.0.2.53:53: refused", "read udp <ip>-><ip>:53: refused"),
            ("/Users/me/Library/template.json of 1.14.11", "~/Library/template.json of 1.14.11"),
            ("me@mail.example from 02:00:5e:10:00:01", "<mail> from <ip>"),
            // Some domains end like programs.
            ("www.pay.app:443 by Yunfan.app, cache.db", "<host>:443 by Yunfan.app, cache.db"),
        ] {
            assert_eq!(scrub(text, &names), shown);
        }
    }

    #[test]
    fn parses_both_formats() {
        let line = parse("+0800 2026-01-02 03:04:05 INFO [123 4.5s] router: match");
        assert_eq!(line.date, "2026-01-02");
        assert_eq!(
            (line.time.as_str(), line.level.as_str(), line.message.as_str()),
            ("03:04:05", "INFO", "router: match")
        );
        assert_eq!((line.id.as_str(), line.after.as_str()), ("123", "4.5s"));
        let line = parse("FATAL[0000] start service: port in use");
        assert_eq!((line.level.as_str(), line.message.as_str()), ("FATAL", "start service: port in use"));
        assert_eq!(parse("goroutine 1 [running]:").message, "goroutine 1 [running]:");
    }

    #[test]
    fn finds_lines_in_all_files() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let line = |level: &str, rest: &str| format!("+0800 2026-01-02 03:04:05 {level} {rest}\n");
        let run = |lines: [String; 3]| create(dir).unwrap().write_all(lines.concat().as_bytes()).unwrap();
        run([
            line("INFO", "[7 0ms] inbound/tun[tun]: inbound connection from 198.18.0.1:5001"),
            line("INFO", "[8 0ms] inbound/tun[tun]: inbound connection from 198.18.0.1:5002"),
            line("ERROR", "[7 5.0s] connection: open connection to A.example:443: i/o timeout"),
        ]);
        run([
            line("INFO", "[9 0ms] inbound/tun[tun]: inbound connection from 198.18.0.1:50"),
            line("ERROR", "[9 1ms] connection: read tcp: use of closed network connection"),
            line("ERROR", "[9 2ms] connection: open connection to b.example:443: i/o timeout"),
        ]);
        let find = |text: &str, limit| -> Vec<String> {
            let found = search(dir, &Search::new(text), limit).unwrap();
            found.into_iter().map(|l| format!("{} {}", l.id, l.after)).collect()
        };
        assert_eq!(find("[7", 9), ["7 0ms", "7 5.0s"]);
        assert_eq!(find("error timeout", 9), ["7 5.0s", "9 2ms"]);
        assert_eq!(find("error -b.example -closed", 9), ["7 5.0s"]);
        assert_eq!(find("a.EXAMPLE", 9), ["7 5.0s"]);
        assert_eq!(find("2026-01-02", 4).len(), 4);
        assert_eq!(find("inbound", 2), ["8 0ms", "9 0ms"]);
        assert!(find("*", 9).is_empty());
        // Without words it is the end of the last file.
        assert_eq!(find(" - ", 9).len(), 3);

        assert_eq!(number_of(dir, "198.18.0.1:5001").unwrap().as_deref(), Some("7"));
        assert_eq!(number_of(dir, "198.18.0.1:500").unwrap(), None);

        let bad = |text: &str| problems(dir, &Search::new(text), 9).unwrap().into_iter().map(|l| l.id);
        assert_eq!(bad("").collect::<Vec<_>>(), ["7", "9"]);
        assert_eq!(bad("b.example").collect::<Vec<_>>(), ["9"]);
    }

    #[test]
    fn hides_what_gives_access() {
        for (text, shown) in [
            (r#"Get "https://a.example/s/abc?t=1": EOF"#, r#"Get "https://a.example/…": EOF"#),
            ("https://a.example?token=1 failed", "https://a.example/… failed"),
            ("https://a.example:2096/?key=abc", "https://a.example:2096/…"),
            ("https://a.example//s/abc", "https://a.example/…"),
            ("HTTPS://A.example/s/abc", "HTTPS://A.example/…"),
            ("https://a.example/@me", "https://a.example/…"),
            ("socks5://me:pw@a.example:1080", "socks5://…@a.example:1080"),
            ("trojan://p/w@a.example:1080", "trojan://…@a.example:1080"),
            ("user 01234567-89ab-cdef-0123-456789abcdef unknown", "user … unknown"),
            (r#"{"password": "pw", "port": 1}"#, r#"{"password": "…", "port": 1}"#),
        ] {
            assert_eq!(hide(text), shown);
        }
        for plain in
            ["outbound connection to a.example:443", "rule_set=own-1a2b-3 => route(PROXY)", "https://a.example/ ok"]
        {
            assert_eq!(hide(plain), plain);
        }
    }

    #[test]
    fn keeps_problems_when_the_files_are_gone() {
        const RUNS: usize = 7;
        let dir = tempfile::tempdir().unwrap();
        assert!(problems(dir.path(), &Search::new(""), 9).unwrap().is_empty());
        for run in 0..RUNS {
            let mut file = create(dir.path()).unwrap();
            writeln!(file, "+0800 2026-01-02 03:04:05 INFO [1 0ms] outbound to ERROR.example").unwrap();
            writeln!(file, "+0800 2026-01-02 03:04:05 ERROR [1 0ms] run {run}").unwrap();
            writeln!(file, "+0800 2026-01-02 03:59:05 ERROR [2 9ms] run {run}").unwrap();
            let _ = fs::remove_file(earlier(dir.path(), 1));
        }
        let found: Vec<_> = problems(dir.path(), &Search::new(""), 9).unwrap().into_iter().map(|l| l.message).collect();
        assert_eq!(found, (0..RUNS).map(|run| format!("run {run}")).collect::<Vec<_>>());

        let mut file = create(dir.path()).unwrap();
        writeln!(file, "+0800 2026-01-02 04:00:00 ERROR [2 9ms] run 6").unwrap();
        assert_eq!(problems(dir.path(), &Search::new(""), 9).unwrap().len(), RUNS + 1);

        let old = format!("ERROR[0000] old\n{}", "ERROR[0000] line\n".repeat(MAX_PROBLEMS_SIZE / 17));
        fs::write(dir.path().join(PROBLEMS_FILE), old).unwrap();
        create(dir.path()).unwrap();
        let kept = fs::read_to_string(dir.path().join(PROBLEMS_FILE)).unwrap();
        assert!(kept.len() < MAX_PROBLEMS_SIZE * 6 / 10 && kept.starts_with("ERROR[0000] line\n"));
        assert!(kept.trim_end().ends_with("run 6"));
    }

    #[test]
    fn lets_go_of_what_is_older_than_a_week() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let line = |day: u32| format!("+0800 2026-01-{day:02} 03:04:05 ERROR [1 0ms] day {day}\n");
        let text = format!("FATAL[0000] none\n{}FATAL[0000] with 3\n{}{}", line(3), line(8), line(9));
        for name in [FILE, crate::journal::FILE] {
            fs::write(dir.join(name), &text).unwrap();
        }
        let mut kernel = OpenOptions::new().append(true).open(path(dir)).unwrap();
        expire_before(dir, "2026-01-08").unwrap();
        writeln!(kernel, "INFO[0000] goes on").unwrap();
        assert_eq!(fs::read_to_string(path(dir)).unwrap(), "INFO[0000] goes on\n");
        for file in [earlier(dir, 1), dir.join(crate::journal::FILE)] {
            assert_eq!(fs::read_to_string(file).unwrap(), line(8) + &line(9));
        }
        assert!(!fs::read_to_string(dir.join(PROBLEMS_FILE)).unwrap().contains("day 3"));
    }

    #[test]
    fn tells_what_came_of_reading_the_config_again() {
        let dir = tempfile::tempdir().unwrap();
        let mut file = create(dir.path()).unwrap();
        assert_eq!(reloaded(dir.path(), 0), None);
        writeln!(file, "+0800 2026-01-02 03:04:05 INFO sing-box started (0.00s)").unwrap();
        let from = size(dir.path());
        assert_eq!((reloaded(dir.path(), 0), reloaded(dir.path(), from)), (Some(Ok(())), None));
        writeln!(file, "ERROR[0003] reload service: no such thing").unwrap();
        assert_eq!(reloaded(dir.path(), from), Some(Err("no such thing".into())));
        writeln!(file, "+0800 2026-01-02 03:04:09 INFO sing-box started (0.00s)").unwrap();
        assert_eq!(reloaded(dir.path(), from), Some(Ok(())));
    }

    #[test]
    fn keeps_the_last_runs_and_a_bounded_file() {
        let dir = tempfile::tempdir().unwrap();
        writeln!(create(dir.path()).unwrap(), "INFO[0000] first run").unwrap();
        let mut file = create(dir.path()).unwrap();
        assert!(fs::read_to_string(earlier(dir.path(), 1)).unwrap().contains("first run"));

        for i in 0..5 {
            writeln!(file, "INFO[0000] line {i}").unwrap();
        }
        let last: Vec<_> = tail(dir.path(), 2).unwrap().into_iter().map(|l| l.message).collect();
        assert_eq!(last, ["line 3", "line 4"]);

        file.write_all(&vec![b'x'; MAX_SIZE as usize]).unwrap();
        trim(dir.path()).unwrap();
        writeln!(file, "INFO[0000] after").unwrap();
        assert_eq!(fs::read_to_string(path(dir.path())).unwrap(), "INFO[0000] after\n");
        assert!(fs::read_to_string(earlier(dir.path(), 2)).unwrap().contains("first run"));
        // Restarts alone push nothing out.
        for _ in 0..20 {
            create(dir.path()).unwrap();
        }
        assert!(fs::read_to_string(earlier(dir.path(), 22)).unwrap().contains("first run"));
        // Neither age nor size is without end.
        let old = File::options().write(true).open(earlier(dir.path(), 22)).unwrap();
        old.set_modified(std::time::SystemTime::now() - KEPT_FOR * 2).unwrap();
        create(dir.path()).unwrap();
        assert!(earlier(dir.path(), 22).exists() && !earlier(dir.path(), 23).exists());
        File::options().write(true).open(earlier(dir.path(), 3)).unwrap().set_len(KEPT_SIZE + 1).unwrap();
        create(dir.path()).unwrap();
        assert!(earlier(dir.path(), 3).exists() && !earlier(dir.path(), 4).exists());
    }
}
