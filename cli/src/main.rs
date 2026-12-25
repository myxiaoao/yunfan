//! `yunfan`: what the app can be asked, from a terminal or by an AI tool.

mod http;
mod mcp;
mod skill;

use anyhow::{Context, Result, bail};
use core_lib::agent::{Argument, RELEASE, TOOLS, Tool, ask, folder, tool};
use serde_json::{Map, Value, json};

fn main() {
    if let Err(error) = run(std::env::args().skip(1).collect()) {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}

fn run(args: Vec<String>) -> Result<()> {
    let Some((command, values)) = args.split_first() else {
        println!("{}", help());
        return Ok(());
    };
    match command.as_str() {
        "help" | "--help" | "-h" => println!("{}", help()),
        "mcp" => mcp::serve(std::io::stdin().lock(), std::io::stdout().lock(), ask_app)?,
        "http" => {
            let port = values.first().map(|p| p.parse()).transpose().ok().context("端口应为 1 到 65535 的数字")?;
            http::run(port.unwrap_or(http::PORT), ask_app)?;
        }
        "skill" if values.first().is_some_and(|v| v == "install") => {
            let home = std::env::var_os("HOME").context("没有 HOME")?;
            skill::install(home.as_ref())?.iter().for_each(|place| println!("{}", place.display()));
        }
        // For the app alone, which has quit by then, so it is not in the help.
        RELEASE => {
            let [dir, app] = values else { bail!("缺少参数") };
            core_lib::takeover::give_back_after(dir.as_ref(), app.parse()?)?;
        }
        "skill" => print!("{}", skill::TEXT),
        name => {
            let name = name.replace('-', "_");
            let tool = tool(&name).with_context(|| format!("没有这个命令：{command}。用 yunfan help 查看全部命令"))?;
            let result = ask_app(tool.name, arguments(tool, values)?)?;
            println!("{}", serde_json::to_string_pretty(&result)?);
        }
    }
    Ok(())
}

fn ask_app(tool: &str, arguments: Value) -> Result<Value> {
    ask(&folder()?, tool, arguments)
}

/// The words after a command, in the order the tool names its arguments.
fn arguments(tool: &Tool, values: &[String]) -> Result<Value> {
    let (flags, values): (Vec<&String>, Vec<&String>) = values.iter().partition(|v| v.starts_with("--"));
    let (switches, words): (Vec<&Argument>, Vec<&Argument>) = tool.arguments.iter().partition(|a| a.1 == "boolean");
    if values.len() > words.len() {
        bail!("参数太多。用法：{}", usage(tool));
    }
    if let Some(missing) = words.iter().skip(values.len()).find(|a| !a.2) {
        bail!("缺少参数 {}。用法：{}", missing.0, usage(tool));
    }
    let mut arguments = Map::new();
    for flag in flags {
        let known = switches.iter().find(|a| flag[2..].replace('-', "_") == a.0);
        let (name, ..) = known.with_context(|| format!("没有选项 {flag}。用法：{}", usage(tool)))?;
        arguments.insert(name.to_string(), json!(true));
    }
    for ((name, kind, ..), value) in words.into_iter().zip(values) {
        let value = match *kind {
            "array" => serde_json::from_str(value).with_context(|| format!("{name} 应为 JSON 数组"))?,
            "integer" => json!(value.parse::<u64>().ok().with_context(|| format!("{name} 应为数字"))?),
            _ => json!(value),
        };
        arguments.insert(name.to_string(), value);
    }
    Ok(Value::Object(arguments))
}

fn usage(tool: &Tool) -> String {
    let argument = |a: &Argument| match (a.1, a.2) {
        ("boolean", _) => format!(" [--{}]", a.0.replace('_', "-")),
        (_, true) => format!(" [{}]", a.0),
        (_, false) => format!(" <{}>", a.0),
    };
    format!("yunfan {}{}", tool.name.replace('_', "-"), tool.arguments.iter().map(argument).collect::<String>())
}

fn help() -> String {
    let command = |t: &Tool| format!("  {}\n      {}\n", usage(t), t.about);
    format!(
        "Asks the running Yunfan app. Answers are JSON.\n\n{}  yunfan mcp\n      Serves the same to AI tools over MCP (stdio).\n  \
         yunfan http [port]\n      Serves the same over HTTP on this Mac, with a token, until it is stopped.\n  \
         yunfan skill [install]\n      Prints what tells AI tools how to use this, or puts it where Claude Code and Codex look.\n\n\
         What is allowed is set in the app: 设置 → 数据和工具 → 命令行和 AI 工具",
        TOOLS.iter().map(command).collect::<String>()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_words_for_arguments() {
        let words = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        let connections = tool("connections").unwrap();
        assert_eq!(arguments(connections, &words(&["a", "5"])).unwrap(), json!({ "search": "a", "limit": 5 }));
        assert_eq!(arguments(connections, &[]).unwrap(), json!({}));
        assert!(arguments(connections, &words(&["a", "b"])).is_err());
        let select = tool("select").unwrap();
        assert!(arguments(select, &words(&["g"])).unwrap_err().to_string().contains("member"));
        assert!(arguments(select, &words(&["g", "m", "x"])).is_err());
        assert_eq!(
            arguments(select, &words(&["g", "--dry-run", "m"])).unwrap(),
            json!({ "group": "g", "member": "m", "dry_run": true })
        );
        assert!(arguments(select, &words(&["g", "m", "--now"])).is_err());
        let edit = tool("edit_rules").unwrap();
        let changes = arguments(edit, &words(&[r#"[{"op":"remove","id":"1-ab"}]"#, "why"])).unwrap();
        assert_eq!(changes["changes"][0]["op"], "remove");
        assert!(arguments(edit, &words(&["no", "why"])).is_err());
        assert_eq!(usage(select), "yunfan select <group> <member> [--dry-run]");
        assert_eq!(usage(tool("test_delays").unwrap()), "yunfan test-delays [group]");
    }
}
