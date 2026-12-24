use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const REST: Duration = Duration::from_secs(300);

static DOWN: Mutex<BTreeMap<String, Instant>> = Mutex::new(BTreeMap::new());

fn held() -> std::sync::MutexGuard<'static, BTreeMap<String, Instant>> {
    DOWN.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn silent(url: &str) {
    held().insert(url.to_string(), Instant::now());
}

pub fn answered(url: &str) {
    held().remove(url);
}

pub fn stands_aside(url: &str, beside: &[String]) -> bool {
    let down = held();
    let rests = |u: &str| down.get(u).is_some_and(|at| at.elapsed() < REST);
    rests(url) && beside.iter().any(|u| u != url && !rests(u))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_station_that_does_not_answer_is_not_waited_for_again_while_another_stands() {
        let urls: Vec<String> = ["wss://a.resting", "wss://b.resting"].map(String::from).to_vec();
        assert!(!stands_aside(&urls[0], &urls));
        silent(&urls[0]);
        assert!(stands_aside(&urls[0], &urls), "victim: a buyer whose every letter waits up to five times for the same dead station");
        assert!(!stands_aside(&urls[0], &urls[..1]), "the only one is asked all the same");
        silent(&urls[1]);
        assert!(!stands_aside(&urls[0], &urls) && !stands_aside(&urls[1], &urls), "victim: one whose network just came back and whose letters go nowhere because every station rests");
        answered(&urls[1]);
        assert!(stands_aside(&urls[0], &urls));
        answered(&urls[0]);
        assert!(!stands_aside(&urls[0], &urls));
    }
}
