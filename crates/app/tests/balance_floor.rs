#![cfg(unix)]

mod common;

use common::{node, ok, Home, Node, Ran, Scene, PIN};

const NOW: &str = "1758412900";
const BEFORE: &str = "1111111111";
const AFTER: &str = "2222222222";

fn at(block: u64, held: &str) -> Scene {
    Scene { chain: Some(1), head: ok(&format!("\"0x{block:x}\"")), logs: Some("[]".into()), call: Some(format!("{:064x}", held.parse::<u64>().expect("a number"))), ..Scene::default() }
}

fn nodes(h: &Home, on: &[&Node]) {
    let list = on.iter().map(|n| n.url.clone()).collect::<Vec<_>>().join(",");
    let r = h.run(&["buyer-settings-endpoints", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", "1", "--nodes", &list], |_| {});
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
}

fn balance(h: &Home, patience_ms: &str) -> Ran {
    h.run(&["buyer-wallet-balance", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", "1"], |c| {
        c.env("ERAVON_PATIENCE_MS", patience_ms);
    })
}

fn landed(h: &Home, on: &[&Node], block: u64, ago: u64) {
    let table = eravon_chain::endpoints::Table::new(1, on.iter().map(|n| n.url.clone()).collect()).expect("a table");
    let m = h.machine();
    std::fs::create_dir_all(&m).expect("the machine folder");
    eravon_scan::floor::landed(&m, 1, block, &table, eravon_scan::floor::now() - ago);
}

fn refused(r: &Ran, victim: &str) {
    assert_eq!((r.code, r.out.member("reason").and_then(|v| v.as_str())), (4, Some("E_UNCHECKED")), "victim: {victim}: {}", r.text);
    assert!(!r.text.contains(BEFORE), "victim: {victim}, the balance before it still in the answer: {}", r.text);
}

#[test]
fn a_balance_after_a_transfer_is_the_one_after_it_or_is_refused() {
    let h = Home::new("balance-floor");
    let (n, late) = (node(), node());
    nodes(&h, &[&n]);
    n.set(at(64, BEFORE));
    let r = balance(&h, "0");
    assert!(r.code == 0 && r.text.contains(BEFORE), "read before anything was sent, and kept: {} {}", r.text, r.err);

    landed(&h, &[&n], 65, 0);
    refused(&balance(&h, "0"), "one who has just sent and whose only node has not reached that block, told exit 0 with the money still there, who sends it again");

    n.set(at(65, AFTER));
    let r = balance(&h, "0");
    assert!(r.code == 0 && r.text.contains(AFTER) && !r.text.contains(BEFORE), "the node at the block: answered: {} {}", r.text, r.err);

    n.set(Scene { fail: vec!["eth_blockNumber"], ..at(66, AFTER) });
    let r = balance(&h, "0");
    assert_eq!((r.code, r.out.member("reason").and_then(|v| v.as_str())), (4, Some("E_UNCHECKED")), "victim: a script whose node did not answer, told exit 0 with what an earlier run had kept: {}", r.text);

    nodes(&h, &[&n, &late]);
    n.set(at(65, AFTER));
    late.set(at(64, BEFORE));
    landed(&h, &[&n, &late], 65, 0);
    refused(&balance(&h, "0"), "one with two nodes, one behind, whose transfer is finished, answered the balance before it");
}

#[test]
fn a_command_that_waits_for_the_block_does_not_outwait_its_own_floor() {
    let h = Home::new("balance-outwait");
    let n = node();
    nodes(&h, &[&n]);
    n.set(at(64, BEFORE));
    assert_eq!(balance(&h, "0").code, 0);
    landed(&h, &[&n], 65, eravon_scan::floor::FRESH_SECS - 4);
    refused(&balance(&h, "200"), "one whose command waited past the two minutes the floor is kept for and then read the state before the transfer as this moment's");
}

struct Short(std::path::PathBuf);

impl Short {
    fn beside(h: &Home) -> Short {
        let m = std::path::Path::new("/tmp").join(format!("evb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&m);
        std::fs::create_dir_all(&m).expect("a machine folder with room for a door");
        let m = std::fs::canonicalize(&m).expect("its place");
        let ptr = eravon_os::machine::pointer_dir(&h.home);
        std::fs::create_dir_all(&ptr).expect("the pointer's folder");
        std::fs::write(ptr.join(eravon_os::machine::POINTER), format!("{}\n", m.display())).expect("the pointer");
        Short(m)
    }
}

impl Drop for Short {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Desktop(std::process::Child);

impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn desktop(h: &Home) -> Desktop {
    let script = h.root.join("desk.json");
    std::fs::write(&script, format!(r#"{{"steps":[{{"do":"pin","d":"{PIN}"}},{{"do":"unlock"}},{{"do":"seat","to":"buyer"}},{{"do":"page","to":"wallet"}},{{"do":"door-wait","n":"2"}}]}}"#)).expect("a script");
    let child = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
        .args(["drive", "--data", h.data_s(), "--now", NOW, "--script", script.to_str().expect("utf-8"), "--budget-ms", "60000"])
        .env(eravon_os::HOME_VAR, &h.home)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the desktop starts");
    let d = Desktop(child);
    let door = eravon_cli::door::place(&h.machine(), &h.data);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !door.exists() {
        assert!(std::time::Instant::now() < until, "the desktop opens its door at {}", door.display());
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    d
}

#[test]
fn a_balance_asked_through_the_desktop_right_after_a_transfer_waits_for_that_reading() {
    let mut h = Home::bare("bd");
    let short = Short::beside(&h);
    let made = h.run(&["buyer-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!((made.code, h.machine()), (0, short.0.clone()), "the vault is made: {} {}", made.text, made.err);
    h.address = made.get("address");
    let n = node();
    nodes(&h, &[&n]);
    n.set(at(64, BEFORE));
    let _desk = desktop(&h);
    let ask = || h.run(&["buyer-wallet-balance", "--desktop", h.data_s(), "--writer", "t", "--now", NOW, "--chain", "1"], |_| {});
    let r = ask();
    assert!(r.code == 0 && r.text.contains(BEFORE), "read before anything was sent: {} {}", r.text, r.err);
    landed(&h, &[&n], 65, 0);
    n.set(at(65, AFTER));
    let r = ask();
    assert!(r.code == 0 && r.text.contains(AFTER) && !r.text.contains(BEFORE), "victim: an agent working through an open desktop, refused at once for a reading the desktop had only to make again: {} {}", r.text, r.err);
}
