//! What other programs may ask of the running app, and how: a line of JSON over a socket in the
//! app's folder, answered by another. The command line and the MCP server are both on this.

use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

pub const SOCKET: &str = "agent.sock";
/// The word with which the app has the command go back to the app before, when an update of it does not open.
/// After it come the data folder, the place of the app, its copy, and the process of the app before.
pub const GUARD: &str = "guard-update";
/// The word with which the app has the command give the system's network settings back as it quits.
pub const RELEASE: &str = "release-system";

/// What the user lets other programs do.
#[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    #[default]
    Off,
    Read,
    Control,
}

pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    pub needs: Access,
    pub arguments: &'static [Argument],
}

/// Those that open connections, also to an address the caller names, which could carry something out in it.
pub const REACHES_OUT: [&str; 5] = ["lookup", "compare", "check_network", "check_services", "test_delays"];

/// The name, the type, whether it can be left out, and what it is.
pub type Argument = (&'static str, &'static str, bool, &'static str);

/// Lets a change be looked at first. What it says comes from the code that then makes the change.
const DRY_RUN: Argument = ("dry_run", "boolean", true, "Only say what would change, and change nothing");

/// What `edit_rules` takes, one object to a change.
const CHANGES: &str = "The changes, made in this order, each an object with `op` and: \
     note {id, note}; target {id, target}; match {id, kind, value}; move {id, before: id, or left out for the end}; \
     group {id, group}; remove {id}; add {kind, value, target, note?, group?}; describe_group {name, detail}; \
     add_set {name, url or lines}; set_url {name, url}; set_lines {name, lines}; remove_set {name}. \
     Ids are those `rules` gave before any of the changes. `lines` has one to a line: `+.example.com` with its \
     subdomains, `example.com` alone, `10.0.0.0/8`, `DOMAIN-KEYWORD,ads`, `DST-PORT,443`, `PROCESS-NAME,curl`, `# comment`.";

/// Nothing here gives away a subscription's address or a password, stops the kernel or changes a setting.
/// Only `edit_rules` can remove something, and only once the user agreed to it in the app.
pub const TOOLS: &[Tool] = &[
    Tool {
        name: "status",
        about: "Whether the proxy runs, its mode, the node most traffic goes through and its delay, the local port, and `ports`: more local ports, each with a way of its own that no rule or mode changes.",
        needs: Access::Read,
        arguments: &[],
    },
    Tool {
        name: "nodes",
        about: "The policy groups with their members, the one in use, and each delay in milliseconds (0: no answer).",
        needs: Access::Read,
        arguments: &[],
    },
    Tool {
        name: "test_delays",
        about: "Tests the delay of the nodes of one group, or of all, and returns the groups as `nodes` does.",
        needs: Access::Read,
        arguments: &[("group", "string", true, "The group; all without it")],
    },
    Tool {
        name: "lookup",
        about: "Which routing rule a domain, URL or IP address meets, and the way from there to a node.",
        needs: Access::Read,
        arguments: &[("address", "string", false, "A domain, URL or IP address")],
    },
    Tool {
        name: "rules",
        about: "The routing rules in order; the first that matches decides. Each has the `id` that `edit_rules` takes, `hits` since `hits_since` (unix seconds), and `kind` and `value` as `add_rule` takes them, or null when it has more to it than `text` says. `groups` has what the user wrote about each group.",
        needs: Access::Read,
        arguments: &[("search", "string", true, "Only rules that have this text")],
    },
    Tool {
        name: "rule_sets",
        about: "The rule sets that rules can name: where each is downloaded from, how many rules use it, or what is in one the user wrote. With `address` only those that have it, which shows rules that overlap.",
        needs: Access::Read,
        arguments: &[("address", "string", true, "A domain or IP address")],
    },
    Tool {
        name: "usage",
        about: "Which programs opened connections to which hosts in the last days and the way they took, summed up from the log, the most frequent first. `REFUSED_OR_FAILED` never went out. The user allows this apart from the rest: it tells what they visit.",
        needs: Access::Read,
        arguments: &[
            ("days", "integer", true, "Today and the days before, in all (2, at most 7)"),
            ("search", "string", true, "Only those that have this text"),
            ("limit", "integer", true, "At most this many (100)"),
        ],
    },
    Tool {
        name: "compare",
        about: "Milliseconds until a host answers over HTTPS, directly and through the node in use. Null: no answer.",
        needs: Access::Read,
        arguments: &[("address", "string", false, "A domain or URL")],
    },
    Tool {
        name: "connections",
        about: "The open connections: destination, program, rule and the way they take.",
        needs: Access::Read,
        arguments: &[
            ("search", "string", true, "Only connections that have this text"),
            ("limit", "integer", true, "At most this many (50)"),
        ],
    },
    Tool {
        name: "traffic",
        about: "Bytes moved in the last days, by day, node and program.",
        needs: Access::Read,
        arguments: &[("days", "integer", true, "Today and the days before, in all (1)")],
    },
    Tool {
        name: "problems",
        about: "The last warnings and errors of the kernel.",
        needs: Access::Read,
        arguments: &[
            ("limit", "integer", true, "At most this many (50)"),
            ("search", "string", true, "Only lines that have these words, as a name, a date or a level"),
        ],
    },
    Tool {
        name: "check_network",
        about: "Whether the local network or the node in use is to blame for slow or lost connections.",
        needs: Access::Read,
        arguments: &[],
    },
    Tool {
        name: "services",
        about: "Where each node comes out (IP address, country and city) and which services take visitors from there, as last checked.",
        needs: Access::Read,
        arguments: &[],
    },
    Tool {
        name: "check_services",
        about: "Checks that anew through all nodes, which takes up to a minute. Do not repeat it often.",
        needs: Access::Read,
        arguments: &[],
    },
    Tool {
        name: "select",
        about: "Makes a policy group use another member. Connections through the one before are closed.",
        needs: Access::Control,
        arguments: &[
            ("group", "string", false, "The group"),
            ("member", "string", false, "A member of it, by its full name"),
            DRY_RUN,
        ],
    },
    Tool {
        name: "set_mode",
        about: "Changes the mode: `rule` follows the rules, `global` sends all through a node, `direct` none. Closes all connections.",
        needs: Access::Control,
        arguments: &[("mode", "string", false, "rule, global or direct"), DRY_RUN],
    },
    Tool {
        name: "add_rule",
        about: "Adds a routing rule before all others, or changes where the same one leads. A backup is kept.",
        needs: Access::Control,
        arguments: &[
            (
                "kind",
                "string",
                false,
                "domain_suffix, domain, domain_keyword, process_name (WeChat.app for a whole app), ip_cidr, port or rule_set",
            ),
            ("value", "string", false, "What it matches"),
            ("target", "string", false, "A policy group, DIRECT or REJECT"),
            ("note", "string", true, "Why it is there"),
            ("minutes", "integer", true, "Ends after this time; the rule that was there before then decides again"),
            ("group", "string", true, "The group to put it first in; before all others without it"),
            DRY_RUN,
        ],
    },
    Tool {
        name: "edit_rules",
        about: "Proposes changes of the rules, their groups and sets, all at once. Nothing changes until the user agrees in the app, which shows them the list; ask `proposal` what became of it. All are made or none, with one backup, and the user can undo them. `closes_connections` tells whether all connections end.",
        needs: Access::Control,
        arguments: &[
            ("changes", "array", false, CHANGES),
            ("reason", "string", false, "Why, in a sentence for the user, in their language"),
            DRY_RUN,
        ],
    },
    Tool {
        name: "proposal",
        about: "What became of the last `edit_rules`: `waiting` for the user, `applied`, `declined`, or `failed` with why.",
        needs: Access::Read,
        arguments: &[],
    },
];

pub fn tool(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

impl Tool {
    /// Refuses arguments that the schema does not have: a `dry_run` or an end that is not understood would be one that
    /// does not count.
    fn check(&self, arguments: &Value) -> Result<()> {
        for (name, value) in arguments.as_object().into_iter().flatten().filter(|(_, value)| !value.is_null()) {
            let Some((_, kind, ..)) = self.arguments.iter().find(|a| a.0 == name) else {
                bail!(tr!("没有参数 {name}", "No such argument: {name}"));
            };
            let fits = match *kind {
                "boolean" => value.is_boolean(),
                "integer" => value.is_u64(),
                "array" => value.is_array(),
                _ => value.is_string(),
            };
            if !fits {
                bail!(tr!("参数 {name} 的类型应为 {kind}", "Argument {name} must be of type {kind}"));
            }
        }
        Ok(())
    }

    /// Its arguments as a JSON schema.
    pub fn schema(&self) -> Value {
        let property = |(name, kind, _, about): &Argument| {
            let mut property = json!({ "type": kind, "description": about });
            if *kind == "array" {
                property["items"] = json!({ "type": "object" });
            }
            (name.to_string(), property)
        };
        let properties: serde_json::Map<String, Value> = self.arguments.iter().map(property).collect();
        let required: Vec<_> = self.arguments.iter().filter(|a| !a.2).map(|a| a.0).collect();
        json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Request {
    pub tool: String,
    #[serde(default)]
    pub arguments: Value,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Result(Value),
    Error(String),
}

/// The `id` of `nsh.json`, which names the folder.
pub(crate) const APP: &str = "io.github.myxiaoao.yunfan";

/// The folder the app keeps its files in.
pub fn folder() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("YUNFAN_DIR") {
        return Ok(dir.into());
    }
    let home = std::env::var_os("HOME").context(tr!("没有 HOME", "HOME is not set"))?;
    Ok(PathBuf::from(home).join("Library/Application Support").join(APP))
}

/// Asks the running app.
pub fn ask(dir: &Path, tool: &str, arguments: Value) -> Result<Value> {
    let mut stream = UnixStream::connect(dir.join(SOCKET))
        .context(tr!("云帆没有运行，请先打开云帆", "Yunfan is not running. Open it first"))?;
    let request = Request { tool: tool.to_owned(), arguments };
    writeln!(stream, "{}", serde_json::to_string(&request)?)?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    match serde_json::from_str(&line).context(tr!("云帆没有回答", "Yunfan did not answer"))? {
        Reply::Result(value) => Ok(value),
        Reply::Error(error) => bail!(error),
    }
}

/// Reads one request and answers it, when `access` allows what it asks for.
pub fn answer(stream: UnixStream, access: Access, act: impl FnOnce(&str, &Value) -> Result<Value>) -> Result<()> {
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line)?;
    let reply = serve(&line, access, act).map_or_else(|e| Reply::Error(format!("{e:#}")), Reply::Result);
    writeln!(&stream, "{}", serde_json::to_string(&reply)?)?;
    Ok(())
}

fn serve(line: &str, access: Access, act: impl FnOnce(&str, &Value) -> Result<Value>) -> Result<Value> {
    let request: Request = serde_json::from_str(line).context(tr!("请求格式错误", "Malformed request"))?;
    if access == Access::Off {
        bail!(tr!(
            "没有开启。请在云帆的“设置 → 数据和工具 → 命令行和 AI 工具”中开启",
            "Access is off. Turn it on in Yunfan under “Settings → Data & Tools → Command line and AI tools”"
        ));
    }
    let tool = tool(&request.tool).with_context(|| tr!("没有这个操作：{}", "No such operation: {}", request.tool))?;
    // To look at a change needs no more than to look at anything else.
    let is_dry = tool.arguments.contains(&DRY_RUN) && request.arguments[DRY_RUN.0] == true;
    if tool.needs > access && !is_dry {
        bail!(tr!(
            "现在只能查看。要切换或修改，请在云帆的“设置 → 数据和工具 → 命令行和 AI 工具”中改为“可以查看和切换”",
            "Access is view only. To switch or change things, choose “View and switch” in Yunfan under “Settings → Data & Tools → Command line and AI tools”"
        ));
    }
    tool.check(&request.arguments)?;
    if let Some(missing) = tool.arguments.iter().find(|a| !a.2 && request.arguments[a.0].is_null()) {
        bail!(tr!("缺少参数 {}", "Missing argument {}", missing.0));
    }
    act(tool.name, &request.arguments)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_only_what_the_user_does() {
        let ask = |access, line: &str| serve(line, access, |tool, _| Ok(json!(tool))).map_err(|e| e.to_string());
        let (status, mode) = (r#"{"tool":"status"}"#, r#"{"tool":"set_mode","arguments":{"mode":"rule"}}"#);
        assert!(ask(Access::Off, status).unwrap_err().contains("没有开启"));
        assert_eq!(ask(Access::Read, status).unwrap(), "status");
        assert!(ask(Access::Read, mode).unwrap_err().contains("只能查看"));
        assert_eq!(ask(Access::Control, mode).unwrap(), "set_mode");
        let dry = r#"{"tool":"set_mode","arguments":{"mode":"rule","dry_run":true}}"#;
        assert_eq!(ask(Access::Read, dry).unwrap(), "set_mode");
        assert!(ask(Access::Off, dry).is_err());
        // Whatever is not understood changes nothing, rather than all but that.
        for wrong in [r#""dry_run":"true""#, r#""dry-run":true"#, r#""dry_run":1"#] {
            let line = format!(r#"{{"tool":"set_mode","arguments":{{"mode":"rule",{wrong}}}}}"#);
            assert!(ask(Access::Control, &line).unwrap_err().contains("dry"), "{wrong}");
        }
        let rule = |minutes: &str| {
            let rule = r#""kind":"domain","value":"a.example","target":"DIRECT""#;
            ask(Access::Control, &format!(r#"{{"tool":"add_rule","arguments":{{{rule},"minutes":{minutes}}}}}"#))
        };
        assert!(rule(r#""30""#).unwrap_err().contains("minutes") && rule("30").is_ok() && rule("null").is_ok());
        assert!(ask(Access::Control, r#"{"tool":"set_mode"}"#).unwrap_err().contains("mode"));
        assert!(ask(Access::Control, r#"{"tool":"stop"}"#).unwrap_err().contains("stop"));
    }

    #[test]
    fn looks_only_with_tools_that_know_how() {
        for tool in TOOLS.iter().filter(|t| t.needs > Access::Read) {
            assert!(tool.arguments.contains(&DRY_RUN), "{}", tool.name);
        }
    }

    #[test]
    fn asks_over_the_socket() {
        let dir = tempfile::tempdir().unwrap();
        assert!(super::ask(dir.path(), "status", json!({})).unwrap_err().to_string().contains("没有运行"));
        let listener = std::os::unix::net::UnixListener::bind(dir.path().join(SOCKET)).unwrap();
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let (stream, _) = listener.accept().unwrap();
                answer(stream, Access::Read, |_, a| Ok(a["address"].clone())).unwrap();
            }
        });
        assert_eq!(super::ask(dir.path(), "lookup", json!({ "address": "a.example" })).unwrap(), "a.example");
        assert!(super::ask(dir.path(), "select", json!({})).is_err());
        server.join().unwrap();
    }
}
