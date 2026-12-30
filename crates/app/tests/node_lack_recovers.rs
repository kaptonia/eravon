mod common;

use common::board::{Board, ENDS, FIRST_ENDS, answer, body_of, node_on, shop};
use eravon_goods::goods as goods;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

fn lapsing(board: &Arc<Mutex<Board>>, left: &Arc<AtomicUsize>, asked: &Arc<AtomicUsize>) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let (board, left, asked) = (board.clone(), left.clone(), asked.clone());
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (board, left, asked) = (board.clone(), left.clone(), asked.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let Some(body) = body_of(&mut s) else { return };
                let call = body.contains("\"eth_call\"");
                asked.fetch_add(usize::from(call), Ordering::SeqCst);
                let lapse = call && left.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).is_ok();
                let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                let out = if lapse {
                    format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":-32601,\"message\":\"the method eth_call does not exist/is not available\"}}}}")
                } else {
                    answer(&body, &board)
                };
                let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    url
}

#[test]
fn a_node_that_says_once_it_lacks_a_method_and_recovers_does_not_keep_the_products_from_going_up_again() {
    let s = shop();
    let (data, me) = (s.h.data_s().to_string(), s.h.address.clone());
    let ids = ["one", "two", "three"];
    let mut waiting = Vec::new();
    for (n, id) in ids.iter().enumerate() {
        let v = s.version(n as u64 + 1, &me, FIRST_ENDS, true);
        s.keep(id, 1, &v, FIRST_ENDS);
        let r = s.on_chain("seller-product-post", &["--id", id]);
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
        let next = s.version(n as u64 + 11, "0x00000000000000000000000000000000000000d4", ENDS, true);
        s.keep(id, 2, &next, ENDS);
        waiting.push(next);
    }
    let (left, asked) = (Arc::new(AtomicUsize::new(1)), Arc::new(AtomicUsize::new(0)));
    let (steady, lapses) = (node_on(&s.board), lapsing(&s.board, &left, &asked));
    let set = s.run("seller-settings-endpoints", &["--chain", "1", "--nodes", &format!("{steady},{lapses}")]);
    assert_eq!(set.code, 0, "{} {}", set.text, set.err);
    let up = || waiting.iter().filter(|v| s.board.lock().unwrap().posts.iter().any(|p| p.doc == v.listing)).count();
    let round = || s.run("seller-watch", &["--scan", "true", "--send", "true", "--wait", "1", "--log-index", &steady]);
    let first = round();
    assert_eq!(left.load(Ordering::SeqCst), 0, "the node said it lacks the method: {} {}", first.text, first.err);
    let before = asked.load(Ordering::SeqCst);
    let mut said = format!("{} up after the round it lapsed in: {} {}", up(), first.text, first.err);
    for _ in 0..3 {
        if up() == ids.len() {
            break;
        }
        let r = round();
        said.push_str(&format!("\n{} up: {} {}", up(), r.text, r.err));
    }
    assert_eq!(up(), ids.len(), "victim: a seller who changed the payout address and whose products wait a day for a second node, because one node said once that it lacks a method: {said}");
    assert!(asked.load(Ordering::SeqCst) > before, "the node is asked again");
    let rows = goods::list(&data, &me, "").expect("the list");
    assert!(ids.iter().all(|id| rows.iter().any(|r| r.id == *id && r.version == 2 && r.pending.is_empty())), "{rows:?}");
}
