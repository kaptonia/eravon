use eravon::json::Value;
use eravon_chain::judge::{self, Rule};
use eravon_chain::wire::{self, W};

fn w(s: &str) -> W {
    wire::parse(s.as_bytes()).expect("a wire value")
}

fn hash() -> Value {
    Value::Arr(vec![Value::Str(format!("0x{}", "ab".repeat(32)))])
}

const METHODS: [&str; 9] = ["eth_blockNumber", "eth_getTransactionCount", "eth_estimateGas", "eth_getBlockByNumber", "eth_feeHistory", "eth_getTransactionByHash", "eth_getTransactionReceipt", "eth_call", "eth_getLogs"];

#[test]
fn a_method_with_members_it_may_lack_reads_its_facts_and_those_members() {
    let p = hash();
    let mut with_maybe = 0;
    for method in METHODS {
        let Rule::Facts(facts) = judge::rule_of(method, &p) else { continue };
        let maybe = judge::maybe_of(method);
        if maybe.is_empty() {
            assert_eq!(judge::facts_of(method, &p), Some(facts), "{method}");
            continue;
        }
        with_maybe += 1;
        let mut want: Vec<&str> = facts.iter().chain(maybe).copied().collect();
        want.sort_unstable();
        want.dedup();
        let read = judge::facts_of(method, &p).expect("facts");
        assert_eq!(read.to_vec(), want, "{method}: its facts and the members it may lack, each once, in order");
        assert!(std::ptr::eq(read, judge::facts_of(method, &p).expect("facts")), "{method}: worked out once");
    }
    assert_eq!(with_maybe, 1);
    assert_eq!(judge::facts_of("eth_getTransactionReceipt", &p).map(<[&str]>::to_vec), Some(vec!["blockNumber", "contractAddress", "effectiveGasPrice", "gasUsed", "l1Fee", "logs", "status"]));
    let receipt = w("{\"status\":\"0x1\",\"l1Fee\":\"0x10\",\"logs\":[],\"blockNumber\":\"0x5\",\"gasUsed\":\"0x5208\"}");
    let read = judge::read_as_decided("eth_getTransactionReceipt", &p, &receipt).expect("read");
    assert_eq!(String::from_utf8_lossy(&eravon::json::canon_bytes(&read)), "{\"blockNumber\":\"0x5\",\"gasUsed\":\"0x5208\",\"l1Fee\":\"0x10\",\"logs\":[],\"status\":\"0x1\"}");
}
