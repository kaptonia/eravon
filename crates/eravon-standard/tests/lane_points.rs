use eravon_chain::endpoints::Table;
use eravon_chain::seam::Url;
use eravon_chain::transport::{Answer, Transport};
use eravon_standard::abi::{self, Val};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Seen {
    Same,
    OtherBlock,
    OtherHash(u64),
}

#[derive(Clone)]
struct Lane(Seen);

const HEAD: u64 = 64;

fn hash_of(n: u64) -> [u8; 32] {
    let mut w = [0u8; 32];
    w[..8].copy_from_slice(&n.to_be_bytes());
    w[31] = 0xab;
    w
}

fn hex(b: &[u8]) -> String {
    format!("0x{}", b.iter().map(|x| format!("{x:02x}")).collect::<String>())
}

fn quantity(t: &str) -> Option<u64> {
    u64::from_str_radix(t.trim().trim_matches('"').trim_start_matches("0x"), 16).ok()
}

impl Lane {
    fn answer_one(&self, _url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        let b = String::from_utf8_lossy(body).to_string();
        let id = b.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("0").to_string();
        let method = b.split("\"method\":\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("").to_string();
        let params = b.split("\"params\":[").nth(1).unwrap_or("").to_string();
        let first = params.split('"').nth(1).and_then(quantity);
        let tag = params.rsplit('"').nth(1).and_then(quantity);
        let result = match method.as_str() {
            "eth_chainId" => "\"0x1\"".to_string(),
            "eth_blockNumber" => format!("\"0x{HEAD:x}\""),
            "eth_getBlockByNumber" => {
                let n = first.unwrap_or(HEAD);
                format!("{{\"hash\":\"{}\",\"number\":\"0x{n:x}\",\"timestamp\":\"0x{:x}\"}}", hex(&hash_of(n)), 1_700_000_000 + 12 * n)
            }
            "eth_call" => {
                let tag = tag.unwrap_or(HEAD);
                let n = if self.0 == Seen::OtherBlock { tag + 1 } else { tag };
                let mut rows = vec![Val::Tuple(vec![Val::Bool(true), Val::Bytes(abi::encode(&[Val::u64(n)]))])];
                for i in 1..=3u64 {
                    let mut h = hash_of(tag - i);
                    if self.0 == Seen::OtherHash(i) {
                        h[0] ^= 0xff;
                    }
                    rows.push(Val::Tuple(vec![Val::Bool(true), Val::Bytes(abi::encode(&[Val::B32(h)]))]));
                }
                format!("\"{}\"", hex(&abi::encode(&[Val::Arr(rows)])))
            }
            _ => "null".to_string(),
        };
        Ok(Answer { status: 200, location: None, body: format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{result}}}").into_bytes() })
    }
}

impl Transport for Lane {
    fn post(&self, url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        eravon_chain::ask::each_question(body, |b| self.answer_one(url, b))
    }
}

#[test]
fn the_guild_lane_opens_only_when_the_block_and_all_three_hashes_read_through_the_multicall_agree_with_the_headers() {
    let table = Table::new(1, vec!["http://127.0.0.1:1".to_string()]).expect("a table");
    assert_eq!(eravon_standard::present::guild_lane(&Lane(Seen::Same), &table), Some(true), "the chain's own block and its true hashes: the lane opens");
    assert_eq!(eravon_standard::present::guild_lane(&Lane(Seen::OtherBlock), &table), None, "the contract reads another block number: not measured, no lane");
    for i in 1..=3 {
        assert_eq!(eravon_standard::present::guild_lane(&Lane(Seen::OtherHash(i)), &table), None, "point {i} of three has another hash: no lane");
    }
    assert_eq!(eravon_standard::present::block_ms(&Lane(Seen::Same), &table), Some(12_000), "the pace read off the same node is its slot");
}
