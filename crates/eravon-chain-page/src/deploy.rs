use eravon_literals::constants as k7;

pub const BOOK_FROM: [(u64, u64); 7] = [
    (11_155_111, 11_998_635),
    (1, 26_387_027),
    (42_161, 523_089_291),
    (10, 159_372_716),
    (11_155_420, 52_436_766),
    (8_453, 70_877_371),
    (84_532, 74_004_544),
];

fn at(hex: &str) -> Option<[u8; 20]> {
    eravon::hexfmt::decode(hex)?.try_into().ok()
}

pub fn deployed(chain: u64) -> Vec<([u8; 20], u64)> {
    let registries = k7::network_of(chain).and_then(|n| n.registries.get().copied()).and_then(<[_]>::first).map(|r| (r.address, r.from_block));
    let book = BOOK_FROM.iter().find(|(c, _)| *c == chain).map(|(_, b)| (k7::SUCCESSION_BOOK, *b));
    registries.into_iter().chain(book).filter_map(|(a, b)| Some((at(a)?, b))).collect()
}

pub(crate) fn log_indexes_of(_chain: u64) -> &'static [&'static str] {
    &[]
}

pub fn only_nearby(host: &str) -> bool {
    let h = host.trim().trim_end_matches('.').to_ascii_lowercase();
    let h = h.strip_prefix('[').and_then(|x| x.strip_suffix(']')).unwrap_or(&h);
    let h = h.split('%').next().unwrap_or(h);
    match h.parse::<std::net::IpAddr>().map(|a| a.to_canonical()) {
        Ok(std::net::IpAddr::V4(a)) => a.is_loopback() || a.is_unspecified() || a.is_private() || a.is_link_local() || (a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64),
        Ok(std::net::IpAddr::V6(a)) => a.is_loopback() || a.is_unspecified() || a.segments()[0] & 0xffc0 == 0xfe80 || a.segments()[0] & 0xfe00 == 0xfc00,
        Err(_) => !h.contains('.') || [".localhost", ".local", ".internal", ".lan", ".home.arpa"].iter().any(|end| h.ends_with(end)),
    }
}

pub fn public_node(url: &str) -> bool {
    crate::read_address(url).is_ok_and(|t| !only_nearby(&t.host))
}

pub fn asks_an_index(chain: u64, nodes: &[String]) -> bool {
    k7::network_of(chain).is_some() && nodes.iter().any(|n| public_node(n))
}
