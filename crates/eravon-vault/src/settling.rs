use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eravon_chain::settled::{self, Keep, Unkept};

pub const HELD_MOST: Duration = Duration::from_secs(600);

struct Ahead {
    under: Vec<u8>,
    plain: Vec<u8>,
    since: Instant,
}

static AHEAD: Mutex<BTreeMap<String, Ahead>> = Mutex::new(BTreeMap::new());

fn ahead() -> std::sync::MutexGuard<'static, BTreeMap<String, Ahead>> {
    AHEAD.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn let_go() {
    ahead().clear();
}

fn only_further(old: &[u8], new: &[u8]) -> bool {
    match (settled::parse_entry(old), settled::parse_entry(new)) {
        (Some((k, a)), Some((n, b))) => k == n && a.from == b.from && a.logs == b.logs && a.single_source == b.single_source && b.settled >= a.settled,
        _ => false,
    }
}

pub struct Later(pub Arc<dyn Keep>);

impl Keep for Later {
    fn load(&self, part: &str) -> Option<Vec<u8>> {
        let under = self.0.load(part)?;
        let mut held = ahead();
        match held.get(part) {
            Some(a) if a.under == under => Some(a.plain.clone()),
            Some(_) => {
                held.remove(part);
                Some(under)
            }
            None => Some(under),
        }
    }

    fn save(&self, part: &str, plain: &[u8]) -> Result<(), Unkept> {
        let under = self.0.load(part);
        if under.as_deref() == Some(plain) {
            ahead().remove(part);
            return Ok(());
        }
        if let Some(under) = under.filter(|u| only_further(u, plain)) {
            let mut held = ahead();
            let since = held.get(part).filter(|a| a.under == under).map_or_else(Instant::now, |a| a.since);
            if since.elapsed() < HELD_MOST {
                held.insert(part.to_string(), Ahead { under, plain: plain.to_vec(), since });
                return Ok(());
            }
        }
        self.0.save(part, plain)?;
        ahead().remove(part);
        Ok(())
    }

    fn parts(&self) -> Vec<String> {
        self.0.parts()
    }

    fn hold(&self) -> Option<Box<dyn std::any::Any>> {
        self.0.hold()
    }

    fn public(&self) -> bool {
        self.0.public()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Disk {
        by: Mutex<BTreeMap<String, Vec<u8>>>,
        saves: std::sync::atomic::AtomicU64,
    }

    impl Keep for Disk {
        fn load(&self, part: &str) -> Option<Vec<u8>> {
            self.by.lock().unwrap().get(part).cloned()
        }

        fn save(&self, part: &str, plain: &[u8]) -> Result<(), Unkept> {
            self.saves.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            self.by.lock().unwrap().insert(part.to_string(), plain.to_vec());
            Ok(())
        }
    }

    #[test]
    fn a_reading_that_only_reaches_further_with_no_new_log_waits_in_memory() {
        let disk = Arc::new(Disk::default());
        let keep = Later(disk.clone());
        let saves = || disk.saves.load(std::sync::atomic::Ordering::SeqCst);
        let key = settled::Key { chain: 1, nodes: "n".into(), filter: "f-later".into() };
        let part = settled::part_of(&key);
        let entry = |settled: u64, logs: Vec<eravon_chain::wire::W>| settled::render_entry(&key, &settled::Entry { from: 5, settled, logs, single_source: false, vouched: Vec::new() });
        let log = eravon_chain::wire::parse(br#"{"address":"0x00000000000000000000000000000000000000a1","blockNumber":"0x7"}"#).expect("a log");
        keep.save(&part, &entry(10, Vec::new())).expect("saved");
        assert_eq!(saves(), 1);
        for h in 11..40 {
            keep.save(&part, &entry(h, Vec::new())).expect("held");
        }
        assert_eq!(saves(), 1, "victim: a seller whose idle window writes the disk every minute though nothing happened on the chain");
        assert_eq!(keep.load(&part), Some(entry(39, Vec::new())), "the next scan goes on from where the last one reached");
        keep.save(&part, &entry(41, vec![log.clone()])).expect("saved");
        assert_eq!((saves(), disk.load(&part)), (2, Some(entry(41, vec![log.clone()]))), "a new log is written at once");
        keep.save(&part, &entry(42, vec![log.clone()])).expect("held");
        disk.by.lock().unwrap().insert(part.clone(), entry(50, vec![log.clone()]));
        assert_eq!(keep.load(&part), Some(entry(50, vec![log])), "what another program wrote is taken over what is held here");
        keep.save("*", b"{}").expect("saved");
        keep.save("*", b"{}").expect("the same");
        assert_eq!(saves(), 3, "the same bytes are not written twice");
    }
}
