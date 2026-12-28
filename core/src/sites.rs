//! How much went to and from which host today. That tells what a person does, so it stays in memory: nothing here
//! writes it down, and it is gone with the day and with the app.

use crate::traffic::Moved;
use std::collections::HashMap;

/// More than anybody visits in a day, and no more than a few hundred kilobytes.
const MAX: usize = 4000;

#[derive(Debug, Default)]
pub struct Sites {
    day: String,
    /// By the host and the node.
    moved: HashMap<(String, String), Moved>,
}

impl Sites {
    pub fn add(&mut self, today: &str, moved: &[(String, String, Moved)]) {
        if self.day != today {
            *self = Self { day: today.to_owned(), ..Self::default() };
        }
        for (host, node, moved) in moved {
            self.moved.entry((host.clone(), node.clone())).or_default().add(*moved);
        }
        if self.moved.len() > MAX {
            // Half of them, so that this does not come with every new one.
            let mut sizes: Vec<u64> = self.moved.values().map(|m| m.sum()).collect();
            let middle = *sizes.select_nth_unstable(MAX / 2).1;
            self.moved.retain(|_, m| m.sum() > middle);
        }
    }

    /// Host, node and bytes, in no order.
    pub fn of(&self, today: &str) -> Vec<(String, String, Moved)> {
        let is_today = self.day == today;
        self.moved.iter().filter(|_| is_today).map(|((h, n), m)| (h.clone(), n.clone(), *m)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(host: &str, node: &str, bytes: u64) -> (String, String, Moved) {
        (host.into(), node.into(), Moved(1, bytes))
    }

    #[test]
    fn sums_a_day_and_forgets_it() {
        let mut sites = Sites::default();
        sites.add("2026-01-01", &[one("a.example", "HK", 5), one("a.example", "DIRECT", 1)]);
        sites.add("2026-01-01", &[one("a.example", "HK", 10)]);
        let mut all = sites.of("2026-01-01");
        all.sort_by_key(|(_, node, _)| node.clone());
        assert_eq!(all, [one("a.example", "DIRECT", 1), ("a.example".into(), "HK".into(), Moved(2, 15))]);
        // Also before anything moved on the new day.
        assert_eq!(sites.of("2026-01-02"), []);
        sites.add("2026-01-02", &[one("b.example", "HK", 1)]);
        assert_eq!(sites.of("2026-01-02"), [one("b.example", "HK", 1)]);
    }

    #[test]
    fn keeps_the_large_ones() {
        let mut sites = Sites::default();
        let many: Vec<_> = (0..=MAX as u64).map(|i| one(&format!("{i}.example"), "HK", i)).collect();
        sites.add("2026-01-01", &many);
        let left = sites.of("2026-01-01");
        assert!(left.len() <= MAX / 2 + 1 && left.contains(many.last().unwrap()) && !left.contains(&many[0]));
    }
}
