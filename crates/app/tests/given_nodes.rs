mod common;

use common::{Home, Node, PIN, PHRASE, Scene, node};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

const NOW: &str = "1758412800";

fn mainnet() -> Node {
    let n = node();
    n.set(Scene { chain: Some(1), logs: Some("[]".into()), ..Scene::default() });
    n
}

fn times(n: &Node) -> usize {
    n.questions.lock().unwrap().len()
}

fn proxy() -> (String, Arc<Mutex<Vec<String>>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let at = format!("http://{}", l.local_addr().expect("addr"));
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let kept = seen.clone();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut buf = [0u8; 512];
            let n = s.read(&mut buf).unwrap_or(0);
            kept.lock().unwrap().push(String::from_utf8_lossy(&buf[..n]).lines().next().unwrap_or_default().to_string());
            let _ = s.write_all(b"HTTP/1.1 502 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    (at, seen)
}

#[test]
fn a_command_that_runs_the_desktops_reads_itself_asks_the_nodes_it_is_given_and_none_the_home_keeps() {
    let h = Home::bare("given-nodes");
    let (kept, given) = (mainnet(), mainnet());
    for seat in ["seller", "buyer"] {
        let made = h.run(&[&format!("{seat}-vault-init"), "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
        assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    }
    let run = |verb: &str, more: &[&str]| {
        for n in [&kept, &given] {
            n.set(Scene { chain: Some(1), logs: Some("[]".into()), ..Scene::default() });
        }
        let mut a = vec![verb, "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN];
        a.extend(more);
        h.run(&a, |_| {})
    };
    let set = run("buyer-settings-endpoints", &["--chain", "1", "--nodes", &kept.url, "--endpoint", &given.url]);
    assert!(set.code == 0 && times(&given) == 0, "a verb that asks no node takes the flag and says nothing of it: {} {}", set.text, set.err);

    let file = h.root.join("table.json");
    std::fs::write(&file, format!("{{\"endpoints\":[\"{}\"],\"v\":\"{}\"}}", given.url, eravon_chain::table::V_TABLE)).expect("a table file");
    let file = file.display().to_string();
    let case = common::case_at(7);
    let order: &[&str] = &["--instance", &case];
    for (verb, own) in [("buyer-note-list", &[][..]), ("buyer-book-list", &[]), ("seller-wallet-flows", &["--scan", "true"]), ("buyer-wallet-tx", &[]), ("buyer-message-lines", order)] {
        let r = run(verb, own);
        assert!(times(&kept) > 0 && times(&given) == 0, "{verb}: with no flag the home's own node is asked: {} {}", r.text, r.err);
        for by in [["--endpoint", given.url.as_str()], ["--table", file.as_str()]] {
            let mut a = own.to_vec();
            a.extend(by);
            let r = run(verb, &a);
            assert_eq!(times(&kept), 0, "{verb} {}: victim, a script that changes nodes for one command and is answered by the node it left: {} {}", by[0], r.text, r.err);
            assert!(times(&given) > 0, "{verb} {}: the node given is asked: {} {}", by[0], r.text, r.err);
        }
    }

    let (way, seen) = proxy();
    let far = format!("http://node.invalid:{}", given.url.rsplit(':').next().unwrap_or_default());
    let r = run("buyer-note-list", &["--endpoint", &far, "--proxy", &way]);
    assert!(seen.lock().unwrap().iter().any(|l| l.contains("node.invalid")) && times(&kept) == 0, "victim: one who gives a proxy for one command and goes out without it: {:?} {} {}", seen.lock().unwrap(), r.text, r.err);
}
