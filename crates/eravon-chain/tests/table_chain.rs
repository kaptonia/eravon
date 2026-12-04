use eravon_chain::endpoints::Table;
use eravon_chain::seam::Url;
use eravon_chain::transport::{Answer, Transport};
use eravon_literals::json::In;

#[derive(Clone)]
struct Nodes;

fn chain_at(port: u16) -> u64 {
    match port {
        32_101 | 32_102 => 1,
        32_201 | 32_202 => 10,
        _ => 0,
    }
}

fn answer(port: u16, q: &In) -> String {
    let id = match q.get("id") {
        Some(In::Int(n)) => n.to_string(),
        _ => "0".into(),
    };
    let chain = chain_at(port);
    let result = match q.get("method").and_then(In::as_str).unwrap_or_default() {
        "eth_chainId" => format!("\"0x{chain:x}\""),
        "eth_blockNumber" => "\"0x64\"".to_string(),
        "eth_getBlockByNumber" => r#"{"number":"0x64","timestamp":"0x6553f100","hash":"0x0000000000000000000000000000000000000000000000000000000000000064","baseFeePerGas":"0x7"}"#.to_string(),
        "eth_getBalance" => format!("\"0x{:x}\"", chain * 1000),
        _ => "null".to_string(),
    };
    format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#)
}

impl Transport for Nodes {
    fn post(&self, url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        let v = eravon_literals::json::read(body).expect("a JSON ask");
        let out = match &v {
            In::Arr(qs) => format!("[{}]", qs.iter().map(|q| answer(url.port, q)).collect::<Vec<_>>().join(",")),
            q => answer(url.port, q),
        };
        Ok(Answer { status: 200, location: None, body: out.into_bytes() })
    }
}

fn node(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

const WHO: &str = "0x00000000000000000000000000000000000000a1";

#[test]
fn two_tables_on_two_chains_read_side_by_side_each_on_its_own_chain() {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let _a = eravon_chain::action::open(None);
    let one = Table::new(1, vec![node(32_101), node(32_102)]).expect("a table on chain 1");
    let ten = Table::new(10, vec![node(32_201), node(32_202)]).expect("a table on chain 10");
    let reads: Vec<(u64, std::thread::JoinHandle<Vec<String>>)> = [one, ten]
        .into_iter()
        .map(|t| {
            let chain = t.on;
            let h = std::thread::spawn(move || {
                let _a = eravon_chain::action::open(None);
                (0..20).map(|_| eravon_chain::read::balance(&Nodes, &t, WHO, "latest").expect("its own chain reads").0).collect()
            });
            (chain, h)
        })
        .collect();
    for (chain, h) in reads {
        let got = h.join().expect("a reading thread");
        assert!(got.iter().all(|b| b.parse::<u64>().is_ok_and(|n| n == chain * 1000)), "table on chain {chain} read only its own chain's nodes: {got:?}");
    }
    for (chain, stray) in [(1, 32_201), (10, 32_101)] {
        let t = Table::new(chain, vec![node(stray)]).expect("a table");
        let f = eravon_chain::read::balance(&Nodes, &t, WHO, "latest").expect_err("a node on another chain is refused by its own table");
        assert_eq!(f.name(), "E_CHAIN_WRONG", "table on chain {chain} refused the stray node by name: {}", f.detail());
        let other = if chain == 1 { 10 } else { 1 };
        assert!(f.detail().contains(&format!("节点在链 {other},所选的网在链 {chain}")), "the refusal names the node's chain and the table's own: {}", f.detail());
    }
}
