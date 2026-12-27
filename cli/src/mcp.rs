//! The Model Context Protocol over standard input and output: a JSON-RPC message to a line.

use anyhow::Result;
use core_lib::agent::{Access, REACHES_OUT, TOOLS, Tool};
use serde_json::{Value, json};
use std::io::{BufRead, Write};

/// The versions whose messages these are, the newest first.
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
const ABOUT: &str = "Yunfan is a proxy client on this Mac. Read before you change: `status` and `nodes` tell what is in use, \
                     `lookup` why an address goes where it goes. Changes take effect at once and may close \
                     connections: call with `dry_run` first and tell the user what would change.";

pub fn serve(input: impl BufRead, mut output: impl Write, ask: impl Fn(&str, Value) -> Result<Value>) -> Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(message) => answer(&message, &ask),
            Err(_) => {
                Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Parse error" } }))
            }
        };
        if let Some(reply) = reply {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}

/// Nothing for a message that wants no answer.
fn answer(message: &Value, ask: impl Fn(&str, Value) -> Result<Value>) -> Option<Value> {
    let id = message.get("id")?;
    let parameters = &message["params"];
    let result = match message["method"].as_str()? {
        "initialize" => {
            let wanted = parameters["protocolVersion"].as_str().unwrap_or_default();
            let version = VERSIONS.iter().find(|v| **v == wanted).unwrap_or(&VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "yunfan", "version": env!("CARGO_PKG_VERSION") },
                "instructions": ABOUT,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": TOOLS.iter().map(describe).collect::<Vec<_>>() }),
        "tools/call" => {
            let arguments = parameters.get("arguments").cloned().unwrap_or_else(|| json!({}));
            // What goes wrong is for the model to read, so it is a result too.
            let (text, is_error) = match ask(parameters["name"].as_str().unwrap_or_default(), arguments) {
                Ok(value) => (value.to_string(), false),
                Err(error) => (format!("{error:#}"), true),
            };
            json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
        }
        _ => {
            let error = json!({ "code": -32601, "message": "Method not found" });
            return Some(json!({ "jsonrpc": "2.0", "id": id, "error": error }));
        }
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn describe(tool: &Tool) -> Value {
    let hints =
        json!({ "readOnlyHint": tool.needs != Access::Control, "openWorldHint": REACHES_OUT.contains(&tool.name) });
    json!({ "name": tool.name, "description": tool.about, "inputSchema": tool.schema(), "annotations": hints })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_a_client() {
        let input = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":"c","method":"tools/call","params":{"name":"lookup","arguments":{"address":"a"}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"bad"}}"#,
            r#"{"jsonrpc":"2.0","id":5,"method":"resources/list"}"#,
            "no json",
        ]
        .join("\n");
        let mut output = vec![];
        let ask = |tool: &str, arguments: Value| match tool {
            "lookup" => Ok(arguments["address"].clone()),
            _ => anyhow::bail!("refused"),
        };
        serve(input.as_bytes(), &mut output, ask).unwrap();
        let replies: Vec<Value> =
            String::from_utf8(output).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(replies.len(), 6);
        assert_eq!(replies[0]["result"]["protocolVersion"], "2025-03-26");
        let tools = replies[1]["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), TOOLS.len());
        let select = tools.iter().find(|t| t["name"] == "select").unwrap();
        assert_eq!(select["inputSchema"]["required"], json!(["group", "member"]));
        assert_eq!(select["annotations"]["readOnlyHint"], false);
        assert_eq!(select["annotations"]["openWorldHint"], false);
        let compare = tools.iter().find(|t| t["name"] == "compare").unwrap();
        assert_eq!(compare["annotations"]["openWorldHint"], true);
        assert_eq!((&replies[2]["id"], &replies[2]["result"]["content"][0]["text"]), (&json!("c"), &json!("\"a\"")));
        assert_eq!(replies[3]["result"]["isError"], true);
        assert_eq!(replies[4]["error"]["code"], -32601);
        assert_eq!(replies[5]["error"]["code"], -32700);
    }
}
