//! Keep one persistent failure from filling the log.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

const QUIET: Duration = Duration::from_secs(600);

#[derive(Default)]
pub(crate) struct Repeats(HashMap<String, Instant>);

impl Repeats {
    /// True unless the same key was let through within the last ten minutes.
    pub fn first(&mut self, key: &str, now: Instant) -> bool {
        self.0.retain(|_, at| now.duration_since(*at) < QUIET);
        if self.0.contains_key(key) {
            return false;
        }
        self.0.insert(key.to_string(), now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_are_held_back_for_a_while() {
        let mut seen = Repeats::default();
        let start = Instant::now();
        assert!(seen.first("a", start));
        assert!(!seen.first("a", start + Duration::from_secs(5)));
        assert!(seen.first("b", start + Duration::from_secs(5)));
        assert!(seen.first("a", start + QUIET));
    }
}
