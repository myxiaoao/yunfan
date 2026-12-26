//! Whether a site opens the way the rules send it, and what is to blame when it does not.

use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(8);
const TIMES: usize = 3;

/// Where it went wrong.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Problem {
    /// Its name has no address.
    Dns,
    Timeout,
    /// Something was there and did not want the connection.
    Refused,
    Tls,
    Other,
}

impl Problem {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dns => "dns",
            Self::Timeout => "timeout",
            Self::Refused => "refused",
            Self::Tls => "tls",
            Self::Other => "other",
        }
    }

    /// From what the kernel says of a connection that did not come about.
    pub fn of(line: &str) -> Self {
        let has = |words: &[&str]| words.iter().any(|w| line.contains(w));
        // Its own way to a node may wait too, while a name is looked up through it.
        match () {
            () if has(&["i/o timeout", "deadline exceeded", "timed out"]) => Self::Timeout,
            () if has(&["lookup", "dns:", "NXDOMAIN"]) => Self::Dns,
            () if has(&["refused", "reset by peer", "unreachable"]) => Self::Refused,
            () => Self::Other,
        }
    }
}

/// Milliseconds until `host` answers a new connection through the kernel's port for programs: the one in the
/// middle of a few. Any answer will do, also one that refuses visitors who are no browser.
pub fn visit(port: u16, host: &str) -> Result<u32, (Problem, String)> {
    let proxy = ureq::Proxy::new(&format!("http://127.0.0.1:{port}")).ok();
    let config = ureq::Agent::config_builder().proxy(proxy).timeout_global(Some(TIMEOUT));
    let config = config.http_status_as_error(false).max_redirects(0).build();
    let mut came = vec![];
    for _ in 0..TIMES {
        let (agent, start) = (ureq::Agent::new_with_config(config.clone()), Instant::now());
        match agent.head(format!("https://{host}/")).call() {
            Ok(_) => came.push(start.elapsed().as_millis() as u32),
            // One that fails first is not asked again: it would take as long each time.
            Err(e) if came.is_empty() => return Err((problem(&e), e.to_string())),
            Err(_) => {}
        }
    }
    came.sort();
    Ok(came[came.len() / 2].max(1))
}

fn problem(error: &ureq::Error) -> Problem {
    match error {
        ureq::Error::Timeout(_) => Problem::Timeout,
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) => Problem::Tls,
        ureq::Error::HostNotFound => Problem::Dns,
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => Problem::Refused,
        // A certificate that is not trusted comes as one of these.
        e if e.to_string().contains("certificate") => Problem::Tls,
        _ => Problem::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_what_is_to_blame() {
        for (line, problem) in [
            (
                "open connection to a.example:443 using outbound/vless[A / B]: dial tcp 192.0.2.1:443: i/o timeout",
                Problem::Timeout,
            ),
            ("open connection to a.example:443 using outbound/direct[D]: lookup a.example: NXDOMAIN", Problem::Dns),
            (
                "open connection to a.example:443 using outbound/direct[D]: dial tcp 192.0.2.1:443: connect: connection refused",
                Problem::Refused,
            ),
            ("dns: lookup failed for a.example: exchange: dial tcp 192.0.2.1:443: i/o timeout", Problem::Timeout),
            ("open connection to a.example:443: EOF", Problem::Other),
        ] {
            assert_eq!(Problem::of(line), problem, "{line}");
        }
    }

    #[test]
    fn needs_a_kernel_at_the_port() {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert_eq!(visit(port, "a.example").unwrap_err().0, Problem::Refused);
    }
}
