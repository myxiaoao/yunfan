//! When to look how the devices of the Tailscale network reach this Mac: while one is connected, as a phone answers
//! nothing any more once its app is in the background.

use std::time::{Duration, Instant};

/// One that stays can come to another way, such as from Wi-Fi to the mobile network.
const AGAIN: Duration = Duration::from_secs(5 * 60);
/// A program can close its connection and make another all the time.
const AT_LEAST: Duration = Duration::from_secs(30);

/// The devices that were connected, by their addresses.
#[derive(Debug, Default)]
pub struct Callers(Vec<Caller>);

#[derive(Debug)]
struct Caller {
    address: String,
    is_there: bool,
    looked: Instant,
}

impl Callers {
    pub const fn new() -> Self {
        Self(vec![])
    }

    /// Those of the ones connected `now` whose way is to be looked at.
    pub fn due(&mut self, connected: &[String], now: Instant) -> Vec<String> {
        let mut due = vec![];
        for address in connected {
            let Some(caller) = self.0.iter_mut().find(|c| c.address == *address) else {
                self.0.push(Caller { address: address.clone(), is_there: true, looked: now });
                due.push(address.clone());
                continue;
            };
            let pause = if caller.is_there { AGAIN } else { AT_LEAST };
            if now.duration_since(caller.looked) >= pause {
                (caller.is_there, caller.looked) = (true, now);
                due.push(address.clone());
            }
        }
        for caller in &mut self.0 {
            caller.is_there &= connected.contains(&caller.address);
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_when_one_comes_and_now_and_then() {
        let start = Instant::now();
        let mut callers = Callers::new();
        let mut due = |seconds: u64, connected: &[&str]| {
            let connected: Vec<String> = connected.iter().map(|a| (*a).to_owned()).collect();
            callers.due(&connected, start + Duration::from_secs(seconds)).join(" ")
        };
        assert_eq!(due(0, &["a"]), "a");
        assert_eq!(due(1, &["a", "b"]), "b");
        assert_eq!(due(299, &["a", "b"]), "");
        assert_eq!(due(300, &["a", "b"]), "a");
        assert_eq!(due(301, &["a", "b"]), "b");
        // Gone for a moment only, and then for longer.
        assert_eq!(due(302, &[]), "");
        assert_eq!(due(303, &["a"]), "");
        assert_eq!(due(330, &["a"]), "a");
        assert_eq!(due(340, &["a", "b"]), "b");
        assert_eq!(due(341, &["a", "b"]), "");
    }
}
