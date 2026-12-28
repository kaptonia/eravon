use std::io::{Read, Write};

use eravon_literals::json::In;

pub fn node(answer: impl Fn(&str) -> String + Send + 'static) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let Ok(q) = eravon_literals::json::read(asked(&mut s).as_bytes()) else { continue };
            let one = |q: &In| {
                let id = q.get("id").map(|i| String::from_utf8_lossy(&eravon_literals::json::write_in(i)).into_owned()).unwrap_or_else(|| "1".into());
                format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{}}}"#, answer(q.get("method").and_then(In::as_str).unwrap_or_default()))
            };
            let out = q.as_arr().map_or_else(|| one(&q), |qs| format!("[{}]", qs.iter().map(one).collect::<Vec<_>>().join(",")));
            let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
        }
    });
    url
}

fn asked(s: &mut std::net::TcpStream) -> String {
    let (mut raw, mut buf) = (Vec::new(), [0u8; 4096]);
    loop {
        match s.read(&mut buf) {
            Ok(0) | Err(_) => return String::new(),
            Ok(n) => raw.extend_from_slice(&buf[..n]),
        }
        let text = String::from_utf8_lossy(&raw).to_string();
        let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
        let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
        if body.len() >= len {
            return body.to_string();
        }
    }
}
