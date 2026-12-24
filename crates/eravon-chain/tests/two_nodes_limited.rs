use eravon_chain::endpoints::{resting, Table};
use eravon_chain::fault::R;
use eravon_chain::seam;
use eravon_chain::transport::{Answer, Transport};
use std::sync::{Arc, Mutex};

const LIMITED: [&str; 4] = ["eth_getLogs", "eth_getCode", "eth_getTransactionReceipt", "eth_getTransactionByHash"];
const WHO: &str = "0x0000000000000000000000000000000000000001";

#[derive(Clone, Default)]
struct Busy {
    asked: Arc<Mutex<Vec<(u16, String)>>>,
}

impl Transport for Busy {
    fn post(&self, url: &seam::Url, body: &[u8]) -> R<Answer> {
        eravon_chain::ask::each_question(body, |b| {
            let b = String::from_utf8_lossy(b).to_string();
            let cut = |k: &str| b.split(k).nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("0").trim_matches('"').to_string();
            let (id, method) = (cut("\"id\":"), cut("\"method\":"));
            self.asked.lock().unwrap().push((url.port, method.clone()));
            let said = match method.as_str() {
                m if LIMITED.contains(&m) => r#""error":{"code":-32005,"message":"rate limit exceeded"}"#,
                seam::M_CHAIN_ID => r#""result":"0x1""#,
                _ => r#""result":"0x10""#,
            };
            Ok(Answer { status: 200, location: None, body: format!(r#"{{"id":{id},"jsonrpc":"2.0",{said}}}"#).into_bytes() })
        })
    }
}

#[test]
fn a_chain_whose_only_two_nodes_both_limit_several_methods_is_still_read_by_the_others() {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let t = Busy::default();
    let table = Table::new(1, vec!["http://127.0.0.1:31971".into(), "http://127.0.0.1:31972".into()]).expect("a table");
    for m in LIMITED {
        for url in ["http://127.0.0.1:31971", "http://127.0.0.1:31972"] {
            let place = eravon_chain::endpoints::place_of(url);
            for _ in 0..3 {
                assert!(eravon_chain::ask::call_one(&t, &seam::NodeAt::new(url.to_string()), m, Vec::new()).is_err());
            }
            assert!(resting(&place, m).is_some(), "{m} rests at {url}");
        }
    }
    t.asked.lock().unwrap().clear();
    let read = eravon_chain::read::balance(&t, &table, WHO, "latest");
    assert_eq!(read.map(|(v, _)| v), Ok("16".to_string()), "victim: a person on the main network, whose two public nodes both limited three kinds of question and whose every read then failed unasked");
    eravon_chain::read::height(&t, &table).expect("nor is the head lost");
    let ports: std::collections::BTreeSet<u16> = t.asked.lock().unwrap().iter().map(|(p, _)| *p).collect();
    assert_eq!(ports.len(), 2, "both are asked");
    for m in LIMITED {
        assert!(resting(&eravon_chain::endpoints::place_of("http://127.0.0.1:31971"), m).is_some(), "{m} rests on, by itself");
    }
}
