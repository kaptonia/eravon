use eravon_chain as theirs;
use eravon_chain_page as ours;
use eravon_literals::constants as k7;

#[test]
fn the_facts_two_places_are_compared_by_are_the_desktops() {
    assert_eq!(ours::read::BLOCK_FACTS, theirs::judge::BLOCK_FACTS);
    assert_eq!(ours::read::TX_FACTS, theirs::judge::TX_FACTS);
    assert_eq!(ours::read::RECEIPT_FACTS, theirs::judge::RECEIPT_FACTS);
    assert_eq!(ours::read::RECEIPT_LOG_FACTS, theirs::judge::RECEIPT_LOG_FACTS);
}

#[test]
fn start_blocks_are_the_desktops() {
    let mut seen = 0;
    for n in k7::PRESETS.iter() {
        for (at, from) in ours::deploy::deployed(n.chain_id) {
            assert_eq!(theirs::deploy::deployed_at(n.chain_id, &at), Some(from), "{}", n.name);
            seen += 1;
        }
        let registry = n.registries.get().copied().unwrap_or(&[]).first().map(|r| r.address);
        for at in registry.into_iter().chain([k7::SUCCESSION_BOOK]) {
            let at: [u8; 20] = eravon::hexfmt::decode(at).unwrap().try_into().unwrap();
            let own = ours::deploy::deployed(n.chain_id).into_iter().find(|(a, _)| *a == at).map(|(_, b)| b);
            assert_eq!(own, theirs::deploy::deployed_at(n.chain_id, &at), "{}", n.name);
        }
        assert_eq!(ours::settled::margin_of(n.chain_id), theirs::settled::margin_of(n.chain_id), "{}: how deep a block is settled", n.name);
    }
    assert!(seen >= 10, "{seen}");
}

#[test]
fn nearby_hosts_are_told_alike() {
    for host in [
        "node.example", "127.0.0.1", "localhost", "a.localhost", "10.1.2.3", "192.168.0.4", "172.16.9.9", "169.254.1.1", "100.64.0.1", "100.128.0.1", "0.0.0.0", "[::1]", "[::]", "[fe80::1]", "[fd00::1]", "[2001:db8::1]", "[::ffff:127.0.0.1]",
        "[::ffff:8.8.8.8]", "printer", "nas.local", "gw.lan", "x.internal", "y.home.arpa", "NODE.LAN", "node.example.", "8.8.8.8",
    ] {
        let url = format!("https://{host}/rpc");
        assert_eq!(ours::deploy::public_node(&url), theirs::deploy::public_node(&url), "{host}");
    }
    let near = vec!["http://127.0.0.1:8545".to_string(), "https://10.0.0.7/".to_string()];
    assert!(!ours::deploy::asks_an_index(1, &near) && !theirs::deploy::preset_in(1, &near.join(" ")));
    let open = [near, vec!["https://node.example/".to_string()]].concat();
    assert!(ours::deploy::asks_an_index(1, &open) && theirs::deploy::preset_in(1, &open.join(" ")));
    assert!(!ours::deploy::asks_an_index(424_242, &open) && !theirs::deploy::preset_in(424_242, &open.join(" ")));
}

#[test]
fn a_node_refusal_reads_alike() {
    theirs::fault::name_contract_errors();
    let sel = |sig: &str| eravon::hexfmt::encode(&eravon::cryptox::keccak256(sig.as_bytes())[..4]);
    let mut said: Vec<String> = Vec::new();
    for (m, code) in [
        ("insufficient funds", -32000), ("nonce too low", -32000), ("already known", -32000), ("execution reverted", 3), ("execution reverted: Not seller", -32000), ("rate limit exceeded", -32005), ("the method eth_x does not exist/is not available", -32601),
        ("unauthorized", -32000), ("invalid chain id for signer", -32000), ("header not found", -32000), ("weird", 35), ("exceeds block gas limit", -32000),
    ] {
        said.push(format!("{{\"code\":{code},\"message\":\"{m}\"}}"));
    }
    for data in [sel("WindowClosed()"), sel("NoMember()"), "0x".to_string(), "0x0102".to_string(), format!("0x4e487b71{:064x}", 0x11), format!("{}{:064x}{:064x}{:064x}{}", sel("CallFailed(uint256,bytes)"), 0, 64, 4, &sel("WindowClosed()")[2..])] {
        said.push(format!("{{\"code\":3,\"data\":\"{data}\",\"message\":\"execution reverted\"}}"));
    }
    said.push("not json at all".into());
    for s in said {
        let (a, b) = (ours::fault::node_refusal(&s), theirs::fault::node_refusal(&s));
        assert_eq!((a.name(), a.detail()), (b.name(), b.detail()), "{s}");
        assert_eq!(ours::fault::reverted(&a), theirs::fault::reverted(&b), "{s}");
        assert_eq!(format!("{:?}", ours::fault::contract_of(&a)), format!("{:?}", theirs::fault::contract_of(&b)), "{s}");
    }
}
