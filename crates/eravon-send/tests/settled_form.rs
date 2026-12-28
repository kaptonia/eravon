use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eravon::json::Value;
use eravon_chain::rpc::{Endpoint, Trouble};
use eravon_chain::scan::{self, LogFilter};
use eravon_chain::settled::{self, Keep};
use eravon_chain::wire::{self, W};
use eravon_send::checked::{Logs, Plain};

const CHAIN: u64 = 1;
const HEAD: u64 = 30_000_000;
const OURS: &str = "\"form\":\"eravon.settled-logs/2\"";
const THEIRS: &str = "zikaron.settled-logs";

fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("eravon-settled-form-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a folder");
    d
}

struct Node(&'static str, Arc<Mutex<Vec<u64>>>);

impl Endpoint for Node {
    fn call(&mut self, method: &str, params: &Value) -> Result<W, Trouble> {
        if method == "eth_getLogs" {
            let from = match params {
                Value::Arr(a) => a.first().and_then(|f| f.member("fromBlock")).and_then(|x| x.as_str()).and_then(|x| u64::from_str_radix(x.trim_start_matches("0x"), 16).ok()),
                _ => None,
            };
            self.1.lock().expect("asked").extend(from);
            return Ok(wire::parse(b"[]").expect("a list"));
        }
        Ok(wire::parse(b"null").expect("null"))
    }
    fn name(&self) -> String {
        self.0.into()
    }
    fn place(&self) -> String {
        self.0.into()
    }
}

fn read_from(keeper: Arc<dyn Keep>, to: u64) -> Vec<u64> {
    let asked: Arc<Mutex<Vec<u64>>> = Arc::default();
    let _a = eravon_chain::action::open(Some(keeper));
    let f = LogFilter { addresses: vec![[0x11; 20]], topics: Vec::new() };
    let nodes: Vec<Box<dyn Endpoint + Send>> = vec![Box::new(Node("http://a.test", asked.clone())), Box::new(Node("http://b.test", asked.clone()))];
    assert!(scan::logs_agreed(nodes, CHAIN, &f, 1_000, to).agreed);
    let mut asked = asked.lock().expect("asked").clone();
    asked.dedup();
    asked
}

fn files(at: &Path) -> Vec<(PathBuf, String)> {
    std::fs::read_dir(at).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())).map(|e| (e.path(), String::from_utf8_lossy(&std::fs::read(e.path()).unwrap_or_default()).into_owned())).filter(|(_, t)| t.contains("settled-logs")).collect()
}

#[test]
fn logs_kept_by_the_version_before_are_read_on_from_where_they_end_and_none_is_written_under_another_name() {
    let dir = folder("plain");
    let keep = || Arc::new(Logs(Plain(dir.clone()))) as Arc<dyn Keep>;
    assert_eq!(read_from(keep(), HEAD), [1_000], "nothing kept yet: the whole range");
    let kept = files(&Plain(dir.clone()).dir());
    assert!(!kept.is_empty(), "the read was kept");
    for (p, text) in &kept {
        assert!(text.contains(OURS) && !text.contains(THEIRS), "{}: {text}", p.display());
    }
    let settled_to = HEAD - settled::margin_of(CHAIN);
    assert_eq!(read_from(keep(), HEAD + 10), [settled_to + 1], "victim: whoever upgrades, and waits again for every chain read this home had already kept");
    let _ = std::fs::remove_dir_all(&dir);
}

const BEFORE: &str = r#"{"chainId":1,"filter":"{\"address\":[\"0x1111111111111111111111111111111111111111\"]}","form":"eravon.settled-logs/2","from":5,"logs":[],"nodes":"http://a.test","settled":900,"singleSource":false,"vouched":[]}"#;

fn reads_the_version_before(k: &dyn Keep, tag: &str) {
    k.save("old", BEFORE.as_bytes()).unwrap_or_else(|_| panic!("{tag}: kept"));
    let (key, e) = k.load("old").and_then(|b| settled::parse_entry(&b)).unwrap_or_else(|| panic!("{tag}; victim: whoever upgrades and reads every chain from the start again"));
    assert_eq!((key.chain, key.nodes.as_str(), e.from, e.settled), (1, "http://a.test", 5, 900), "{tag}");
}

#[test]
fn both_shelves_read_a_file_of_the_version_before_and_write_this_products_form() {
    let dir = folder("both");
    reads_the_version_before(&Logs(Plain(dir.clone())), "read with nothing unlocked");
    assert_eq!(files(&Plain(dir.clone()).dir()).into_iter().map(|(_, t)| t).collect::<Vec<_>>(), [BEFORE], "the file of the version before, byte for byte");
    let secret = [9u8; 32];
    let sealed = eravon_send::sent::logs_at(&dir, CHAIN, &[1; 20], &[2; 20], &secret);
    reads_the_version_before(&sealed, "the command line's own");
    let (key, entry) = sealed.load("old").and_then(|b| settled::parse_entry(&b)).expect("read");
    sealed.save("new", &settled::render_entry(&key, &entry)).unwrap_or_else(|_| panic!("kept"));
    let mut seen = 0;
    let mut stack = vec![dir.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let Some(base) = name.strip_suffix("-new") else { continue };
            let mut info = eravon_send::sent::LOGS_INFO.as_bytes().to_vec();
            info.extend_from_slice(base.as_bytes());
            let mut k = [0u8; 32];
            let _ = eravon_seal::crypto::hkdf_sha256(&secret, &info, &mut k);
            let bytes = std::fs::read(&p).expect("the sealed part");
            let (nonce, body) = bytes.split_at(24);
            let plain = eravon_seal::crypto::xchacha_open(&k, nonce.try_into().expect("a nonce"), name.as_bytes(), body).expect("opened");
            let text = String::from_utf8(plain).expect("text");
            assert!(text.contains(OURS) && !text.contains(THEIRS), "{text}");
            seen += 1;
        }
    }
    assert_eq!(seen, 1, "the sealed part was opened");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_name_inside_a_kept_log_or_filter_is_left_as_it_is() {
    let inside = br#"{"filter":"{\"form\":\"zikaron.settled-logs/2\"}","form":"zikaron.settled-logs/2","logs":[]}"#;
    let kept = settled::to_keep(inside);
    assert_eq!(String::from_utf8_lossy(&kept), r#"{"filter":"{\"form\":\"zikaron.settled-logs/2\"}","form":"eravon.settled-logs/2","logs":[]}"#);
    assert_eq!(settled::from_kept(&kept), inside);
    for other in [&b""[..], b"{}", b"\xff\xfe", br#"{"form":"eravon.settled-logs/1"}"#] {
        assert_eq!((settled::to_keep(other), settled::from_kept(other)), (other.to_vec(), other.to_vec()));
    }
}
