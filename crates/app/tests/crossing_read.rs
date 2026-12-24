mod common;

use common::{node, Home, Scene, PIN};

const TX: &str = "0xa1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const BLOCK: &str = "0xb1390256224338dfea6760fc34f078b260be437078edcc67a5b75cb3d182a0f3";
const ARRIVES: &str = "0xed4fb22ea826f64e0348f1c2d2d1998c42fa0e905c89dd2b8afb75f911205ba4";
const DEPOSITED: &str = "0x0000000000000000000000000000000000000000000000000000000000000020000000000000000000000000000000000000000000000000000000000000020d0000000000000000000000000000000000000000000000007ce66c50e28400000000000000000000000000000000000000000000000000007ce66c50e2840000000000000007e17600d764ad0b000100000000000000000000000000000000000000000000000000000009f3330000000000000000000000003154cf16ccdb4c6d922629664174b904d80f2c3500000000000000000000000042000000000000000000000000000000000000100000000000000000000000000000000000000000000000007ce66c50e28400000000000000000000000000000000000000000000000000000000000000030d4000000000000000000000000000000000000000000000000000000000000000c000000000000000000000000000000000000000000000000000000000000000c41635f5fd000000000000000000000000a91c2397677b726e727befdd6bf047d03ee35db8000000000000000000000000a91c2397677b726e727befdd6bf047d03ee35db80000000000000000000000000000000000000000000000007ce66c50e28400000000000000000000000000000000000000000000000000000000000000000080000000000000000000000000000000000000000000000000000000000000000e73757065726272696467653130340000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";

fn word(address: &str) -> String {
    format!("0x{:0>64}", address.trim_start_matches("0x").to_ascii_lowercase())
}

fn log(address: &str, topics: &[String], data: &str, index: u64) -> String {
    let topics: Vec<String> = topics.iter().map(|t| format!("\"{t}\"")).collect();
    format!(r#"{{"address":"{address}","blockHash":"{BLOCK}","blockNumber":"0x30","data":"{data}","logIndex":"0x{index:x}","removed":false,"topics":[{}],"transactionHash":"{TX}","transactionIndex":"0x1"}}"#, topics.join(","))
}

#[test]
fn a_move_to_another_chain_is_followed_from_its_receipt_whichever_nodes_answer() {
    let mut h = Home::bare("crossing-read");
    let made = h.run(&["buyer-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address");
    // SAFETY: this test is the only one in its process; every read below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let nodes = [node(), node(), node()];
    eravon_vault::store::change_home(h.data_s(), &h.address, |s| {
        let main = eravon_seal::ground::Chain { nodes: nodes[..2].iter().map(|n| n.url.clone()).collect(), ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_MAINNET) };
        let base = eravon_seal::ground::Chain { nodes: vec![nodes[2].url.clone()], ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_BASE) };
        eravon_vault::chains::only(s, main);
        eravon_vault::chains::put(s, base, eravon_vault::chains::Measured::default());
    })
    .expect("the chains");
    eravon_store::writer::let_go(h.data_s());
    let lane = eravon_literals::ethbridge::lane(1, 8453).expect("the way to Base");
    let topic = |event: &str| eravon::hexfmt::encode(&eravon::cryptox::keccak256(event.as_bytes()));
    let logs = [
        log(lane.bridge.send, &[topic("ETHDepositInitiated(address,address,uint256,bytes)"), word(&h.address), word(&h.address)], &format!("0x{:064x}", 9), 297),
        log(lane.bridge.log, &[topic("TransactionDeposited(address,address,uint256,bytes)"), word("0x977f82a600a1414e583f7f13623f1ac5d58b1c0b"), word("0x4200000000000000000000000000000000000007"), format!("0x{:064x}", 0)], DEPOSITED, 298),
    ];
    for (n, chain) in nodes.iter().zip([1u64, 1, 8453]) {
        n.set(Scene {
            chain: Some(chain),
            receipt: (chain == 1).then(|| format!(r#"{{"blockHash":"{BLOCK}","blockNumber":"0x30","contractAddress":null,"effectiveGasPrice":"0x7","gasUsed":"0x5208","logs":[{}],"status":"0x1","transactionHash":"{TX}"}}"#, logs.join(","))),
            tx: (chain == 1).then(|| format!(r#"{{"blockNumber":"0x30","from":"{}","hash":"{TX}","input":"0x","to":"{}","value":"0x9"}}"#, h.address, lane.bridge.send)),
            ..Scene::default()
        });
    }
    let r = h.run(&["buyer-wallet-flows", "--data", h.data_s(), "--writer", "t", "--now", "1758412900", "--tx", TX, "--from-chain", "1", "--passcode", PIN], |_| {});
    assert_eq!(r.code, 0, "victim: a person whose move out of a chain can neither be followed nor finished, because its receipt is said to lack a member every node gave: {} {}", r.text, r.err);
    assert!(r.text.contains(ARRIVES), "the arrival on Base is worked out from that receipt: {}", r.text);
}
