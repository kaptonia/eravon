mod common;

use common::{node, Home, PIN};

const NOW: &str = "1758412900";
const SEPOLIA: &str = "11155111";

fn asked(n: &common::Node) -> usize {
    n.questions.lock().unwrap_or_else(|e| e.into_inner()).len()
}

#[test]
fn a_named_chain_reads_and_sends_by_that_networks_nodes_or_is_refused_by_name() {
    let h = Home::new("run-chain");
    let (main, sep) = (node(), node());
    let set = |chain: &str, url: &str| h.run(&["buyer-settings-endpoints", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", chain, "--nodes", url], |_| {});
    let r = set("1", &main.url);
    assert_eq!(r.code, 0, "nodes for the home's chain: {} {}", r.text, r.err);
    let r = set(SEPOLIA, &sep.url);
    assert!(r.code != 0 && r.text.contains("E_CHAIN_NOT_ADDED") && r.text.contains(SEPOLIA), "nodes for a chain the home has not are refused by name: {} {}", r.text, r.err);
    let read = |chain: Option<&str>| {
        let mut a = vec!["buyer-wallet-balance", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN];
        if let Some(c) = chain {
            a.extend(["--chain", c]);
        }
        h.run(&a, |_| {})
    };
    let send = |chain: &str| {
        h.run(
            &[
                "buyer-wallet-send", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", chain, "--to", common::TO, "--token", common::TOKEN,
                "--amount", "1", "--send", "true",
            ],
            |_| {},
        )
    };
    for r in [read(Some(SEPOLIA)), send(SEPOLIA)] {
        assert_ne!(r.code, 0, "{} {}", r.text, r.err);
        assert!(asked(&main) == 0 && asked(&sep) == 0, "a chain the home has not reaches no node: {} {}", r.text, r.err);
    }
    let r = read(None);
    assert!(asked(&main) > 0 && asked(&sep) == 0, "no --chain: the home's network: {} {}", r.text, r.err);
    let h2 = Home::new("run-chain-none");
    let own = eravon_literals::constants::default_network().chain_id;
    let other = if own == 1 { SEPOLIA.to_string() } else { "1".to_string() };
    let r = h2.run(&["buyer-settings-endpoints", "--data", h2.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", &own.to_string(), "--nodes", &main.url], |_| {});
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    let m = asked(&main);
    for chain in [other.as_str()] {
        let read = h2.run(&["buyer-wallet-balance", "--data", h2.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", chain], |_| {});
        let send = h2.run(
            &[
                "buyer-wallet-send", "--data", h2.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", chain, "--to", common::TO, "--token", common::TOKEN,
                "--amount", "1", "--send", "true",
            ],
            |_| {},
        );
        for r in [read, send] {
            assert_ne!(r.code, 0, "{} {}", r.text, r.err);
            assert!(r.text.contains("E_CHAIN_NOT_ADDED") && r.text.contains(chain) && r.text.contains("chain-add"), "victim: one who names a chain the home never added; the refusal names it and says to add it: {}", r.text);
            assert_eq!(asked(&main), m, "nothing asked of another network's node: {}", r.text);
        }
    }
    for chain in ["424242"] {
        let r = h2.run(&["buyer-wallet-balance", "--data", h2.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", chain], |_| {});
        assert!(r.code != 0 && r.text.contains("E_CHAIN_NOT_ADDED") && r.text.contains("chain-add"), "a custom chain the home never added is refused by name, with the way to add it: {} {}", r.text, r.err);
        assert!(!r.text.contains("\"ok\":true"));
    }
    let r = h2.run(&["buyer-wallet-balance", "--data", h2.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", &common::CHAIN.to_string()], |_| {});
    assert!(!r.text.contains("E_CHAIN_WRONG") && !r.text.contains("没有端点表"), "the bench chain its nodes answer is read by them: {} {}", r.text, r.err);
}

#[test]
fn a_run_without_chain_keeps_to_its_homes_network_the_verbs_that_read_no_nodes_included() {
    let mut h = Home::bare("run-chain-home");
    let made = h.run(&["buyer-vault-init", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", common::PHRASE, "--chain", SEPOLIA], |_| {});
    assert_eq!(made.code, 0, "the home is made on Sepolia: {} {}", made.text, made.err);
    h.address = made.get("address");
    let usdc = eravon_literals::constants::SETTLEMENT_TOKENS_SEPOLIA.iter().find(|t| t.symbol == "USDC").expect("Sepolia's USDC").address.to_ascii_lowercase();
    let remove = |token: &str| h.run(&["buyer-settings-token-remove", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--token", token], |_| {});
    let r = remove(&usdc);
    assert_eq!(r.code, 0, "Sepolia's factory row is this run's: {} {}", r.text, r.err);
    assert!(r.text.contains(&usdc), "{}", r.text);
    let again = remove(&usdc);
    assert_ne!(again.code, 0, "gone from Sepolia's rows: {}", again.text);
    let main_usdc = eravon_literals::constants::PRESETS.iter().find(|n| n.chain_id == 1).and_then(|n| n.tokens.iter().find(|t| t.symbol == "USDC")).expect("mainnet USDC").address.to_ascii_lowercase();
    let r = h.run(&["buyer-settings-token-remove", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", "1", "--token", &main_usdc], |_| {});
    assert!(r.code != 0 && r.text.contains("E_CHAIN_NOT_ADDED") && r.text.contains("chain-add"), "victim: one whose Sepolia home a run without --chain reached past; the home made on Sepolia holds that one chain and mainnet's rows are refused by name: {} {}", r.text, r.err);
}
