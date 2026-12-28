//! Where a node comes out, and which services take visitors from there.

use crate::delay::{TestEntry, agent, user};
use crate::subscription::{now, write_private};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::Duration;

const FILE: &str = "services.json";
const TIMEOUT: Duration = Duration::from_secs(12);
/// Few at once, as the services take many quick visits from one address for an attack.
const WORKERS: usize = 4;
const MAX_PAGE: u64 = 3 << 20;
/// Names the address, the country and the city a visitor comes from.
const EXIT_URL: &str = "https://ipinfo.io/json";
/// Names no city, but answers where the other does not.
const TRACE_URL: &str = "https://www.cloudflare.com/cdn-cgi/trace";
/// Pages for programs that say what they are can be others than those for people.
const BROWSER: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) \
                       Chrome/143.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// It takes visitors from this country. An account may still see less than elsewhere.
    Works,
    Refused,
    /// It did not answer, or in a way that says neither.
    Unknown,
}

/// What was found through one node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Found {
    /// Empty when the node did not answer.
    pub ip: String,
    /// Two letters, or empty.
    pub country: String,
    /// In English, or empty.
    #[serde(default)]
    pub city: String,
    /// By the name of the service.
    pub services: BTreeMap<String, Answer>,
    /// Unix seconds.
    pub at: u64,
}

/// A page as it came, without following where it leads.
struct Page {
    status: u16,
    leads_to: String,
    text: String,
}

struct Service {
    name: &'static str,
    url: &'static str,
    read: fn(&Page) -> Answer,
}

/// Those that tell by their answer. Others, as Gemini, open everywhere and refuse only later.
const SERVICES: [Service; 5] = [
    Service { name: "ChatGPT", url: "https://api.openai.com/compliance/cookie_requirements", read: chatgpt },
    Service { name: "Claude", url: "https://claude.ai/login", read: claude },
    Service { name: "Netflix", url: "https://www.netflix.com/title/70143836", read: netflix },
    Service { name: "TikTok", url: "https://www.tiktok.com/", read: tiktok },
    Service { name: "YouTube Premium", url: "https://www.youtube.com/premium", read: youtube },
];

fn chatgpt(page: &Page) -> Answer {
    match page.text.contains("unsupported_country") {
        true => Answer::Refused,
        false if page.status == 200 => Answer::Works,
        false => Answer::Unknown,
    }
}

/// It leads visitors from elsewhere away before anything else. Others meet a riddle for browsers (403).
fn claude(page: &Page) -> Answer {
    match page.status {
        _ if page.leads_to.contains("unavailable") => Answer::Refused,
        200..=399 | 403 => Answer::Works,
        _ => Answer::Unknown,
    }
}

fn netflix(page: &Page) -> Answer {
    match page.status {
        200..=399 => Answer::Works,
        403 => Answer::Refused,
        _ => Answer::Unknown,
    }
}

/// Its page names the region it is for. Where there is none, as in Hong Kong, it leads to one that says so.
fn tiktok(page: &Page) -> Answer {
    match page.text.contains(r#""region":""#) {
        _ if page.leads_to.contains("/notfound") => Answer::Refused,
        true if page.status == 200 => Answer::Works,
        _ => Answer::Unknown,
    }
}

fn youtube(page: &Page) -> Answer {
    match page.text.contains("Premium is not available in your country") {
        true => Answer::Refused,
        false if page.text.contains("ad-free") => Answer::Works,
        false => Answer::Unknown,
    }
}

fn visit(agent: &ureq::Agent, url: &str) -> Option<Page> {
    let request = agent.get(url).header("User-Agent", BROWSER).header("Accept-Language", "en");
    let mut answer = request.config().http_status_as_error(false).max_redirects(0).build().call().ok()?;
    let leads_to = answer.headers().get("location").and_then(|l| l.to_str().ok()).unwrap_or_default().to_owned();
    let text = answer.body_mut().with_config().limit(MAX_PAGE).lossy_utf8(true).read_to_string().unwrap_or_default();
    Some(Page { status: answer.status().as_u16(), leads_to, text })
}

/// Visits all services through the node at `index`.
fn look(entry: &TestEntry, index: usize) -> Found {
    let agent = agent(entry, &user(index), TIMEOUT);
    let read = |url| agent.as_ref().and_then(|a| visit(a, url)).and_then(|p| exit(&p.text));
    let (ip, country, city) = read(EXIT_URL).or_else(|| read(TRACE_URL)).unwrap_or_default();
    // A node that does not answer would only take its time over each.
    let agent = agent.filter(|_| !ip.is_empty());
    let answer = |s: &Service| {
        let page = agent.as_ref().and_then(|a| visit(a, s.url));
        (s.name.to_owned(), page.as_ref().map_or(Answer::Unknown, s.read))
    };
    Found { ip, country, city, services: SERVICES.iter().map(answer).collect(), at: now() }
}

/// The address, the country and the city in the words of either page, when it names the first two.
fn exit(text: &str) -> Option<(String, String, String)> {
    let (ip, country, city) = match serde_json::from_str::<Value>(text) {
        Ok(page) => {
            let field = |name: &str| page[name].as_str().unwrap_or_default().to_owned();
            (field("ip"), field("country"), field("city"))
        }
        Err(_) => (field(text, "ip"), field(text, "loc"), String::new()),
    };
    (!ip.is_empty() && country.len() == 2).then_some((ip, country, city))
}

fn field(text: &str, name: &str) -> String {
    let value = |line: &str| line.strip_prefix(name)?.strip_prefix('=').map(str::to_owned);
    text.lines().find_map(value).unwrap_or_default()
}

impl Found {
    /// What to keep after another look: a node that did not answer this time still comes out where it did.
    pub fn or(self, before: Option<Found>) -> Found {
        if self.ip.is_empty() { before.unwrap_or(self) } else { self }
    }
}

/// Looks through the nodes at `indexes`, and reports each as it is done.
pub fn look_all(entry: &TestEntry, indexes: &[usize], done: impl Fn(usize, Found) + Sync) {
    crate::delay::for_each(WORKERS, indexes, |index| done(index, look(entry, index)));
}

/// What was found last, by the name of the node.
pub fn load(dir: &Path) -> HashMap<String, Found> {
    let stored = std::fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok());
    stored.unwrap_or_default()
}

pub fn save(dir: &Path, found: &HashMap<String, Found>) -> Result<()> {
    write_private(&dir.join(FILE), &serde_json::to_vec(found)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(status: u16, leads_to: &str, text: &str) -> Page {
        Page { status, leads_to: leads_to.into(), text: text.into() }
    }

    #[test]
    fn reads_what_the_services_answer() {
        assert_eq!(chatgpt(&page(200, "", r#"{ "cookie_consent_required": false }"#)), Answer::Works);
        assert_eq!(chatgpt(&page(403, "", r#"{"error":{"code":"unsupported_country"}}"#)), Answer::Refused);
        assert_eq!(chatgpt(&page(429, "", "")), Answer::Unknown);
        assert_eq!(claude(&page(302, "https://claude.com/app-unavailable-in-region", "")), Answer::Refused);
        assert_eq!(claude(&page(403, "", "Just a moment")), Answer::Works);
        assert_eq!(claude(&page(502, "", "")), Answer::Unknown);
        assert_eq!(netflix(&page(301, "/jp-en/title/1", "")), Answer::Works);
        assert_eq!(netflix(&page(403, "", "")), Answer::Refused);
        assert_eq!(tiktok(&page(200, "", r#"{"language":"en","region":"JP"}"#)), Answer::Works);
        assert_eq!(tiktok(&page(302, "https://www.tiktok.com/hk/notfound", "")), Answer::Refused);
        assert_eq!(tiktok(&page(200, "", "Please wait...")), Answer::Unknown);
        assert_eq!(youtube(&page(200, "", "watch ad-free")), Answer::Works);
        assert_eq!(youtube(&page(200, "", "Premium is not available in your country")), Answer::Refused);
        assert_eq!(youtube(&page(200, "", "")), Answer::Unknown);
    }

    #[test]
    fn reads_where_a_node_comes_out() {
        let found = |city: &str| Some(("203.0.113.7".to_owned(), "JP".to_owned(), city.to_owned()));
        assert_eq!(exit("fl=1\nip=203.0.113.7\nts=1\nloc=JP\n"), found(""));
        assert_eq!(
            exit(r#"{ "ip": "203.0.113.7", "city": "Tokyo", "country": "JP", "loc": "35.6,139.7" }"#),
            found("Tokyo")
        );
        assert_eq!(exit(r#"{ "error": { "title": "Rate limit exceeded" } }"#), None);
        assert_eq!(exit("<html>"), None);
    }

    #[test]
    fn keeps_what_a_silent_node_had() {
        let found = |ip: &str| Found {
            ip: ip.into(),
            country: "JP".into(),
            city: String::new(),
            services: BTreeMap::new(),
            at: 1,
        };
        assert_eq!(found("").or(Some(found("a"))), found("a"));
        assert_eq!(found("b").or(Some(found("a"))), found("b"));
        assert_eq!(found("").or(None), found(""));
    }

    #[test]
    fn gives_up_on_a_node_that_does_not_answer() {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let seen = std::sync::Mutex::new(vec![]);
        look_all(&TestEntry { port: free, password: "p".into() }, &[4], |i, f| seen.lock().unwrap().push((i, f)));
        let (index, found) = seen.into_inner().unwrap().remove(0);
        assert_eq!((index, found.ip.as_str()), (4, ""));
        assert!(found.services.values().all(|a| *a == Answer::Unknown));
        let dir = tempfile::tempdir().unwrap();
        let all = HashMap::from([("n".to_owned(), found)]);
        save(dir.path(), &all).unwrap();
        assert_eq!(load(dir.path()), all);
    }
}
