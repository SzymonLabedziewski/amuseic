//! Diagnostics log shared by the UI and the API crates.
//!
//! Every line goes to stderr exactly as before and is also kept in a bounded
//! ring buffer, so the debug channel can answer "what happened in the last
//! few minutes" without the caller scraping a terminal.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

const RING_CAPACITY: usize = 2000;

static RING: OnceLock<Mutex<VecDeque<String>>> = OnceLock::new();

fn ring() -> &'static Mutex<VecDeque<String>> {
    RING.get_or_init(|| Mutex::new(VecDeque::with_capacity(RING_CAPACITY)))
}

/// Records one formatted `[amuseic][LEVEL][scope] msg` line in memory.
pub fn record(line: String) {
    let mut guard = match ring().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if guard.len() >= RING_CAPACITY {
        guard.pop_front();
    }
    guard.push_back(line);
}

/// Returns up to `limit` of the most recent recorded lines, oldest first.
pub fn recent(limit: usize) -> Vec<String> {
    let guard = match ring().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    let skip = guard.len().saturating_sub(limit);
    guard.iter().skip(skip).cloned().collect()
}

pub fn info(scope: &str, msg: &str) {
    let line = format!("[amuseic][INFO][{scope}] {msg}");
    eprintln!("{line}");
    record(line);
}

pub fn error(scope: &str, msg: &str) {
    let line = format!("[amuseic][ERROR][{scope}] {msg}");
    eprintln!("{line}");
    record(line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_returns_the_tail_in_order() {
        record("one".into());
        record("two".into());
        record("three".into());
        let tail = recent(2);
        assert_eq!(tail.last().map(String::as_str), Some("three"));
        assert_eq!(tail.len(), 2);
    }
}
