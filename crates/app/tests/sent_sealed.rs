#![cfg(unix)]

mod common;

use common::{node, recorded, tree, Home, Node, Ran, Scene, CHAIN, PIN, TOKEN};
use eravon_cli::deskops::direct::{CALL_DIR, CHAIN_DIR};
use std::path::{Path, PathBuf};

const NOW: &str = "1758412800";
const PAYEE: &str = "0x5a7e19c4d3b2f6081e9d7c6b5a4f3e2d1c0b9a87";
const AMOUNT: &str = "739184265";
const LANDED: &str = "{\"blockNumber\":\"0x40\",\"gasUsed\":\"0x5208\",\"status\":\"0x1\",\"transactionHash\":\"0x00\"}";

fn hex_of(amount: &str) -> String {
    format!("{:x}", amount.parse::<u128>().expect("a number"))
}

fn read_in(files: &[(PathBuf, Vec<u8>)], words: &[String]) -> Vec<String> {
    let raw: Vec<Vec<u8>> = words.iter().filter(|w| w.len() >= 40).filter_map(|w| eravon::hexfmt::decode(&format!("0x{w}"))).collect();
    let mut out = Vec::new();
    for (at, bytes) in files {
        let text = format!("{}\n{}", at.display(), String::from_utf8_lossy(bytes)).to_ascii_lowercase();
        out.extend(words.iter().filter(|w| text.contains(w.as_str())).map(|w| format!("{w} in {}", at.display())));
        out.extend(raw.iter().filter(|r| bytes.windows(r.len()).any(|w| w == r.as_slice())).map(|_| format!("the raw bytes in {}", at.display())));
    }
    out
}

fn pay(h: &Home, n: &Node, token: bool) -> Ran {
    let mut a = vec!["buyer-wallet-send", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--endpoint", &n.url, "--chain", "31337", "--to", PAYEE, "--amount", AMOUNT, "--send", "true", "--wait", "0", "--passcode", PIN];
    if token {
        a.extend(["--token", TOKEN]);
    }
    h.run(&a, |_| {})
}

#[test]
fn no_file_a_send_leaves_says_whom_it_paid_or_how_much() {
    for (form, token) in [("coin", true), ("native", false)] {
        for (end, refuse) in [("taken", false), ("refused", true)] {
            let h = Home::new(&format!("sealed-{form}-{end}"));
            let n = node();
            n.set(Scene { refuse, call: Some(format!("{:064x}", 10u128.pow(18))), ..Scene::default() });
            let before = tree(&h.root);
            let r = pay(&h, &n, token);
            assert_eq!((r.code == 0, n.broadcasts()), (!refuse, 1), "{form}, {end}: handed over once: {} {}", r.text, r.err);
            let wrote: Vec<_> = tree(&h.root).into_iter().filter(|f| !before.contains(f)).collect();
            let calls = h.machine().join(CALL_DIR);
            assert!(wrote.iter().any(|(at, _)| at.starts_with(&calls)), "{form}, {end}: the call is kept for a resend: {:?}", wrote.iter().map(|(at, _)| at).collect::<Vec<_>>());
            let said = read_in(&wrote, &[PAYEE[2..].to_string(), AMOUNT.to_string(), hex_of(AMOUNT)]);
            assert!(said.is_empty(), "victim: a person whose machine is read by another while it is locked, who learns whom they paid and how much; {form}, {end}: {said:?}");
        }
    }
}

#[test]
fn the_call_goes_when_its_send_is_over() {
    let h = Home::new("sealed-over");
    let n = node();
    let calls = || tree(&h.machine().join(CALL_DIR)).len();
    n.set(Scene { refuse: true, ..Scene::default() });
    let _ = h.send(&n);
    assert_eq!(calls(), 1, "on its way: kept");
    n.set(Scene { latest: 1, pending: Some(1), ..Scene::default() });
    assert_eq!(h.send(&n).get("reason"), "E_V_SENT_VOID");
    assert_eq!(calls(), 0, "void: gone");
    let sent = h.send(&n);
    assert_eq!((sent.code, calls()), (0, 1), "{}", sent.text);
    n.set(Scene { receipt: Some(LANDED.into()), latest: 2, pending: Some(2), ..Scene::default() });
    let tx = sent.get("txHash");
    let r = h.run(&["buyer-direct-check", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--endpoint", &n.url, "--chain", "31337", "--passcode", PIN, "--tx", &tx], |_| {});
    assert_eq!((r.get("state").as_str(), calls()), ("included", 0), "landed: gone: {}", r.text);
}

fn payee(i: u8) -> String {
    format!("0x{}", eravon::hexfmt::encode(&eravon::cryptox::sha256(&[0x5e, i])[..20]).trim_start_matches("0x"))
}

fn value(i: u8) -> String {
    (739_184_260_000u128 + i as u128 * 7_919).to_string()
}

struct Old<'a> {
    h: &'a Home,
    machine: PathBuf,
}

impl Old<'_> {
    fn dir(&self, from: &str, i: u8) -> PathBuf {
        let a = |x: &str| -> [u8; 20] { eravon::hexfmt::decode(x).and_then(|b| b.try_into().ok()).expect("an account") };
        let mut word = [0u8; 32];
        word[16..].copy_from_slice(&value(i).parse::<u128>().expect("a number").to_be_bytes());
        eravon_send::sent::place(&self.machine, CHAIN, &a(from), &a(&payee(i)), &[], &word)
    }

    fn put(&self, at: &Path, text: &str) {
        std::fs::create_dir_all(at.parent().expect("a folder")).expect("the folder");
        std::fs::write(at, text).expect("written");
    }

    fn line(&self, dir: &Path, n: usize, from: &str, i: u8) {
        self.put(&dir.join(n.to_string()), &format!("{{\"from\":\"{}\",\"gasLimit\":\"21000\",\"maxFee\":\"3000000000\",\"nonce\":\"0x0\",\"priorityFee\":\"1\",\"to\":\"{}\",\"tx\":\"{}\"}}", from.to_ascii_lowercase(), payee(i), tx(i)));
    }

    fn call(&self, dir: &Path, i: u8) -> PathBuf {
        let name = dir.file_name().expect("a name");
        self.put(&self.machine.join(CHAIN_DIR).join(name), "31337");
        let at = self.machine.join(CALL_DIR).join(name);
        self.put(&at, &format!("{}\n0x\n{}", payee(i), value(i)));
        at
    }

    fn lay(&self) -> Laid {
        let me = self.h.address.clone();
        let gone = "0x00000000000000000000000000000000000000e9";
        let (flying, over, never, lost, shut) = (self.dir(&me, 1), self.dir(&me, 2), self.dir(&me, 3), self.dir(gone, 4), self.dir(gone, 6));
        self.line(&flying, 0, &me, 1);
        self.line(&over, 0, &me, 2);
        self.put(&over.join("1"), &format!("{{\"done\":\"{}\"}}", tx(2)));
        self.line(&lost, 0, gone, 4);
        let told = self.dir(gone, 8);
        self.line(&told, 0, gone, 8);
        self.put(&told.join("1"), &format!("{{\"done\":\"{}\"}}", tx(8)));
        let bare = self.dir(&me, 7);
        self.put(&bare.join("0"), &format!("{{\"nonce\":\"0x0\",\"tx\":\"{}\"}}", tx(7)));
        self.put(&bare.join("1"), &format!("{{\"void\":\"{}\"}}", tx(7)));
        eravon_send::sent::land(&shut, &eravon_send::sent::Seal::of(&[0x11; 32], &shut), 0, &[6; 32]).expect("another key's record");
        let calls = [self.call(&flying, 1), self.call(&over, 2), self.call(&never, 3), self.call(&lost, 4), self.call(&shut, 6), self.call(&told, 8)];
        let torn = self.machine.join(CALL_DIR).join("5".repeat(32));
        self.put(&torn, &format!("{}\n0x", payee(5)));
        Laid { flying, over, lost, bare, told, calls, torn }
    }
}

struct Laid {
    flying: PathBuf,
    over: PathBuf,
    lost: PathBuf,
    bare: PathBuf,
    told: PathBuf,
    calls: [PathBuf; 6],
    torn: PathBuf,
}

fn tx(i: u8) -> String {
    eravon::hexfmt::encode(&[0xa0 + i; 32])
}

const OURS: [u8; 6] = [1, 2, 3, 5, 7, 8];

fn words(of: &[u8]) -> Vec<String> {
    of.iter().copied().flat_map(|i| [payee(i)[2..].to_string(), value(i), hex_of(&value(i))]).collect()
}

fn by_command(h: &Home, data: &str) {
    let r = h.run(&["buyer-wallet-tx", "--data", data, "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
}

fn by_window(h: &Home, data: &str) {
    let script = h.root.join("open.json");
    std::fs::write(&script, format!(r#"{{"steps":[{{"do":"pin","d":"{PIN}"}},{{"do":"unlock"}}]}}"#)).expect("a script");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app")).args(["drive", "--data", data, "--now", NOW, "--script", script.to_str().expect("utf-8"), "--budget-ms", "60000"]).env(eravon_os::HOME_VAR, &h.home).output().expect("the desktop runs");
    assert!(o.status.success(), "{} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}

type Road = (&'static str, fn(&Home, &str));

const ROADS: [Road; 2] = [("command", by_command), ("window", by_window)];

fn at_home(h: &Home, data: &str, own: &Node) {
    own.set(Scene { chain: Some(1), logs: Some("[]".into()), ..Scene::default() });
    let r = h.run(&["buyer-settings-endpoints", "--data", data, "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", "1", "--nodes", &own.url], |_| {});
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
}

fn sent(h: &Home) -> Vec<(PathBuf, Vec<u8>)> {
    tree(&h.machine()).into_iter().filter(|(at, _)| at.to_string_lossy().contains("sent-direct")).collect()
}

fn resend(h: &Home, n: &Node, tx: &str) -> Ran {
    h.run(&["buyer-direct-resend", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--endpoint", &n.url, "--chain", "31337", "--passcode", PIN, "--tx", tx, "--wait", "0"], |_| {})
}

fn paid(n: &Node, i: usize, to: &str) -> bool {
    let to = eravon::hexfmt::decode(to).expect("hex");
    n.raws.lock().expect("raws").get(i).is_some_and(|b| b.windows(20).any(|w| w == to))
}

#[test]
fn what_an_older_version_left_in_the_clear_is_put_in_order_at_the_next_unlock() {
    for (road, unlock) in ROADS {
        let h = Home::new(&format!("sealed-old-{road}"));
        let own = node();
        at_home(&h, h.data_s(), &own);
        let old = Old { h: &h, machine: h.machine() };
        let laid = old.lay();
        let sent = || sent(&h);
        let was = sent();
        assert!(!read_in(&was, &words(&OURS)).is_empty(), "{road}: laid in the clear");
        let _ = h.run(&["buyer-wallet-tx", "--data", h.data_s(), "--writer", "t", "--now", NOW], |_| {});
        assert_eq!(sent(), was, "{road}: a locked wallet touches none of it");
        unlock(&h, h.data_s());
        let said = read_in(&tree(&h.root), &words(&OURS));
        assert!(said.is_empty(), "victim: a person who paid under an older version and updated, whose old payments are still read off the disk; {road}: {said:?}");
        assert_eq!(recorded(&laid.flying), vec![(0, [0xa1; 32])], "{road}: the one on its way is still asked after");
        assert!(!laid.over.exists() && !laid.bare.exists() && !laid.told.exists(), "{road}: one that anybody can read is over is gone, whoever sent it");
        assert_eq!(laid.calls.iter().map(|c| c.is_file()).collect::<Vec<_>>(), vec![true, false, false, true, true, false], "{road}: gone with no send behind it or its send over, kept otherwise");
        assert!(!laid.torn.exists(), "{road}: no send behind it");
        let after = sent();
        let others = [&laid.lost.join("0"), &laid.calls[3], &laid.calls[4]];
        assert!(others.iter().all(|at| was.iter().find(|f| f.0 == ***at).is_some_and(|f| after.contains(f))), "{road}: on its way from a key that is not here: not one byte of it moved");
        unlock(&h, h.data_s());
        assert_eq!(sent(), after, "{road}: put in order once, then left alone");

        let n = node();
        let resend = || resend(&h, &n, &tx(1));
        let call = std::fs::read(&laid.calls[0]).expect("the call");
        std::fs::remove_file(&laid.calls[0]).expect("taken away");
        let r = resend();
        assert!(r.code == 1 && r.text.contains("E_TX_NO_CALL") && n.broadcasts() == 0, "{road}: no call kept: said, nothing sent: {}", r.text);
        std::fs::write(&laid.calls[0], call).expect("put back");
        n.set(Scene { receipt: Some(LANDED.into()), only: Some(0), ..Scene::default() });
        let r = resend();
        assert_eq!((r.code, n.broadcasts()), (0, 1), "victim: a person whose stuck payment of an older version can no longer be sent again; {road}: {}", r.text);
        assert!(paid(&n, 0, &payee(1)), "{road}: to the one it was for");
        assert!(!laid.calls[0].exists(), "{road}: landed: its call is gone");
    }
}

#[test]
fn unlocking_one_home_moves_nothing_of_another_on_the_same_machine() {
    const OTHER: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
    for (road, unlock) in ROADS {
        let h = Home::new(&format!("sealed-two-{road}"));
        let next = h.root.join("next");
        std::fs::create_dir_all(&next).expect("a second data root");
        let next = next.to_str().expect("utf-8");
        let made = h.run(&["buyer-vault-init", "--chain", "1", "--data", next, "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", OTHER], |_| {});
        assert!(made.code == 0 && !made.get("address").eq_ignore_ascii_case(&h.address), "{road}: a second home with its own key: {} {}", made.text, made.err);
        let (own, n) = (node(), node());
        at_home(&h, h.data_s(), &own);
        at_home(&h, next, &own);

        n.set(Scene { refuse: true, ..Scene::default() });
        let _ = pay(&h, &n, false);
        let flying = n.hash(0);
        let old = Old { h: &h, machine: h.machine() };
        let dir = old.dir(&h.address, 1);
        old.line(&dir, 0, &h.address, 1);
        let call = old.call(&dir, 1);
        let was = sent(&h);
        assert_eq!(was.iter().filter(|(at, _)| at.starts_with(h.machine().join(CALL_DIR))).count(), 2, "{road}: one sealed, one of an older version");

        unlock(&h, next);
        assert_eq!(sent(&h), was, "victim: a person with two homes on one machine, whose payment on its way from the first can no longer be sent again, or is paid twice, once the second is opened; {road}");

        unlock(&h, h.data_s());
        let said = read_in(&sent(&h), &words(&[1]));
        assert!(said.is_empty() && call.is_file(), "{road}: put in order by its own home: {said:?}");
        assert_eq!(recorded(&dir), vec![(0, [0xa1; 32])], "{road}: still on its way");
        let after = sent(&h);
        unlock(&h, next);
        assert_eq!(sent(&h), after, "{road}: sealed by the first, left alone by the second");
        for (i, (tx, to)) in [(flying, PAYEE.to_string()), (tx(1), payee(1))].into_iter().enumerate() {
            n.set(Scene { receipt: Some(LANDED.into()), only: Some(i + 1), ..Scene::default() });
            let r = resend(&h, &n, &tx);
            assert!(r.code == 0 && n.broadcasts() == i + 2 && paid(&n, i + 1, &to), "{road}: sent again to the one it was for: {}", r.text);
        }
    }
}
