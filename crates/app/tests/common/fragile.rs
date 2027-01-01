#![allow(dead_code)]

use crate::common::board::{answer, body_of, Board};
use std::io::Write;
use std::sync::{Arc, Mutex};

pub enum Act {
    Answer,
    Hang,
    Say(String),
    Refuse,
}

pub type Rule = Arc<dyn Fn(&Board, &str) -> Act + Send + Sync>;

pub fn dies_after(n: usize) -> Rule {
    Arc::new(move |b, _| if b.sent.len() >= n { Act::Hang } else { Act::Answer })
}

pub fn node(board: &Arc<Mutex<Board>>, chain: u64, rule: Rule) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let held = board.clone();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let (board, rule) = (held.clone(), rule.clone());
            std::thread::spawn(move || {
                let Some(body) = body_of(&mut s) else { return };
                let act = rule(&board.lock().unwrap_or_else(|e| e.into_inner()), &body);
                let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                let out = match act {
                    Act::Hang => return,
                    Act::Say(result) => format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}"),
                    Act::Refuse => format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":3,\"message\":\"execution reverted\",\"data\":\"0x\"}}}}"),
                    Act::Answer if body.contains("\"eth_chainId\"") => format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":\"0x{chain:x}\"}}"),
                    Act::Answer => answer(&body, &board),
                };
                let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    url
}
