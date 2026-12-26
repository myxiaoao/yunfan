//! The same tools over HTTP, for programs that speak neither MCP nor run commands. It runs only as long
//! as its command does, listens on this Mac alone, and wants a token: any page open in a browser can
//! reach a local port.

use anyhow::{Context, Result, bail};
use core_lib::agent::{Access, TOOLS, tool};
use core_lib::tr;
use serde_json::{Map, Value, json};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;
use url::Url;

pub const PORT: u16 = 7899;
/// Lets the user choose the token, so it can stay the same.
const TOKEN: &str = "YUNFAN_TOKEN";
const MIN_TOKEN: usize = 16;
const PATIENCE: Duration = Duration::from_secs(10);
const MAX_HEAD: u64 = 16 << 10;
const MAX_BODY: u64 = 64 << 10;

pub type Ask = fn(&str, Value) -> Result<Value>;

pub fn run(port: u16, ask: Ask) -> Result<()> {
    let token = match std::env::var(TOKEN) {
        Ok(token) if token.len() < MIN_TOKEN => {
            bail!(tr!("{TOKEN} 至少要 {MIN_TOKEN} 个字符", "{TOKEN} needs at least {MIN_TOKEN} characters"))
        }
        Ok(token) => token,
        Err(_) => {
            let token = new_token()?;
            println!("Token: {token}");
            token
        }
    };
    let listener = TcpListener::bind(("127.0.0.1", port))
        .with_context(|| tr!("无法监听端口 {port}", "Could not listen on port {port}"))?;
    println!(
        "{}",
        tr!("http://127.0.0.1:{port}/v1\n按 Control-C 停止", "http://127.0.0.1:{port}/v1\nPress Control-C to stop")
    );
    serve(&listener, &token, ask);
    Ok(())
}

pub fn serve(listener: &TcpListener, token: &str, ask: Ask) {
    std::thread::scope(|scope| {
        for stream in listener.incoming().flatten() {
            // One that left does not hear the answer.
            scope.spawn(move || drop(answer(stream, token, ask)));
        }
    });
}

fn new_token() -> Result<String> {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

struct Request {
    method: String,
    url: Url,
    authorization: String,
    body: String,
}

fn answer(stream: TcpStream, token: &str, ask: Ask) -> Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    let (status, body) = match read(&stream) {
        Ok(request) if request.authorization != format!("Bearer {token}") => (
            "401 Unauthorized",
            json!({ "error": tr!("需要请求头 Authorization: Bearer <token>", "The header Authorization: Bearer <token> is required") }),
        ),
        Ok(request) => act(&request, ask),
        Err(error) => ("400 Bad Request", json!({ "error": format!("{error:#}") })),
    };
    let body = body.to_string();
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    Ok((&stream).write_all((head + &body).as_bytes())?)
}

fn read(stream: &TcpStream) -> Result<Request> {
    let mut reader = BufReader::new(stream);
    let mut head = reader.by_ref().take(MAX_HEAD);
    let mut line = || -> Result<String> {
        let mut text = String::new();
        head.read_line(&mut text)?;
        if !text.ends_with('\n') {
            bail!(tr!("请求不完整", "Incomplete request"));
        }
        Ok(text.trim_end().to_owned())
    };
    let first = line()?;
    let mut words = first.split(' ');
    let (Some(method), Some(path)) = (words.next(), words.next()) else {
        bail!(tr!("请求格式错误", "Malformed request"))
    };
    let (mut authorization, mut length) = (String::new(), 0);
    loop {
        let header = line()?;
        let Some((name, value)) = header.split_once(':') else { break };
        match name.to_lowercase().as_str() {
            "authorization" => authorization = value.trim().to_owned(),
            "content-length" => {
                length = value.trim().parse().context(tr!("Content-Length 格式错误", "Malformed Content-Length"))?
            }
            _ => {}
        }
    }
    if length > MAX_BODY {
        bail!(tr!("请求太大", "The request is too large"));
    }
    let url = Url::parse("http://localhost")?.join(path)?;
    let mut body = String::new();
    let method = method.to_owned();
    reader.take(length).read_to_string(&mut body)?;
    Ok(Request { method, url, authorization, body })
}

fn act(request: &Request, ask: Ask) -> (&'static str, Value) {
    let missing = || {
        (
            "404 Not Found",
            json!({ "error": tr!("没有这个地址。GET /v1 列出全部操作", "No such address. GET /v1 lists all operations") }),
        )
    };
    let Some(name) = request.url.path().strip_prefix("/v1") else { return missing() };
    let name = name.trim_matches('/').replace('-', "_");
    if name.is_empty() {
        let about = |t: &core_lib::agent::Tool| {
            let method = if t.needs == Access::Control { "POST" } else { "GET" };
            json!({ "name": t.name, "method": method, "path": format!("/v1/{}", t.name), "about": t.about, "arguments": t.schema() })
        };
        return ("200 OK", TOOLS.iter().map(about).collect());
    }
    let Some(tool) = tool(&name) else { return missing() };
    let arguments = match request.method.as_str() {
        "POST" if request.body.trim().is_empty() => Ok(json!({})),
        "POST" => serde_json::from_str(&request.body).context(tr!("请求内容不是 JSON", "The request body is not JSON")),
        // Reading by an address alone changes nothing, whoever follows it.
        "GET" if tool.needs != Access::Control => Ok(from_query(&request.url, tool)),
        _ => return ("405 Method Not Allowed", json!({ "error": tr!("修改要用 POST", "Use POST to make changes") })),
    };
    match arguments.and_then(|arguments| ask(tool.name, arguments)) {
        Ok(value) => ("200 OK", value),
        Err(error) => ("400 Bad Request", json!({ "error": format!("{error:#}") })),
    }
}

fn from_query(url: &Url, tool: &core_lib::agent::Tool) -> Value {
    let kind = |name: &str| tool.arguments.iter().find(|a| a.0 == name).map(|a| a.1);
    let value = |name: &str, text: &str| match kind(name) {
        Some("integer") => text.parse::<u64>().map_or(json!(text), |n| json!(n)),
        Some("boolean") => json!(text == "true" || text == "1"),
        _ => json!(text),
    };
    Value::Object(url.query_pairs().map(|(k, v)| (k.to_string(), value(&k, &v))).collect::<Map<_, _>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send(port: u16, text: &str) -> (String, Value) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.write_all(text.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        (head[9..12].to_owned(), serde_json::from_str(body).unwrap())
    }

    #[test]
    fn answers_only_with_the_token() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ask: Ask = |tool, arguments| match tool {
            "nodes" => bail!("refused"),
            _ => Ok(json!([tool, arguments])),
        };
        std::thread::spawn(move || serve(&listener, "secret", ask));
        let request = |method: &str, path: &str, body: &str| {
            let head = format!(
                "{method} {path} HTTP/1.1\r\nAuthorization: Bearer secret\r\nContent-Length: {}\r\n\r\n",
                body.len()
            );
            send(port, &(head + body))
        };
        for head in ["", "Authorization: Bearer other\r\n"] {
            assert_eq!(send(port, &format!("GET /v1/status HTTP/1.1\r\n{head}\r\n")).0, "401");
        }
        assert_eq!(request("GET", "/v1", "").1.as_array().unwrap().len(), TOOLS.len());
        assert_eq!(
            request("GET", "/v1/connections?search=a%20b&limit=5", ""),
            ("200".into(), json!(["connections", { "search": "a b", "limit": 5 }]))
        );
        let (status, answer) = request("POST", "/v1/set-mode", r#"{"mode":"rule","dry_run":true}"#);
        assert_eq!((status.as_str(), answer), ("200", json!(["set_mode", { "mode": "rule", "dry_run": true }])));
        assert_eq!(request("GET", "/v1/set_mode?mode=direct", "").0, "405");
        assert_eq!(request("GET", "/v1/nodes", ""), ("400".into(), json!({ "error": "refused" })));
        assert_eq!(request("POST", "/v1/status", "no json").0, "400");
        assert_eq!(request("GET", "/v1/stop", "").0, "404");
        assert_eq!(request("GET", "/other", "").0, "404");
        assert_eq!(send(port, "GET /v1 HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n").0, "400");
    }

    #[test]
    fn makes_a_new_token_each_time() {
        let (one, other) = (new_token().unwrap(), new_token().unwrap());
        assert!(one.len() == 32 && one != other);
    }
}
