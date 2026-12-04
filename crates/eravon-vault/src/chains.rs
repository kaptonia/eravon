use eravon::json::Value;
use eravon_literals::constants::{self as k7, Facts, Network};
use eravon_seal::ground::{Chain, Standing};

use crate::settings::Settings;

pub const OWN: &str = "eravonChains";
pub const GUILD_LANE: &str = "guildLane";
pub const BLOCK_MS: &str = "blockMs";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Measured {
    pub guild_lane: Option<bool>,
    pub block_ms: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct Record {
    pub chain: Chain,
    pub preset: Option<Network>,
    pub measured: Measured,
}

impl Record {
    pub fn id(&self) -> u64 {
        self.chain.chain_id
    }

    pub fn floor(&self) -> u64 {
        self.preset.map_or(self.chain.from_block, |n| n.records_first_block)
    }

    pub fn guild_lane(&self) -> bool {
        match self.preset {
            Some(n) => n.guild_lane,
            None => self.measured.guild_lane == Some(true),
        }
    }

    pub fn block_ms(&self) -> Option<u64> {
        match self.preset {
            Some(n) => Some(n.block_ms),
            None => self.measured.block_ms,
        }
    }

    pub fn pace_ms(&self) -> Option<u64> {
        self.block_ms().filter(|_| self.guild_lane())
    }

    pub fn facts(&self) -> Facts {
        Facts { floor: self.floor(), pace_ms: self.pace_ms() }
    }
}

pub fn record(s: &Settings, chain: u64) -> Option<Record> {
    let c = s.chain(chain)?.clone();
    let preset = k7::network_of(chain);
    let measured = if preset.is_some() { Measured::default() } else { measured_of(s, chain) };
    Some(Record { chain: c, preset, measured })
}

pub fn home_chain(s: &Settings) -> u64 {
    home_record(s).map_or(k7::default_network().chain_id, |c| c.chain_id)
}


pub fn home_record(s: &Settings) -> Option<&Chain> {
    s.chains.first()
}

fn own(s: &Settings) -> Option<&Value> {
    s.extra.iter().find(|(k, _)| k == OWN).map(|(_, v)| v)
}

fn measured_of(s: &Settings, chain: u64) -> Measured {
    let Some(cells) = own(s).and_then(|v| v.member(&chain.to_string())) else { return Measured::default() };
    Measured {
        guild_lane: match cells.member(GUILD_LANE) {
            Some(Value::Bool(b)) => Some(*b),
            _ => None,
        },
        block_ms: match cells.member(BLOCK_MS) {
            Some(Value::Int(n)) if *n > 0 => Some(*n),
            _ => None,
        },
    }
}

fn cells_of(m: Measured) -> Option<Value> {
    let mut v = Vec::new();
    if let Some(ms) = m.block_ms {
        v.push((BLOCK_MS.to_string(), Value::Int(ms)));
    }
    if let Some(b) = m.guild_lane {
        v.push((GUILD_LANE.to_string(), Value::Bool(b)));
    }
    (!v.is_empty()).then_some(Value::Obj(v))
}

fn settle(s: &mut Settings, mut map: std::collections::BTreeMap<u64, Measured>) {
    map.retain(|chain, _| s.chains.iter().any(|c| c.chain_id == *chain));
    let members: Vec<(String, Value)> = map.into_iter().filter_map(|(chain, m)| Some((chain.to_string(), cells_of(m)?))).collect();
    s.extra.retain(|(k, _)| k != OWN);
    if !members.is_empty() {
        s.extra.push((OWN.to_string(), Value::Obj(members)));
    }
}

fn kept(s: &Settings) -> std::collections::BTreeMap<u64, Measured> {
    s.chains.iter().filter(|c| k7::network_of(c.chain_id).is_none()).map(|c| (c.chain_id, measured_of(s, c.chain_id))).collect()
}

pub fn put(s: &mut Settings, c: Chain, m: Measured) {
    let id = c.chain_id;
    let mut map = kept(s);
    s.put_chain(c);
    if k7::network_of(id).is_none() {
        map.insert(id, m);
    }
    settle(s, map);
}

pub fn settle_one(s: &mut Settings, chain: u64, m: Measured) {
    let mut map = kept(s);
    if k7::network_of(chain).is_none() {
        map.insert(chain, m);
    }
    settle(s, map);
}

pub fn remove(s: &mut Settings, chain: u64) {
    let map = kept(s);
    s.chains.retain(|c| c.chain_id != chain);
    settle(s, map);
}

pub fn only(s: &mut Settings, c: Chain) {
    let map = kept(s);
    s.chains = vec![c];
    settle(s, map);
}

pub fn copy_from(to: &mut Settings, from: &Settings) {
    let map = kept(from);
    to.chains = from.chains.clone();
    settle(to, map);
}

pub fn of_preset(n: &Network) -> Chain {
    let logic = eravon::hexfmt::decode(k7::STANDARD_TABLE.logic).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).unwrap_or([0; 20]);
    Chain::new(n.chain_id, Standing::Earlier, logic, n.lowest_block())
}

pub fn custom(chain: u64, from_block: u64) -> Chain {
    let logic = eravon::hexfmt::decode(k7::STANDARD_TABLE.logic).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).unwrap_or([0; 20]);
    Chain::new(chain, Standing::Earlier, logic, from_block)
}

pub fn factory(n: &Network) -> Chain {
    Chain { nodes: k7::factory_of(n).iter().map(|u| (*u).to_string()).collect(), ..of_preset(n) }
}

pub const CELL_NAME: usize = 0;
pub const CELL_CHAIN: usize = 1;
pub const CELL_FROM: usize = 2;
pub const CELL_NODES: usize = 3;
pub const CELL_REST: usize = 4;
pub const CELL_CONTRACTS: usize = 5;
pub const CELL_TOKEN: usize = CELL_CONTRACTS + 8;
pub const CELLS: usize = CELL_TOKEN + 1;

pub fn fixed() -> [&'static str; 8] {
    [k7::PUBLIC_DEPLOYER, k7::MULTICALL3.get().copied().unwrap_or_default(), k7::STANDARD_TABLE.logic, k7::PANEL, k7::VERIFIER, k7::BOARD, k7::SUCCESSION_BOOK, k7::judge_registry()]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Missing(Vec<usize>),
    Whole(usize),
    Address(usize),
    Fixed(usize),
    Node(String),
    Rest(String),
    TestMode,
    Listed(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub chain: Chain,
    pub token: String,
}

fn cell(cells: &[String], i: usize) -> &str {
    cells.get(i).map_or("", |c| c.trim())
}

fn address_ok(a: &str) -> bool {
    a.len() == 42 && a.starts_with("0x") && a[2..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn wanted(cells: &[String]) -> Vec<usize> {
    let mut want = vec![CELL_CHAIN, CELL_FROM, CELL_NODES];
    want.extend(CELL_CONTRACTS..CELLS);
    want.into_iter().filter(|i| cell(cells, *i).is_empty()).collect()
}

pub fn of_preset_cells(n: &Network) -> Vec<String> {
    let mut cells = vec![String::new(), n.chain_id.to_string(), n.lowest_block().to_string(), k7::factory_of(n).join("\n"), String::new()];
    cells.extend(fixed().iter().map(|a| (*a).to_string()));
    cells.push(n.tokens.iter().find(|t| t.symbol == k7::SHEET_TOKEN).or(n.tokens.first()).map(|t| t.address.to_string()).unwrap_or_default());
    cells
}

pub fn blank_cells() -> Vec<String> {
    let mut cells = vec![String::new(); CELL_CONTRACTS];
    cells.extend(fixed().iter().map(|a| (*a).to_string()));
    cells.push(String::new());
    cells
}

pub fn asked_of(cells: &[String]) -> Result<Asked, Refused> {
    let missing = wanted(cells);
    if !missing.is_empty() {
        return Err(Refused::Missing(missing));
    }
    let whole = |i: usize| cell(cells, i).parse::<u64>().map_err(|_| Refused::Whole(i));
    let chain_id = whole(CELL_CHAIN).and_then(|c| if c == 0 { Err(Refused::Whole(CELL_CHAIN)) } else { Ok(c) })?;
    let from_block = whole(CELL_FROM)?;
    for (i, at) in fixed().iter().enumerate() {
        let typed = cell(cells, CELL_CONTRACTS + i);
        if !address_ok(typed) {
            return Err(Refused::Address(CELL_CONTRACTS + i));
        }
        if !typed.eq_ignore_ascii_case(at) {
            return Err(Refused::Fixed(CELL_CONTRACTS + i));
        }
    }
    let token = cell(cells, CELL_TOKEN).to_ascii_lowercase();
    if !address_ok(&token) {
        return Err(Refused::Address(CELL_TOKEN));
    }
    let mut nodes: Vec<String> = Vec::new();
    for u in cell(cells, CELL_NODES).split_whitespace() {
        if eravon_net::parse(u).is_none() {
            return Err(Refused::Node(u.to_string()));
        }
        if !nodes.iter().any(|x| x == u) {
            nodes.push(u.to_string());
        }
    }
    let mut rest: Vec<String> = Vec::new();
    for b in cell(cells, CELL_REST).split_whitespace() {
        let target = eravon_chain::rest::base_of(b).map_err(|_| Refused::Rest(b.to_string()))?;
        let service = target.authority();
        if !rest.iter().any(|x| eravon_chain::rest::service_key(x).is_some_and(|s| s == service)) {
            rest.push(target.url());
        }
    }
    let name = match k7::network_of(chain_id) {
        Some(_) => None,
        None => Some(cell(cells, CELL_NAME).to_string()).filter(|n| !n.is_empty()),
    };
    let preset = k7::network_of(chain_id);
    let from_block = preset.map_or(from_block, |n| n.lowest_block());
    let base = preset.map_or_else(|| of_logic(chain_id, from_block), |n| of_preset(&n));
    Ok(Asked { chain: Chain { name, nodes, rest, ..base }, token })
}

fn of_logic(chain_id: u64, from_block: u64) -> Chain {
    let logic = eravon::hexfmt::decode(k7::STANDARD_TABLE.logic).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).unwrap_or([0; 20]);
    Chain::new(chain_id, Standing::Earlier, logic, from_block)
}

pub fn may_add(s: &Settings, chain: u64) -> Result<(), Refused> {
    if s.test_mode() {
        return Err(Refused::TestMode);
    }
    if s.chain(chain).is_some() {
        return Err(Refused::Listed(chain));
    }
    Ok(())
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    NotAdded(u64),
    TestMode(u64),
}

pub fn open_on(s: &Settings, chain: u64) -> Result<(), Closed> {
    if s.chain(chain).is_some() {
        return Ok(());
    }
    if s.test_mode() { Err(Closed::TestMode(chain)) } else { Err(Closed::NotAdded(chain)) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Left {
    pub orders: usize,
    pub selling: usize,
    pub owed: Option<bool>,
    pub rotating: bool,
}

pub fn rotating_on(data: &str, me: &str, chain: u64) -> bool {
    let mut keys = vec![me.to_string()];
    keys.extend(crate::accounts::next_of(data, me));
    keys.iter().any(|k| crate::store::read_identity(data, k).is_ok_and(|t| t.rotation.iter().any(|p| p.chain == chain && !p.done)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    NotAdded,
    Main,
    Only,
    Orders(usize),
    Selling(usize),
    Owed,
    Unread,
    Rotating,
}

impl Kept {
    pub const fn word(self) -> &'static str {
        match self {
            Kept::NotAdded => "not-added",
            Kept::Main => "mainnet",
            Kept::Only => "only-chain",
            Kept::Orders(_) => "orders",
            Kept::Selling(_) => "selling",
            Kept::Owed => "owed",
            Kept::Unread => "unread",
            Kept::Rotating => "rotating",
        }
    }
}

pub fn removable(s: &Settings, chain: u64, left: Option<Left>) -> Result<(), Kept> {
    if s.chain(chain).is_none() {
        return Err(Kept::NotAdded);
    }
    if chain == k7::NETWORK_MAINNET.chain_id {
        return Err(Kept::Main);
    }
    if s.chains.len() < 2 {
        return Err(Kept::Only);
    }
    let Some(l) = left else { return Err(Kept::Unread) };
    if l.rotating {
        return Err(Kept::Rotating);
    }
    if l.orders > 0 {
        return Err(Kept::Orders(l.orders));
    }
    if l.selling > 0 {
        return Err(Kept::Selling(l.selling));
    }
    match l.owed {
        None => Err(Kept::Unread),
        Some(true) => Err(Kept::Owed),
        Some(false) => Ok(()),
    }
}


pub fn take_out(s: &mut Settings, chain: u64) -> Vec<String> {
    let services: Vec<String> = s.chain(chain).map(|c| c.rest.iter().filter_map(|b| eravon_chain::rest::service_key(b)).collect()).unwrap_or_default();
    remove(s, chain);
    services
}

pub fn set_nodes(s: &mut Settings, chain: u64, nodes: Vec<String>) -> bool {
    match s.chain_mut(chain) {
        Some(c) => {
            c.nodes = nodes;
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom(id: u64) -> Chain {
        Chain { nodes: vec![format!("http://127.0.0.1:{}", 30_000 + id % 1000)], ..Chain::new(id, Standing::Earlier, [7; 20], 40) }
    }

    #[test]
    fn a_known_chain_reads_its_preset_cells_and_one_not_known_reads_what_was_measured() {
        let mut s = Settings::default();
        only(&mut s, factory(&k7::NETWORK_MAINNET));
        let main = record(&s, 1).expect("the home's chain");
        assert_eq!((main.floor(), main.guild_lane(), main.block_ms(), main.pace_ms()), (0, true, Some(12_000), Some(12_000)));
        assert_eq!(main.chain.from_block, 0, "the record starts at the chain's lowest block");
        assert!(record(&s, 10).is_none(), "a chain not in the set has no record");
        put(&mut s, custom(8_453), Measured { guild_lane: Some(true), block_ms: Some(2_000) });
        put(&mut s, custom(42_161), Measured::default());
        let base = record(&s, 8_453).expect("added");
        assert_eq!((base.floor(), base.guild_lane(), base.pace_ms()), (40, true, Some(2_000)));
        let arb = record(&s, 42_161).expect("added");
        assert_eq!((arb.guild_lane(), arb.block_ms(), arb.pace_ms()), (false, None, None), "nothing measured reads as not measured: no lane, no pace");
        s.extra.push(("other".to_string(), Value::Bool(true)));
        put(&mut s, factory(&k7::NETWORK_SEPOLIA), Measured { guild_lane: Some(false), block_ms: Some(1) });
        let sep = record(&s, 11_155_111).expect("added");
        assert_eq!((sep.floor(), sep.guild_lane(), sep.block_ms()), (11_998_635, true, Some(12_000)), "a known chain never reads the member");
        assert!(own(&s).and_then(|v| v.member("11155111")).is_none(), "a known chain's cells are not written");
        remove(&mut s, 8_453);
        assert!(own(&s).and_then(|v| v.member("8453")).is_none(), "a removed chain's cells go with it");
        put(&mut s, Chain { from_block: 41, ..custom(8_453) }, Measured::default());
        assert!(!record(&s, 8_453).expect("added again").guild_lane(), "added again, the old lane does not come back");
        assert!(s.extra.iter().any(|(k, _)| k == "other"), "the home's other members stay");
    }

    fn sheet() -> Vec<String> {
        let mut c = blank_cells();
        c[CELL_CHAIN] = "4242".into();
        c[CELL_FROM] = "7".into();
        c[CELL_NODES] = "http://127.0.0.1:1 http://127.0.0.1:1".into();
        c[CELL_REST] = "https://api.example.org/v2/api https://api.example.org/v2/api".into();
        c[CELL_TOKEN] = "0x00000000000000000000000000000000000000AA".into();
        c
    }

    #[test]
    fn a_sheet_is_refused_at_the_cell_that_is_wrong_and_a_whole_one_is_an_earlier_chain_of_the_standard() {
        let a = asked_of(&sheet()).expect("a whole sheet");
        assert_eq!((a.chain.chain_id, a.chain.from_block, a.chain.standing, a.chain.nodes.len(), a.chain.rest.len()), (4242, 7, Standing::Earlier, 1, 1), "victim: a seller whose added chain is read as another role or with a node twice");
        assert_eq!(eravon::hexfmt::encode(&a.chain.registry).to_ascii_lowercase(), k7::STANDARD_TABLE.logic.to_ascii_lowercase(), "the record's contract cell is the standard's");
        assert_eq!(a.token, "0x00000000000000000000000000000000000000aa");
        let with = |i: usize, v: &str| {
            let mut c = sheet();
            c[i] = v.to_string();
            asked_of(&c)
        };
        let mut c = sheet();
        c[CELL_NODES].clear();
        c[CELL_TOKEN].clear();
        assert_eq!(asked_of(&c), Err(Refused::Missing(vec![CELL_NODES, CELL_TOKEN])), "every empty cell named, the name cell is not wanted");
        assert_eq!(with(CELL_CHAIN, "0"), Err(Refused::Whole(CELL_CHAIN)));
        assert_eq!(with(CELL_CHAIN, "18446744073709551616"), Err(Refused::Whole(CELL_CHAIN)), "past the widest chain number");
        assert_eq!(with(CELL_FROM, "x"), Err(Refused::Whole(CELL_FROM)));
        for i in 0..8 {
            assert_eq!(with(CELL_CONTRACTS + i, "0x1111111111111111111111111111111111111111"), Err(Refused::Fixed(CELL_CONTRACTS + i)), "victim: one who adds a chain whose contract {i} is not the one the product calls");
        }
        assert_eq!(with(CELL_CONTRACTS + 2, "0x12"), Err(Refused::Address(CELL_CONTRACTS + 2)));
        assert_eq!(with(CELL_TOKEN, "usdc"), Err(Refused::Address(CELL_TOKEN)));
        assert!(matches!(with(CELL_NODES, "not-a-node"), Err(Refused::Node(_))));
        assert!(matches!(with(CELL_REST, "http://api.example.org/v2/api"), Err(Refused::Rest(_))), "a REST row is https");
        let op = with(CELL_CHAIN, "10").expect("the OP row by number");
        assert_eq!((op.chain.from_block, op.chain.name.clone()), (k7::NETWORK_OP.lowest_block(), None), "a known chain keeps its own start and name whatever is typed");
    }

    #[test]
    fn a_test_mode_home_adds_no_chain_and_a_chain_is_added_once() {
        let mut s = Settings::default();
        only(&mut s, factory(&k7::NETWORK_SEPOLIA));
        assert_eq!(may_add(&s, 4242), Ok(()), "a home on Sepolia made by custom is a home like any");
        assert_eq!(may_add(&s, 11_155_111), Err(Refused::Listed(11_155_111)));
        s.testing = true;
        assert_eq!(may_add(&s, 4242), Err(Refused::TestMode), "victim: a test home that would read a chain its page does not show");
    }

    #[test]
    fn a_chain_is_removed_only_when_nothing_holds_it_and_the_reason_is_named() {
        let mut s = Settings::default();
        only(&mut s, factory(&k7::NETWORK_MAINNET));
        let free = Some(Left { orders: 0, selling: 0, owed: Some(false), rotating: false });
        assert_eq!(removable(&s, 1, free), Err(Kept::Main), "the mainnet is kept");
        assert_eq!(removable(&s, 4242, free), Err(Kept::NotAdded));
        only(&mut s, custom(4242));
        assert_eq!(removable(&s, 4242, free), Err(Kept::Only), "the home's one chain is kept");
        put(&mut s, factory(&k7::NETWORK_MAINNET), Measured::default());
        assert_eq!(removable(&s, 4242, Some(Left { orders: 2, ..free.unwrap_or_default() })), Err(Kept::Orders(2)), "victim: a buyer with an order not ended on it");
        assert_eq!(removable(&s, 4242, Some(Left { selling: 1, ..free.unwrap_or_default() })), Err(Kept::Selling(1)), "victim: a seller whose link still sells on it");
        assert_eq!(removable(&s, 4242, Some(Left { owed: Some(true), ..free.unwrap_or_default() })), Err(Kept::Owed), "victim: one with money still to claim on it");
        assert_eq!(removable(&s, 4242, Some(Left { owed: None, ..free.unwrap_or_default() })), Err(Kept::Unread), "money not read: cannot be judged");
        assert_eq!(removable(&s, 4242, None), Err(Kept::Unread), "nothing read: cannot be judged");
        assert_eq!(removable(&s, 4242, Some(Left { rotating: true, ..free.unwrap_or_default() })), Err(Kept::Rotating), "victim: one who removes a chain a key rotation stopped on, and then can neither finish it nor name the chain");
        assert_eq!(removable(&s, 4242, free), Ok(()));
    }

    #[test]
    fn a_removed_chain_takes_its_cells_and_names_its_rest_services_and_nodes_change_any_chain_of_the_set() {
        let mut s = Settings::default();
        only(&mut s, factory(&k7::NETWORK_MAINNET));
        put(&mut s, Chain { rest: vec!["https://api.example.org/v2/api".into()], ..custom(4242) }, Measured { guild_lane: Some(true), block_ms: Some(2_000) });
        assert!(set_nodes(&mut s, 4242, vec!["http://127.0.0.1:9".into()]), "an added chain's nodes change");
        assert!(set_nodes(&mut s, 1, vec!["http://127.0.0.1:8".into()]), "and the home's first chain's");
        assert!(!set_nodes(&mut s, 77, vec!["http://127.0.0.1:7".into()]), "a chain not added is not written");
        let c = s.chain(4242).cloned().expect("added");
        assert_eq!((c.chain_id, c.from_block, c.nodes.clone()), (4242, 40, vec!["http://127.0.0.1:9".to_string()]), "nodes change; the number and the start stay as made");
        let services = take_out(&mut s, 4242);
        assert!(services.len() == 1 && services[0].contains("api.example.org"), "the REST service whose key goes with it: {services:?}");
        assert!(s.chain(4242).is_none() && own(&s).and_then(|v| v.member("4242")).is_none(), "the record and its cells both gone");
        assert!(s.chain(1).is_some(), "the other chain stays");
    }

    #[test]
    fn a_link_opens_on_its_own_chain_only_when_the_home_added_it() {
        let mut s = Settings::default();
        only(&mut s, factory(&k7::NETWORK_MAINNET));
        put(&mut s, factory(&k7::NETWORK_OP), Measured::default());
        assert_eq!((open_on(&s, 1), open_on(&s, 10)), (Ok(()), Ok(())), "a link on any chain of the set opens on that chain");
        assert_eq!(open_on(&s, 11_155_111), Err(Closed::NotAdded(11_155_111)), "victim: a buyer whose link names a chain this home never added");
        let mut t = Settings::default();
        only(&mut t, factory(&k7::NETWORK_SEPOLIA));
        t.testing = true;
        assert_eq!(open_on(&t, 11_155_111), Ok(()));
        assert_eq!(open_on(&t, 1), Err(Closed::TestMode(1)), "a test home stays on its one chain");
    }
}
