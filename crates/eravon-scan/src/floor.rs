use eravon_literals::json::In;
use std::path::{Path, PathBuf};

pub const FRESH_SECS: u64 = 120;

pub const FAR_SECS: u64 = 86_400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    pub chain: u64,
    pub block: u64,
    pub at: u64,
    pub marks: Vec<String>,
}

pub fn file(machine: &Path) -> PathBuf {
    machine.join("read-floor.json")
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub salt: String,
    pub rows: Vec<Landed>,
}

fn kept_of(bytes: &[u8]) -> Option<Kept> {
    let doc = eravon_literals::json::read(bytes).ok()?;
    let n = |v: &In, k: &str| match v.get(k) {
        Some(In::Int(i)) => u64::try_from(*i).ok(),
        _ => None,
    };
    let row = |c: &In| {
        let In::Obj(m) = c else { return None };
        let marks = c.get("marks").and_then(In::as_arr)?.iter().map(|x| x.as_str().filter(|m| eravon_galeed::hexform::is_hex32(m)).map(str::to_string)).collect::<Option<Vec<_>>>()?;
        (m.len() == 4).then_some(Landed { chain: n(c, "chain")?, block: n(c, "block")?, at: n(c, "at")?, marks })
    };
    let salt = doc.get("salt").and_then(In::as_str).filter(|s| eravon_galeed::hexform::is_hex32(s))?.to_string();
    let rows = doc.get("chains").and_then(In::as_arr)?.iter().map(row).collect::<Option<Vec<_>>>()?;
    Some(Kept { salt, rows })
}

pub fn read(machine: &Path) -> Kept {
    let at = file(machine);
    let Ok(bytes) = eravon_store::atomic::read_file(&at.to_string_lossy()) else { return Kept::default() };
    kept_of(&bytes).unwrap_or_else(|| {
        let _ = std::fs::remove_file(&at);
        Kept::default()
    })
}

fn new_salt() -> Option<String> {
    let mut b = [0u8; 32];
    eravon_os::fill_random(&mut b).ok()?;
    Some(eravon_galeed::hash::hex_encode(&b))
}

fn write(machine: &Path, salt: &str, all: &[Landed]) {
    let int = |x: u64| In::Int(i64::try_from(x).unwrap_or(i64::MAX));
    let rows = all
        .iter()
        .map(|l| {
            In::Obj(vec![
                ("at".to_string(), int(l.at)),
                ("block".to_string(), int(l.block)),
                ("chain".to_string(), int(l.chain)),
                ("marks".to_string(), In::Arr(l.marks.iter().cloned().map(In::Str).collect())),
            ])
        })
        .collect();
    let doc = In::Obj(vec![("chains".to_string(), In::Arr(rows)), ("salt".to_string(), In::Str(salt.to_string()))]);
    let _ = eravon_store::atomic::write_atomic(&file(machine).to_string_lossy(), &eravon_literals::json::write_in(&doc));
}

pub fn landed(machine: &Path, chain: u64, block: u64, table: &eravon_chain::endpoints::Table, at: u64) {
    if table.list.is_empty() {
        return;
    }
    let kept = read(machine);
    let Some(salt) = Some(kept.salt).filter(|s| !s.is_empty()).or_else(new_salt) else { return };
    let marks: Vec<String> = table.list.iter().map(|n| eravon_chain::read::node_mark(&salt, n)).collect();
    let mut all: Vec<Landed> = kept.rows.into_iter().filter(|l| l.chain != chain && within(l, at, at, FAR_SECS)).collect();
    all.push(Landed { chain, block, at, marks });
    all.sort_by_key(|l| l.chain);
    write(machine, &salt, &all);
}

fn within(l: &Landed, asked_at: u64, now: u64, secs: u64) -> bool {
    now >= l.at && asked_at.saturating_sub(l.at) <= secs
}

pub fn held(machine: &Path, chain: u64, nodes: &[&str], asked_at: u64, now: u64) -> Vec<Option<u64>> {
    let kept = read(machine);
    nodes
        .iter()
        .map(|n| {
            let mark = eravon_chain::read::node_mark(&kept.salt, n);
            let nearby = eravon_chain::read::node_nearby(n);
            let secs = |l: &Landed| match l.marks.contains(&mark) {
                true if nearby => Some(FRESH_SECS),
                true => Some(FAR_SECS),
                false => (l.chain == chain && !nearby).then_some(FRESH_SECS),
            };
            kept.rows.iter().filter(|l| secs(l).is_some_and(|s| within(l, asked_at, now, s))).map(|l| l.block).max()
        })
        .collect()
}

static ASKED_AT: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

pub fn one_command() {
    let _ = ASKED_AT.set(now());
}

pub fn held_here(chain: u64, nodes: &[&str]) -> Vec<Option<u64>> {
    let now = now();
    match eravon_store::writer::machine_dir() {
        Ok(m) => held(&m, chain, nodes, ASKED_AT.get().copied().unwrap_or(now), now),
        Err(_) => vec![None; nodes.len()],
    }
}

pub fn landed_here(chain: u64, block: u64, table: &eravon_chain::endpoints::Table) {
    if let Ok(m) = eravon_store::writer::machine_dir() {
        landed(&m, chain, block, table, now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eravon_chain::endpoints::Table;
    use eravon_chain::transport::Transport;
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    struct Heads(Arc<Mutex<Vec<(u16, u64, u64)>>>);

    impl Transport for Heads {
        fn post(&self, url: &eravon_chain::seam::Url, body: &[u8]) -> eravon_chain::fault::R<eravon_chain::transport::Answer> {
            eravon_chain::ask::each_question(body, |b| {
                let req = eravon_literals::json::read(b).expect("a JSON question");
                let id = match req.get("id") {
                    Some(In::Int(n)) => n.to_string(),
                    _ => "1".into(),
                };
                let result = match req.get("method").and_then(In::as_str).unwrap_or_default() {
                    "eth_blockNumber" => {
                        let mut hs = self.0.lock().unwrap();
                        let h = hs.iter_mut().find(|(p, _, _)| *p == url.port).expect("a node of the test");
                        let now = h.1;
                        h.1 = (h.1 + h.2).min(u64::MAX - 1);
                        format!("\"0x{now:x}\"")
                    }
                    "eth_chainId" => "\"0x7a69\"".to_string(),
                    _ => "null".to_string(),
                };
                Ok(eravon_chain::transport::Answer { status: 200, location: None, body: format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#).into_bytes() })
            })
        }
    }

    fn table(ports: &[u16]) -> Table {
        let t = Table::new(31_337, ports.iter().map(|p| format!("http://127.0.0.1:{p}")).collect()).expect("a table");
        let _ = t.chain.set(31_337);
        t
    }

    fn machine(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("eravon-floor-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("a machine folder");
        d
    }

    thread_local! {
        static ASKED: std::cell::RefCell<Option<(PathBuf, u64, u64)>> = const { std::cell::RefCell::new(None) };
    }

    fn height_asked_at(m: &Path, asked_at: u64, now: u64, t: &Heads, table: &Table) -> eravon_chain::fault::R<u64> {
        eravon_chain::read::floors_held_by(|chain, nodes| ASKED.with(|a| a.borrow().as_ref().map_or_else(|| vec![None; nodes.len()], |(m, asked_at, now)| held(m, chain, nodes, *asked_at, *now))));
        ASKED.with(|a| *a.borrow_mut() = Some((m.to_path_buf(), asked_at, now)));
        let _a = eravon_chain::action::open(None);
        eravon_chain::read::height(t, table).map(|(h, _)| h)
    }

    fn height_in_a_new_action(m: &Path, now: u64, t: &Heads, table: &Table) -> eravon_chain::fault::R<u64> {
        height_asked_at(m, now, now, t, table)
    }

    const AT: u64 = 1_790_000_000;

    #[test]
    fn a_read_after_this_homes_own_write_landed_waits_for_that_block_and_never_answers_the_state_before_it() {
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let m = machine("waits");
        let wrote = table(&[30511, 30512]);
        landed(&m, 31_337, 50, &wrote, AT);
        let climbing = Heads(Arc::new(Mutex::new(vec![(30511, 45, 1), (30512, 45, 1)])));
        let h = height_in_a_new_action(&m, AT + 5, &climbing, &wrote).expect("the nodes reach the block");
        assert!(h >= 50, "victim: a buyer who confirmed and at once reads the order and is shown the state before it: head {h}");
        let stuck = Heads(Arc::new(Mutex::new(vec![(30511, 45, 0), (30512, 45, 0)])));
        let f = height_in_a_new_action(&m, AT + 5, &stuck, &wrote).expect_err("never reached: refused, not the old state");
        assert!(f.detail().starts_with("behind") && f.detail().contains("50"), "{}", f.detail());
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn a_floor_past_its_time_is_not_held_and_a_home_with_no_floor_reads_as_before() {
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let m = machine("stale");
        let wrote = table(&[30521, 30522]);
        let stuck = Heads(Arc::new(Mutex::new(vec![(30521, 7, 0), (30522, 7, 0)])));
        assert_eq!(height_in_a_new_action(&m, AT, &stuck, &wrote).expect("a head"), 7, "no floor written: the head at once");
        assert!(!file(&m).exists(), "a read writes no floor");
        landed(&m, 31_337, 50, &wrote, AT);
        assert_eq!(height_in_a_new_action(&m, AT + FRESH_SECS + 1, &stuck, &wrote).expect("a head"), 7, "victim: one whose local chain restarted from zero and whose reads would wait out every time");
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn a_floor_does_not_run_out_while_the_command_that_began_under_it_waits() {
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let m = machine("own-wait");
        let wrote = table(&[30561]);
        let stuck = Heads(Arc::new(Mutex::new(vec![(30561, 49, 0)])));
        landed(&m, 31_337, 50, &wrote, AT);
        for waited in [0, 61, FRESH_SECS + 1, 3 * FRESH_SECS] {
            let f = height_asked_at(&m, AT + 5, AT + 5 + waited, &stuck, &wrote).expect_err("victim: one who reads the balance after a transfer and, once the command has waited two minutes, is answered the state before it as read");
            assert!(f.detail().starts_with("behind"), "{waited}: {}", f.detail());
        }
        landed(&m, 31_337, 51, &wrote, AT + 100);
        assert!(height_asked_at(&m, AT + 5, AT + 101, &stuck, &wrote).is_err(), "what landed after the command began holds it too");
        assert_eq!(height_asked_at(&m, AT + 5, AT + 99, &stuck, &wrote).expect("a head"), 49, "a floor kept in the future, the clock set back since, holds nothing");
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn a_node_elsewhere_is_held_for_a_day_and_one_nearby_for_two_minutes() {
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let m = machine("elsewhere");
        let far = Table::new(31_337, vec!["https://eth.node.example:30571".into()]).expect("a table");
        let _ = far.chain.set(31_337);
        let stuck = Heads(Arc::new(Mutex::new(vec![(30571, 49, 0)])));
        landed(&m, 31_337, 50, &far, AT);
        for after in [FRESH_SECS + 1, FAR_SECS] {
            assert!(height_in_a_new_action(&m, AT + after, &stuck, &far).is_err(), "victim: one whose node is stuck for longer than two minutes, {after}: the next command answers the balance before the transfer");
        }
        assert_eq!(height_in_a_new_action(&m, AT + FAR_SECS + 1, &stuck, &far).expect("a head"), 49, "victim: one on a public test chain that was started again, refused for good");
        landed(&m, 10, 9, &table(&[30572]), AT + FRESH_SECS + 1);
        assert_eq!(read(&m).rows.len(), 2, "a landing on another chain drops no floor still held");
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn a_node_taken_on_after_the_landing_is_held_for_two_minutes_unless_it_is_nearby() {
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let m = machine("taken-on");
        let far = |on: u64, port: u16| {
            let t = Table::new(on, vec![format!("https://eth.other.example:{port}")]).expect("a table");
            let _ = t.chain.set(on);
            t
        };
        landed(&m, 31_337, 50, &far(31_337, 30581), AT);
        let behind = Heads(Arc::new(Mutex::new(vec![(30582, 49, 0), (30583, 49, 0)])));
        let h = |after: u64, t: &Table| height_in_a_new_action(&m, AT + after, &behind, t);
        let f = h(5, &far(31_337, 30582)).expect_err("victim: one who sent, changed a slow node for another and is answered the balance before the transfer as read");
        assert!(f.detail().starts_with("behind") && f.detail().contains("50"), "{}", f.detail());
        assert_eq!(h(FRESH_SECS + 1, &far(31_337, 30582)).expect("a head"), 49, "victim: one who took on a node of a test chain with this number, refused for a day");
        assert_eq!(h(5, &table(&[30583])).expect("a head"), 49, "a chain on this machine with the same number is another chain");
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn the_newest_landing_on_a_chain_replaces_the_one_before_and_other_chains_keep_theirs() {
        let m = machine("replace");
        landed(&m, 31_337, 500, &table(&[30531]), AT);
        landed(&m, 10, 9, &table(&[30532]), AT);
        landed(&m, 31_337, 3, &table(&[30533]), AT + 1);
        let Kept { salt, rows: all } = read(&m);
        assert_eq!(all.iter().map(|l| (l.chain, l.block)).collect::<Vec<_>>(), vec![(10, 9), (31_337, 3)], "a lower block after a higher one is a chain started again");
        assert_eq!(all[1].marks, vec![eravon_chain::read::node_mark(&salt, "http://127.0.0.1:30533")]);
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn the_floor_kept_on_disk_names_no_node_and_holds_only_the_nodes_the_write_went_through() {
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let m = machine("marks");
        let secret = Table::new(31_337, vec!["https://eth.node.example/v2/a-secret-key".into(), "http://127.0.0.1:30541".into()]).expect("a table");
        landed(&m, 31_337, 50, &secret, AT);
        let kept = String::from_utf8(std::fs::read(file(&m)).expect("kept")).expect("text");
        for part in ["a-secret-key", "node.example", "127.0.0.1", "30541", "http"] {
            assert!(!kept.contains(part), "victim: one whose node address carries a key, readable in the machine folder, a backup or a sync of it: {part} in {kept}");
        }
        let other = machine("marks-elsewhere");
        landed(&other, 31_337, 50, &secret, AT);
        let (here, there) = (read(&m), read(&other));
        assert!(here.salt != there.salt && here.rows[0].marks.iter().all(|x| !there.rows[0].marks.contains(x)), "victim: one whose node is told by looking its mark up in a table made once for the well-known nodes");
        landed(&m, 10, 9, &secret, AT + 1);
        assert_eq!((read(&m).salt, read(&m).rows.len()), (here.salt, 2), "one salt a machine: the rows kept before still match");
        let _ = std::fs::remove_dir_all(&other);
        let behind = Heads(Arc::new(Mutex::new(vec![(30541, 45, 0), (30542, 45, 0)])));
        assert!(height_in_a_new_action(&m, AT + 5, &behind, &table(&[30541])).is_err(), "a node the write went through is held to the block");
        assert_eq!(height_in_a_new_action(&m, AT + 5, &behind, &table(&[30542])).expect("a head"), 45, "a node it did not go through is not");
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn a_floor_written_with_the_node_addresses_is_dropped_and_deleted_when_met() {
        let m = machine("addresses");
        let old = format!(r#"{{"chains":[{{"at":{AT},"block":50,"chain":31337,"nodes":["https://eth.node.example/v2/a-secret-key"]}}]}}"#);
        std::fs::write(file(&m), old).expect("laid");
        assert!(read(&m) == Kept::default() && !file(&m).exists(), "victim: one whose node key stays in the machine folder after the update");
        std::fs::write(file(&m), b"{\"chains\":").expect("cut short");
        assert!(read(&m) == Kept::default() && !file(&m).exists());
        landed(&m, 31_337, 50, &table(&[30551]), AT);
        assert_eq!(read(&m).rows.len(), 1, "and the next write keeps its own");
        let _ = std::fs::remove_dir_all(&m);
    }
}
