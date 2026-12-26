//! What tells an AI tool how to use the command well.

use anyhow::{Context, Result, bail};
use core_lib::tr;
use std::fs;
use std::path::{Path, PathBuf};

pub const TEXT: &str = include_str!("../skill/SKILL.md");
/// The folders in the user's own where tools look for skills.
const TOOLS: [&str; 2] = [".claude", ".codex"];

/// Puts it where the tools on this Mac look, and gives the places.
pub fn install(home: &Path) -> Result<Vec<PathBuf>> {
    let folders: Vec<PathBuf> = TOOLS.iter().map(|t| home.join(t)).filter(|t| t.is_dir()).collect();
    if folders.is_empty() {
        bail!(tr!(
            "没有找到 Claude Code 或 Codex。用 yunfan skill 查看内容，自己放到需要的位置",
            "Claude Code and Codex were not found. See the text with yunfan skill and put it where you need it"
        ));
    }
    let mut places = vec![];
    for folder in folders {
        let place = folder.join("skills/yunfan/SKILL.md");
        fs::create_dir_all(place.parent().context(tr!("没有目录", "There is no folder"))?)?;
        fs::write(&place, TEXT)?;
        places.push(place);
    }
    Ok(places)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_lib::agent::TOOLS;

    #[test]
    fn goes_to_the_tools_that_are_there() {
        let home = tempfile::tempdir().unwrap();
        assert!(install(home.path()).is_err());
        fs::create_dir(home.path().join(".claude")).unwrap();
        for _ in 0..2 {
            assert_eq!(install(home.path()).unwrap(), [home.path().join(".claude/skills/yunfan/SKILL.md")]);
        }
        assert!(!home.path().join(".codex").exists());
    }

    #[test]
    fn names_only_commands_that_exist() {
        let known = |name: &str| name == "help" || TOOLS.iter().any(|t| t.name.replace('_', "-") == name);
        let named = TEXT.split("`yunfan ").skip(1).filter_map(|t| t.split([' ', '`']).next());
        for name in named {
            assert!(known(name), "{name}");
        }
    }
}
