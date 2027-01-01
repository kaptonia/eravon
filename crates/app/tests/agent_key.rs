#![cfg(unix)]

mod common;

#[path = "../../eravon-casepost-stand/src/stand/mod.rs"]
#[allow(dead_code)]
mod stand;

use common::{Home, Ran};
use eravon::json::Value;
use eravon_buyer::agent::{self, Handed, Pair, Terms};
use eravon_store::vault::Seat;
use std::path::{Path, PathBuf};

const WALLET: &str = "https://eravon.shop.example";
const SITE: &str = "127.0.0.1:9";
const T: u64 = 1_767_200_000;
const KEY: [u8; 32] = [0x31; 32];
const OWNER: [u8; 32] = [0x32; 32];

fn addr(k: &[u8; 32]) -> String {
    stand::keys::address(k)
}

struct Cloud {
    home: Home,
    data: PathBuf,
    pass: PathBuf,
    post: stand::Running,
}

impl Cloud {
    fn new(tag: &str) -> Cloud {
        let home = Home::bare(tag);
        let (data, pass) = (home.root.join("agent"), home.root.join("keep").join("passcode"));
        Cloud { home, data, pass, post: stand::start(&stand::Knobs::default()).expect("the local stand listens") }
    }

    fn run(&self, args: &[&str], at: u64) -> Ran {
        let now = at.to_string();
        let mut a = args.to_vec();
        a.extend(["--data", self.data.to_str().expect("utf-8"), "--passcode-file", self.pass.to_str().expect("utf-8"), "--now", &now]);
        let post = format!("directory={};inbox={};files={}", self.post.relay, self.post.relay, self.post.files);
        self.home.run(&a, |c| {
            c.env("ERAVON_POST_STATIONS", post).env("LANG", "en_US.UTF-8");
        })
    }

    fn with_word(&self, args: &[&str], at: u64) -> Ran {
        let (now, pin) = (at.to_string(), std::fs::read_to_string(&self.pass).expect("the passcode"));
        let mut a = args.to_vec();
        a.extend(["--data", self.data.to_str().expect("utf-8"), "--passcode", pin.trim(), "--now", &now]);
        self.home.run(&a, |_| {})
    }

    fn pair(&self, at: u64) -> Pair {
        let r = self.run(&["agent-pair", "--wallet", WALLET, "--seat", "buyer"], at);
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
        assert!(r.get("link").starts_with(&format!("{WALLET}/#pair=")), "{}", r.text);
        Pair::read(r.get("link").split_once('#').map_or("", |(_, f)| f)).expect("the wallet page reads it")
    }

    fn import(&self, line: &str, at: u64, more: &[&str]) -> Ran {
        let mut a = vec!["agent-import", "--line", line];
        a.extend_from_slice(more);
        self.run(&a, at)
    }
}

fn terms(payout: &str, chains: &[u64], at: u64) -> Terms {
    Terms { address: addr(&KEY), seat: Seat::Buyer, payout: payout.to_string(), fund: None, chains: chains.to_vec(), at }
}

fn key_line(p: &Pair, t: &Terms) -> String {
    agent::sealed(&Handed::Key { terms: t.clone(), key: KEY, id: p.id.clone(), owner: addr(&OWNER), site: SITE.into() }, &p.half).expect("sealed")
}

fn change_line(p: &Pair, t: &Terms, by: &[u8; 32]) -> String {
    agent::sealed(&Handed::Change { terms: t.clone(), sig: agent::signed(by, &t.change_text()).expect("signed") }, &p.half).expect("sealed")
}

fn at(c: u8) -> String {
    format!("0x{}", format!("{c:02x}").repeat(20))
}

fn says(r: &Ran, name: &str) -> bool {
    r.code != 0 && r.text.contains(name)
}

fn all_bytes(at: &Path, out: &mut Vec<u8>) {
    for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
        match e.path().is_dir() {
            true => all_bytes(&e.path(), out),
            false => out.extend(std::fs::read(e.path()).unwrap_or_default()),
        }
    }
}

#[test]
fn the_key_lands_with_its_address_locked_and_only_the_owner_changes_it() {
    let c = Cloud::new("agent-key");
    let p = c.pair(T);
    assert_eq!(c.pair(T + 30), p, "victim: one whose agent ran the step twice and whose line no longer opens");
    let line = key_line(&p, &terms(&at(0xa5), &[8453], T));
    let cut = c.import(&line[..line.len() - 9], T + 60, &[]);
    assert!(says(&cut, agent::E_KEY_LINE), "a line with its end missing is told apart from one for another pairing: {}", cut.text);
    let r = c.import(&line, T + 60, &[]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!((r.get("address"), r.get("payout"), r.get("key")), (addr(&KEY), at(0xa5), "added".to_string()), "{}", r.text);
    let m = r.out.member("messages").expect("messages");
    assert!(m.member("on") == Some(&Value::Bool(true)) && m.member("why") == Some(&Value::Null), "the inbox is published in the same step: {}", r.text);
    assert!(!r.text.contains(&line) && !r.err.contains(&line), "the line is not said back");
    let mut disk = Vec::new();
    all_bytes(&c.data, &mut disk);
    let hex = eravon::hexfmt::encode(&KEY);
    assert!(!disk.windows(64).any(|w| w.eq_ignore_ascii_case(&hex.as_bytes()[2..])) && !disk.windows(32).any(|w| w == KEY), "the key is sealed on disk");
    assert_eq!(c.import(&line, T + 90, &[]).get("key"), "already", "the same line again changes nothing");

    for (args, name) in [
        (vec!["buyer-payout-set", "--who", "0x1111111111111111111111111111111111111111"], "E_BOUND"),
        (vec!["buyer-vault-rotate"], "E_BOUND_VERB"),
        (vec!["buyer-backup-export", "--out", "/nowhere/x"], "E_BOUND_VERB"),
        (vec!["buyer-chain-add", "--preset", "1"], "E_BOUND_VERB"),
        (vec!["buyer-login-sign", "--link", "eravon://login?n=0123456789abcdef"], "E_BOUND_VERB"),
        (vec!["buyer-address-prove", "--link", "eravon://prove?n=0123456789abcdef"], "E_BOUND_VERB"),
    ] {
        let r = c.run(&args, T + 100);
        let r = if args[0].ends_with("-sign") || args[0].ends_with("-prove") { c.with_word(&args, T + 100) } else { r };
        assert!(says(&r, name), "victim: one whose agent a message talked into {}: {} {}", args[0], r.text, r.err);
    }
    let moved = c.run(&["buyer-order-sign", "--link", "eravon.pay/1:AA", "--candidate", "0", "--chain", "8453", "--endpoint", "http://127.0.0.1:9", "--payout", "0x1111111111111111111111111111111111111111"], T + 100);
    assert!(moved.code != 0, "{}", moved.text);

    let new = terms(&at(0xb6), &[10, 8453], T + 200);
    let forged = c.import(&change_line(&p, &new, &KEY), T + 210, &[]);
    assert!(says(&forged, agent::E_KEY_OWNER), "victim: one whose refunds are moved by whoever holds the agent's own key: {}", forged.text);
    let r = c.import(&change_line(&p, &new, &OWNER), T + 210, &[]);
    assert_eq!((r.code, r.get("payout"), r.get("key")), (0, at(0xb6), "changed".into()), "{} {}", r.text, r.err);
    let old = c.import(&change_line(&p, &terms(&at(0xa5), &[10, 8453], T + 150), &OWNER), T + 220, &[]);
    assert!(says(&old, agent::E_KEY_OLDER), "victim: one whose agent is handed an older line and refunds go to the address left behind: {}", old.text);
    let fewer = c.import(&change_line(&p, &terms(&at(0xb6), &[8453], T + 300), &OWNER), T + 310, &[]);
    assert!(says(&fewer, agent::E_KEY_CHAINS), "{}", fewer.text);
}

#[test]
fn a_new_cloud_computer_carries_on_with_the_folder_or_with_the_same_key_again() {
    let mut c = Cloud::new("agent-moves");
    let p = c.pair(T);
    let line = key_line(&p, &terms(&at(0xa5), &[8453], T));
    assert_eq!(c.import(&line, T + 10, &[]).code, 0);

    let first = c.home.home.clone();
    c.home.home = c.home.root.join("another");
    std::fs::create_dir_all(&c.home.home).expect("another computer");
    let r = c.import(&line, T + 20, &[]);
    assert!(r.code != 0 && r.text.contains("--take-over"), "the folder is here and the computer is new: {} {}", r.text, r.err);
    let r = c.import(&line, T + 20, &["--take-over", "true"]);
    assert_eq!((r.code, r.get("key")), (0, "already".into()), "victim: one whose agent's computer was replaced: {} {}", r.text, r.err);
    assert_eq!(c.import(&line, T + 30, &[]).code, 0, "taken over once and for all");

    c.home.home = c.home.root.join("a-third");
    std::fs::create_dir_all(&c.home.home).expect("one more computer");
    let pairs = |c: &Cloud, more: &[&str]| c.run(&[&["agent-pair", "--wallet", WALLET, "--seat", "buyer"], more].concat(), T + 35);
    assert!(pairs(&c, &[]).code != 0);
    let r = pairs(&c, &["--take-over", "true"]);
    assert_eq!((r.code, r.get("address"), r.get("key"), r.text.contains("\"takenOver\":true"), r.get("link")), (0, addr(&KEY), "already".into(), true, String::new()), "victim: an agent that reads a thing done as not done and pairs a second key: {} {}", r.text, r.err);
    let r = pairs(&c, &[]);
    assert!(says(&r, agent::E_KEY_HAVE), "without it a folder in use is refused as before: {}", r.text);

    c.home.home = first;
    std::fs::remove_dir_all(&c.data).expect("the folder is gone, the computer is not");
    let gone = c.import(&line, T + 40, &[]);
    assert!(says(&gone, agent::E_KEY_PAIRING), "{}", gone.text);
    let again = c.pair(T + 40);
    assert_ne!(again.half, p.half);
    let stale = c.import(&line, T + 50, &[]);
    assert!(says(&stale, agent::E_KEY_PAIRING) && stale.text.contains("agent-pair"), "an old line says what to do next: {}", stale.text);
    let r = c.import(&key_line(&again, &terms(&at(0xa5), &[8453], T + 45)), T + 60, &[]);
    assert_eq!((r.code, r.get("address")), (0, addr(&KEY)), "the same key once more, and its orders are its own: {} {}", r.text, r.err);
}

#[test]
fn a_folder_that_holds_somebody_is_not_an_agents() {
    let mut c = Cloud::new("agent-mixed");
    let h = Home::new("agent-owner");
    c.data = h.data.clone();
    c.home = h;
    std::fs::create_dir_all(c.pass.parent().expect("a folder")).expect("made");
    std::fs::write(&c.pass, common::PIN).expect("a passcode file");
    std::fs::set_permissions(&c.pass, std::os::unix::fs::PermissionsExt::from_mode(0o600)).expect("its owner only");
    let r = c.run(&["agent-pair", "--wallet", WALLET, "--seat", "buyer"], T);
    assert!(says(&r, agent::E_KEY_HOME), "victim: one who keeps his own wallet on this computer and whose agent is let into it: {} {}", r.text, r.err);
    for w in ["http://eravon.shop.example", "https://eravon.shop.example/path", "eravon.shop.example"] {
        let r = c.run(&["agent-pair", "--wallet", w, "--seat", "buyer"], T);
        assert!(says(&r, agent::E_KEY_WALLET), "{w}: {}", r.text);
    }
}
