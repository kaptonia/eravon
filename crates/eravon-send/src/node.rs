pub use eravon_chain::node::{
    address_said, already_taken, AsHeld, ask, ask_call, ask_named, balance, Endpoint, endpoint_at, FEE_FACTS,
    fee_reading, FeeReading, forget_serving, head_block, head_lag, head_time, index_at,
    IndexTable, Kind, Layer, MAX_HEAD_LAG, Next, next_after, node_why, NodeAddr, OneRead, read_index_table,
    read_index_table_by_default, Reading, Refusal, refusal_of, Said, said, said_trouble, say_layers, SEND_BACKOFF,
    serving, TIP_FACTS, tx_as_held, TX_FACTS, tx_known, wei, Wire,
};
pub(crate) use eravon_chain::node::Open;

pub fn nodes_of(g: &eravon_seal::ground::Ground, chain: u64) -> Vec<Endpoint> {
    let mut out: Vec<Endpoint> = g.of(chain).map(|c| c.specs().iter().filter_map(|spec| Endpoint::parse(spec)).collect()).unwrap_or_default();
    out.extend(g.rest_asked(chain).iter().map(|b| Endpoint { chain, url: NodeAddr::rest(b, chain) }));
    out
}

fn preset_index(c: &eravon_seal::ground::Chain, url: &str) -> bool {
    c.log_indexes_seeded.iter().any(|s| s == url) || eravon_chain::deploy::preset_index(c.chain_id, &c.registry, url).is_some()
}

pub fn log_index_in_use(c: &eravon_seal::ground::Chain, url: &str) -> bool {
    !preset_index(c, url) || eravon_chain::deploy::keeps_its_nodes(c.chain_id, &c.registry, &c.nodes)
}

pub fn log_indexes_of(g: &eravon_seal::ground::Ground) -> Vec<(u64, String)> {
    let mut out: Vec<(u64, String)> = Vec::new();
    for c in g.all() {
        for u in &c.log_indexes {
            if log_index_in_use(c, u) && eravon_net::parse(u).is_some() && !out.iter().any(|(x, y)| *x == c.chain_id && y == u) {
                out.push((c.chain_id, u.clone()));
            }
        }
    }
    out
}

pub fn index_table(g: &eravon_seal::ground::Ground) -> IndexTable {
    let mut t = IndexTable::default();
    for c in g.all() {
        for u in &c.log_indexes {
            if eravon_net::parse(u).is_none() || t.nodes.iter().any(|(x, y)| *x == c.chain_id && y == u) {
                continue;
            }
            let seeded = preset_index(c, u);
            if seeded && !eravon_chain::deploy::preset_registry(c.chain_id, &c.registry) {
                continue;
            }
            t.nodes.push((c.chain_id, u.clone()));
            if seeded {
                t.seeded.push((c.chain_id, u.clone()));
            }
        }
    }
    t
}

pub fn written_of(g: &eravon_seal::ground::Ground, chain: u64) -> Vec<String> {
    nodes_of(g, chain).into_iter().map(|e| e.url.for_transport().to_string()).collect()
}

pub fn settings_nodes(g: &eravon_seal::ground::Ground) -> Vec<Endpoint> {
    eravon_chain::action::take_asks_cap(g.log_asks.unwrap_or(eravon_chain::action::ASKS_DEFAULT));
    let mut out: Vec<Endpoint> = g.endpoints().iter().filter_map(|spec| Endpoint::parse(spec)).collect();
    for chain in g.chains() {
        out.extend(g.rest_asked(chain).iter().map(|b| Endpoint { chain, url: NodeAddr::rest(b, chain) }));
    }
    out
}

pub fn route_of(proxy: Option<&str>) -> eravon_net::Choice {
    use eravon_seal::machine::proxy::{NONE, SYSTEM};
    match proxy.map(str::trim) {
        None | Some(SYSTEM) => eravon_net::Choice::System,
        Some(NONE) => eravon_net::Choice::Off,
        Some(p) => eravon_net::proxy_of(p).map(eravon_net::Choice::Manual).unwrap_or(eravon_net::Choice::System),
    }
}

pub fn take_machine_route(proxy: Option<&str>) {
    eravon_net::follow_the_system();
    eravon_net::set_choice(route_of(proxy));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seeded_log_index_node_is_read_while_the_chain_reads_a_public_node_and_one_added_by_hand_always() {
        use eravon_seal::ground::{Chain, Ground, Standing};
        let chain_id = 11_155_111;
        let registry = eravon_chain::deploy::registry();
        let (seeded, own) = (eravon_chain::deploy::log_indexes_of(chain_id)[0].to_string(), "http://127.0.0.1:9/logs".to_string());
        let chain = |nodes: Vec<String>| Chain { nodes, log_indexes: vec![seeded.clone(), own.clone()], log_indexes_seeded: vec![seeded.clone()], ..Chain::new(chain_id, Standing::Write, registry, 0) };
        let read = |c: &Chain| log_indexes_of(&Ground { list: vec![c.clone()], ..Ground::default() }).into_iter().map(|(_, u)| u).collect::<Vec<_>>();
        let preset: Vec<String> = eravon_chain::deploy::nodes(chain_id).iter().map(|u| u.to_string()).collect();
        let forms = [
            ("every node a preset one", preset.clone(), vec![seeded.clone(), own.clone()]),
            ("one preset node beside one on this machine", vec![preset[1].clone(), "http://127.0.0.1:8545".into()], vec![seeded.clone(), own.clone()]),
            ("the owner's own public node alone", vec!["https://own.example/v1".into()], vec![seeded.clone(), own.clone()]),
            ("the owner's own public node beside one on this machine", vec!["http://127.0.0.1:8545".into(), "https://own.example".into()], vec![seeded.clone(), own.clone()]),
            ("a node on this machine alone", vec!["http://127.0.0.1:8545".into()], vec![own.clone()]),
            ("a node on this machine by name", vec!["http://localhost:8545".into()], vec![own.clone()]),
            ("nodes on a private network", vec!["http://192.168.1.7:8545".into(), "http://10.0.0.3:8545".into()], vec![own.clone()]),
            ("a node in a container of this machine", vec!["http://anvil:8545".into()], vec![own.clone()]),
            ("the nodes put back to the preset ones", preset.clone(), vec![seeded.clone(), own.clone()]),
        ];
        for (form, nodes, want) in forms {
            let c = chain(nodes);
            assert_eq!(read(&c), want, "{form}; victim: one with a public node of their own whose wide log reads that node refuses, and one on a fork or a private network at the preset chain id whose own anchors would read as not on chain");
            assert_eq!(log_index_in_use(&c, &own), true, "{form}: one added by hand is the owner's own");
            assert_eq!(c.log_indexes.len(), 2, "{form}: the list keeps both");
        }
        let other = Chain { registry: [0x77; 20], ..chain(preset) };
        assert_eq!(read(&other), vec![own.clone()], "a custom registry on the preset chain id is no chain this build knows");
    }

    #[test]
    fn a_seeded_log_index_node_is_read_only_when_the_table_of_that_read_holds_a_public_node() {
        use eravon_seal::ground::{Chain, Ground, Standing};
        let chain_id = 11_155_111;
        let registry = eravon_chain::deploy::registry();
        let nodes = eravon_chain::deploy::nodes(chain_id);
        let (seeded, own) = (eravon_chain::deploy::log_indexes_of(chain_id)[0].to_string(), "http://127.0.0.1:9/logs".to_string());
        let kept = Chain { nodes: nodes.iter().map(|u| u.to_string()).collect(), log_indexes: vec![seeded.clone(), own.clone()], log_indexes_seeded: vec![seeded.clone()], ..Chain::new(chain_id, Standing::Write, registry, 0) };
        let table = |urls: &[&str]| eravon_chain::settled::nodes_of(urls.iter().map(|u| eravon_chain::endpoints::place_of(u)).collect::<Vec<_>>().iter().map(String::as_str));
        let _a = eravon_chain::action::open(None);
        read_index_table(index_table(&Ground { list: vec![kept.clone()], ..Ground::default() }));
        let forms = [
            ("a read on the preset nodes the settings keep", table(&[nodes[0], nodes[1]]), vec![seeded.clone(), own.clone()]),
            ("a read on one preset node beside one on this machine", table(&[nodes[1], "http://127.0.0.1:8545"]), vec![seeded.clone(), own.clone()]),
            ("a read on an inline public node of the owner's", table(&["https://own.example/v1"]), vec![seeded.clone(), own.clone()]),
            ("a read on inline nodes of this machine while the settings keep the preset ones", table(&["http://127.0.0.1:8545", "http://127.0.0.1:8546"]), vec![own.clone()]),
            ("a read on an inline node of a private network", table(&["http://192.168.1.7:8545"]), vec![own.clone()]),
        ];
        for (form, t, want) in forms {
            assert_eq!(eravon_chain::action::log_indexes_of(chain_id, &t), want, "{form}; victim: one on a fork, a private network or a local stand-in at the preset chain id whose logs would come from the real chain");
        }
        let other = Chain { registry: [0x77; 20], ..kept };
        let t = index_table(&Ground { list: vec![other], ..Ground::default() });
        assert_eq!(t.nodes, vec![(chain_id, own.clone())], "a custom registry on the preset chain id takes no preset log index node");
    }
}
