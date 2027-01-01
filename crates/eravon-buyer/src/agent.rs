use eravon_casepost::{event, nip44};
use eravon_literals::json::{read_raw, write, Out, Raw};
use eravon_literals::literals as lit;
use eravon_order_form::derive;
use eravon_store::vault::Seat;
use eravon_terms::form::{b64url_decode, b64url_encode};
use eravon_terms::u256::U256;

pub const E_KEY_LINE: &str = "E_KEY_LINE";
pub const E_KEY_PAIRING: &str = "E_KEY_PAIRING";
pub const E_KEY_OTHER: &str = "E_KEY_OTHER";
pub const E_KEY_OLDER: &str = "E_KEY_OLDER";
pub const E_KEY_OWNER: &str = "E_KEY_OWNER";
pub const E_KEY_CHAINS: &str = "E_KEY_CHAINS";
pub const E_KEY_HAVE: &str = "E_KEY_HAVE";
pub const E_KEY_HOME: &str = "E_KEY_HOME";
pub const E_KEY_WALLET: &str = "E_KEY_WALLET";

pub const PAIR_SECS: u64 = 3_600;
pub const QUIET_KEYS: u32 = 3;
const ID_LEN: usize = 16;
const SUM_LEN: usize = 4;
const LINE_MOST: usize = 4_096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct No {
    pub name: &'static str,
    pub why: String,
}

fn no(name: &'static str, why: impl Into<String>) -> No {
    No { name, why: why.into() }
}

pub fn seat_of(word: &str) -> Option<Seat> {
    [Seat::Buyer, Seat::Seller].into_iter().find(|s| s.word() == word)
}

pub fn role_of(seat: Seat) -> &'static str {
    match seat {
        Seat::Buyer => derive::ROLE_AGENT_BUYER,
        Seat::Seller => derive::ROLE_AGENT_SELLER,
    }
}

pub fn is_address(a: &str) -> bool {
    a.len() == 42 && a.starts_with("0x") && a[2..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) && a[2..].bytes().any(|b| b != b'0')
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terms {
    pub address: String,
    pub seat: Seat,
    pub payout: String,
    pub fund: Option<String>,
    pub chains: Vec<u64>,
    pub at: u64,
}

impl Terms {
    pub fn misfit(&self) -> Option<&'static str> {
        let mine = |a: &str| a == self.address;
        let rises = self.chains.windows(2).all(|w| w[0] < w[1]);
        match () {
            _ if !is_address(&self.address) => Some("address"),
            _ if !is_address(&self.payout) || mine(&self.payout) => Some("payout"),
            _ if self.fund.as_ref().is_some_and(|f| !is_address(f) || mine(f)) || self.fund.is_some() != (self.seat == Seat::Seller) => Some("fund"),
            _ if self.chains.is_empty() || !rises || self.chains.contains(&0) => Some("chains"),
            _ if self.at == 0 => Some("at"),
            _ => None,
        }
    }

    fn chains_text(&self) -> String {
        self.chains.iter().map(u64::to_string).collect::<Vec<_>>().join(",")
    }

    fn lines(&self) -> String {
        format!("address {}\nseat {}\npayout {}\nfund {}\nchains {}\nat {}", self.address, self.seat.word(), self.payout, self.fund.as_deref().unwrap_or("-"), self.chains_text(), self.at)
    }

    pub fn register_text(&self, site: &str, owner: &str) -> String {
        format!("{}\nsite {site}\n{}\nowner {owner}", lit::TEXT_AGENT_KEY, self.lines())
    }

    pub fn change_text(&self) -> String {
        format!("{}\n{}", lit::TEXT_KEY, self.lines())
    }

    fn members(&self) -> Vec<(&'static str, Out)> {
        let mut m = vec![("address", Out::S(self.address.clone())), ("at", Out::N(self.at)), ("chains", Out::A(self.chains.iter().map(|c| Out::N(*c)).collect()))];
        m.extend(self.fund.iter().map(|f| ("fund", Out::S(f.clone()))));
        m.extend([("payout", Out::S(self.payout.clone())), ("seat", Out::S(self.seat.word().into()))]);
        m
    }

    fn read(v: &Raw) -> Option<Terms> {
        let s = |k: &str| v.get(k).and_then(Raw::as_str).map(str::to_string);
        let chains = match v.get("chains")? {
            Raw::Arr(a) => a.iter().map(Raw::as_u64).collect::<Option<Vec<u64>>>()?,
            _ => return None,
        };
        let t = Terms { address: s("address")?, seat: seat_of(&s("seat")?)?, payout: s("payout")?, fund: s("fund"), chains, at: v.get("at")?.as_u64()? };
        t.misfit().is_none().then_some(t)
    }
}

pub fn personal(text: &str) -> [u8; 32] {
    let mut b = format!("\x19Ethereum Signed Message:\n{}", text.len()).into_bytes();
    b.extend_from_slice(text.as_bytes());
    eravon_galeed::hash::keccak256(&b)
}

pub fn signed(key: &[u8; 32], text: &str) -> Option<String> {
    eravon_order_form::order::sign(key, &personal(text)).ok()
}

pub fn signed_by(text: &str, sig: &str, who: &str) -> bool {
    eravon_terms::sig::verify_secp256k1(&personal(text), sig, who).is_ok()
}

pub fn register_body(t: &Terms, owner: &str, sig: Option<&str>, owner_sig: &str) -> Vec<u8> {
    let mut m = t.members();
    m.extend([("owner", Out::S(owner.into())), ("ownerSig", Out::S(owner_sig.into())), ("v", Out::S(lit::TEXT_AGENT_KEY.into()))]);
    m.extend(sig.map(|s| ("sig", Out::S(s.into()))));
    m.sort_by(|a, b| a.0.cmp(b.0));
    write(&Out::O(m))
}

#[derive(Clone, PartialEq, Eq)]
pub enum Handed {
    Key { terms: Terms, key: [u8; 32], id: String, owner: String, site: String },
    Change { terms: Terms, sig: String },
}

impl Drop for Handed {
    fn drop(&mut self) {
        if let Handed::Key { key, .. } = self {
            key.iter_mut().for_each(|b| *b = 0);
        }
    }
}

impl Handed {
    pub fn terms(&self) -> &Terms {
        match self {
            Handed::Key { terms, .. } | Handed::Change { terms, .. } => terms,
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let mut m = self.terms().members();
        match self {
            Handed::Key { key, id, owner, site, .. } => m.extend([("id", Out::S(id.clone())), ("key", Out::S(b64url_encode(key))), ("owner", Out::S(owner.clone())), ("site", Out::S(site.clone()))]),
            Handed::Change { sig, .. } => m.push(("sig", Out::S(sig.clone()))),
        }
        m.sort_by(|a, b| a.0.cmp(b.0));
        write(&Out::O(m))
    }

    fn read(b: &[u8]) -> Option<Handed> {
        let v = read_raw(b).ok()?;
        let s = |k: &str| v.get(k).and_then(Raw::as_str).map(str::to_string);
        let terms = Terms::read(&v)?;
        match s("key") {
            Some(k) => {
                let owner = s("owner").filter(|o| is_address(o) && *o != terms.address)?;
                let key: [u8; 32] = b64url_decode(&k)?.try_into().ok()?;
                Some(Handed::Key { key, id: s("id").filter(|i| is_id(i))?, owner, site: s("site")?, terms })
            }
            None => Some(Handed::Change { sig: s("sig")?, terms }),
        }
    }
}

pub fn is_id(i: &str) -> bool {
    i.len() == ID_LEN && i.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn sum(b: &[u8]) -> [u8; SUM_LEN] {
    let h = eravon_galeed::hash::sha256(b);
    [h[0], h[1], h[2], h[3]]
}

pub fn fresh() -> Result<[u8; 32], eravon_casepost::refuse::Refusal> {
    loop {
        let mut k = [0u8; 32];
        eravon_casepost::refuse::random(&mut k)?;
        if event::xonly(&k).is_ok() {
            return Ok(k);
        }
    }
}

pub fn half(secret: &[u8; 32]) -> Option<[u8; 32]> {
    event::xonly(secret).ok()
}

pub fn sealed(h: &Handed, to: &[u8; 32]) -> Result<String, No> {
    let bad = |r: eravon_casepost::refuse::Refusal| no(E_KEY_PAIRING, r.detail);
    let own = fresh().map_err(bad)?;
    let ck = nip44::conversation_key(&own, to).map_err(bad)?;
    let shut = nip44::encrypt(&ck, &h.bytes()).map_err(bad)?;
    let mut b = half(&own).ok_or_else(|| no(E_KEY_PAIRING, "key"))?.to_vec();
    b.extend(eravon_casepost::b64::std_decode(&shut).ok_or_else(|| no(E_KEY_PAIRING, "form"))?);
    let s = sum(&b);
    b.extend(s);
    Ok(format!("{}{}", lit::PREFIX_KEY, b64url_encode(&b)))
}

fn whole(text: &str) -> Option<Vec<u8>> {
    let b = b64url_decode(text)?;
    let (body, s) = b.split_at_checked(b.len().checked_sub(SUM_LEN)?)?;
    (body.len() > 32 && s == sum(body)).then(|| body.to_vec())
}

fn bytes_in(text: &str) -> Option<Vec<u8>> {
    let rest = text.split_once(lit::PREFIX_KEY)?.1;
    if rest.len() > LINE_MOST {
        return None;
    }
    let ours = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let run: String = rest.chars().skip_while(|c| c.is_whitespace()).take_while(|c| ours(*c)).collect();
    let broken: String = rest.chars().take_while(|c| ours(*c) || c.is_whitespace()).filter(|c| !c.is_whitespace()).collect();
    whole(&run).or_else(|| whole(&broken))
}

pub fn opened(text: &str, pairing: &[u8; 32]) -> Result<Handed, No> {
    let b = bytes_in(text).ok_or_else(|| no(E_KEY_LINE, "incomplete"))?;
    let from: [u8; 32] = b[..32].try_into().map_err(|_| no(E_KEY_LINE, "incomplete"))?;
    let wrong = || no(E_KEY_PAIRING, "another pairing");
    let ck = nip44::conversation_key(pairing, &from).map_err(|_| wrong())?;
    let mut plain = nip44::decrypt(&ck, &eravon_casepost::b64::std_encode(&b[32..])).ok_or_else(wrong)?;
    let h = Handed::read(&plain);
    plain.iter_mut().for_each(|x| *x = 0);
    let h = h.ok_or_else(|| no(E_KEY_LINE, "form"))?;
    if let Handed::Key { key, terms, .. } = &h
        && derive::address(key).ok().as_deref() != Some(terms.address.as_str())
    {
        return Err(no(E_KEY_LINE, "address"));
    }
    Ok(h)
}

pub fn fits_after(new: &Terms, sig: &str, owner: &str, had: &Terms) -> Result<bool, No> {
    if new.address != had.address || new.seat != had.seat {
        return Err(no(E_KEY_OTHER, new.address.clone()));
    }
    if !signed_by(&new.change_text(), sig, owner) {
        return Err(no(E_KEY_OWNER, new.address.clone()));
    }
    if new == had {
        return Ok(false);
    }
    if new.at <= had.at {
        return Err(no(E_KEY_OLDER, new.at.to_string()));
    }
    if let Some(c) = had.chains.iter().find(|c| !new.chains.contains(c)) {
        return Err(no(E_KEY_CHAINS, c.to_string()));
    }
    Ok(true)
}

pub fn wallet_origin(text: &str) -> Result<String, No> {
    let t = text.trim();
    let host = crate::deskops::ask::site_of(t).map_err(|why| no(E_KEY_WALLET, why))?;
    let origin = format!("https://{host}");
    let rest = t.get(origin.len()..).unwrap_or("x");
    if rest.is_empty() || rest == "/" { Ok(origin) } else { Err(no(E_KEY_WALLET, "path")) }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    pub half: [u8; 32],
    pub id: String,
    pub seat: Seat,
    pub until: u64,
}

fn parts(text: &str) -> Option<Vec<(&str, &str)>> {
    (text.is_ascii() && text.len() <= LINE_MOST).then(|| text.trim_start_matches('#').split('&').map(|p| p.split_once('=').unwrap_or((p, ""))).collect())
}

fn one<'a>(all: &[(&'a str, &'a str)], k: &str) -> Option<&'a str> {
    let mut f = all.iter().filter(|(n, _)| *n == k).map(|(_, v)| *v);
    f.next().filter(|_| f.next().is_none())
}

fn count(v: &str) -> Option<u64> {
    (!v.is_empty() && v.len() <= 15 && !v.starts_with('0') && v.bytes().all(|b| b.is_ascii_digit())).then(|| v.parse().ok()).flatten()
}

impl Pair {
    pub fn link(&self, wallet: &str) -> String {
        format!("{wallet}/{}{}&id={}&seat={}&x={}", lit::FRAGMENT_PAIR, b64url_encode(&self.half), self.id, self.seat.word(), self.until)
    }

    pub fn read(text: &str) -> Option<Pair> {
        let all = parts(text)?;
        let half: [u8; 32] = b64url_decode(one(&all, "pair")?)?.try_into().ok()?;
        nip44::conversation_key(&[1; 32], &half).ok()?;
        Some(Pair { half, id: one(&all, "id").filter(|i| is_id(i))?.to_string(), seat: seat_of(one(&all, "seat")?)?, until: count(one(&all, "x")?)? })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Top {
    Fee,
    Lf,
    Limit,
}

impl Top {
    pub fn word(self) -> &'static str {
        match self {
            Top::Fee => "fee",
            Top::Lf => "lf",
            Top::Limit => "limit",
        }
    }

    pub fn of(w: &str) -> Option<Top> {
        [Top::Fee, Top::Lf, Top::Limit].into_iter().find(|t| t.word() == w)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topup {
    pub what: Top,
    pub chain: u64,
    pub key: String,
    pub order: Option<String>,
}

impl Topup {
    pub fn link(&self, wallet: &str) -> String {
        let order = self.order.as_ref().map(|o| format!("&order={o}")).unwrap_or_default();
        format!("{wallet}/{}{}&chain={}&key={}{order}", lit::FRAGMENT_TOPUP, self.what.word(), self.chain, self.key)
    }

    pub fn read(text: &str) -> Option<Topup> {
        let all = parts(text)?;
        let address = |v: &str| Some(v.to_ascii_lowercase()).filter(|a| is_address(a));
        let order = match one(&all, "order") {
            Some(o) => Some(address(o)?),
            None if all.iter().any(|(k, _)| *k == "order") => return None,
            None => None,
        };
        let what = Top::of(one(&all, "topup")?)?;
        if what == Top::Lf && order.is_none() {
            return None;
        }
        Some(Topup { what, chain: count(one(&all, "chain")?)?, key: address(one(&all, "key")?)?, order })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    Register,
    Fee(U256),
    Eth(U256),
    Zero,
    Limit(U256),
    Lf { order: String, amount: U256 },
}

impl Do {
    fn out(&self) -> Out {
        let amount = |k: &str, a: &U256| vec![("amt", Out::S(a.to_dec())), ("do", Out::S(k.into()))];
        Out::O(match self {
            Do::Register => vec![("do", Out::S("reg".into()))],
            Do::Zero => vec![("do", Out::S("zero".into()))],
            Do::Fee(a) => amount("fee", a),
            Do::Eth(a) => amount("eth", a),
            Do::Limit(a) => amount("limit", a),
            Do::Lf { order, amount: a } => [amount("lf", a), vec![("order", Out::S(order.clone()))]].concat(),
        })
    }

    fn read(v: &Raw) -> Option<Do> {
        let amount = || v.get("amt").and_then(Raw::as_str).and_then(U256::from_dec).filter(|a| !a.is_zero());
        Some(match v.get("do")?.as_str()? {
            "reg" => Do::Register,
            "zero" => Do::Zero,
            "fee" => Do::Fee(amount()?),
            "eth" => Do::Eth(amount()?),
            "limit" => Do::Limit(amount()?),
            "lf" => Do::Lf { order: v.get("order")?.as_str().filter(|a| is_address(a))?.to_string(), amount: amount()? },
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Errand {
    pub key: String,
    pub seat: Seat,
    pub made: bool,
    pub on: Vec<(u64, Vec<Do>)>,
}

impl Errand {
    pub fn text(&self) -> String {
        let on = self.on.iter().map(|(c, all)| Out::O(vec![("chain", Out::N(*c)), ("do", Out::A(all.iter().map(Do::out).collect()))])).collect();
        b64url_encode(&write(&Out::O(vec![("key", Out::S(self.key.clone())), ("made", Out::B(self.made)), ("on", Out::A(on)), ("seat", Out::S(self.seat.word().into()))])))
    }

    pub fn link(&self, wallet: &str) -> String {
        format!("{wallet}/{}{}", lit::FRAGMENT_WALLET, self.text())
    }

    pub fn read(text: &str) -> Option<Errand> {
        let t = text.trim_start_matches('#');
        let t = t.strip_prefix("wallet=").unwrap_or(t);
        if t.len() > LINE_MOST {
            return None;
        }
        let v = read_raw(&b64url_decode(t)?).ok()?;
        let arr = |x: &Raw, k: &str| match x.get(k) {
            Some(Raw::Arr(a)) if !a.is_empty() && a.len() <= 8 => Some(a.clone()),
            _ => None,
        };
        let on = arr(&v, "on")?.iter().map(|x| Some((x.get("chain")?.as_u64()?, arr(x, "do")?.iter().map(Do::read).collect::<Option<Vec<_>>>()?))).collect::<Option<Vec<_>>>()?;
        Some(Errand { key: v.get("key")?.as_str().filter(|a| is_address(a))?.to_string(), seat: seat_of(v.get("seat")?.as_str()?)?, made: matches!(v.get("made"), Some(Raw::Bool(true))), on })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trace {
    pub handed_to: Option<String>,
    pub cases: bool,
    pub sent: u64,
    pub held: bool,
}

impl Trace {
    pub fn blank(&self) -> bool {
        self.handed_to.is_none() && !self.cases && self.sent == 0 && !self.held
    }
}

pub fn trace(w: &crate::shared::Wire, seat: Seat, address: &str) -> crate::fault::R<Trace> {
    use eravon_scan::scan::{self, Side};
    let now = eravon_standard::chain::current(&w.t, &w.table, address)?.value;
    let side = if seat == Seat::Buyer { Side::Buyer } else { Side::Seller };
    let floor = eravon_scan::terms::floor(w.chain_id);
    let seen = scan::by_keys(&w.t, &w.table, &w.logic, side, &[address.to_string()], floor, eravon_chain::seam::Upto::Latest, &[])?;
    let sent = eravon_chain::sending::next_nonce(&w.t, &w.table, address, &[])?;
    let mut t = Trace { handed_to: (!now.eq_ignore_ascii_case(address)).then_some(now), cases: !seen.cases.is_empty(), sent, held: false };
    if t.blank() {
        let native = eravon_chain::read::balance(&w.t, &w.table, address, eravon_chain::seam::TAG_LATEST)?.0;
        t.held = !native.trim_start_matches('0').is_empty();
    }
    if let (true, Some(usdc)) = (t.blank(), eravon_literals::constants::network_of(w.chain_id).and_then(|n| n.tokens.iter().find(|x| x.symbol == "USDC"))) {
        t.held = match eravon_standard::chain::erc20_balance(&w.t, &w.table, usdc.address, address) {
            Err(eravon_standard::fault::Fault::Abi(_)) => false,
            got => got?.value != [0; 32],
        };
    }
    Ok(t)
}

pub struct Posted {
    pub tx: String,
    pub document: Vec<u8>,
    pub receipt: Vec<u8>,
}

pub fn posted(w: &crate::shared::Wire, receipt: &[u8]) -> Result<Option<Posted>, crate::deskops::said::Said> {
    use crate::deskops::said::Said;
    use eravon_scan::{board, terms};
    use eravon_standard as a1;
    let (bytes, r) = eravon_link::transport::decode_receipt(receipt).map_err(|f| Said::bad(f.token.name(), ""))?;
    let th = a1::order::b32_of("termsHash", &r.terms_hash).map_err(|f| Said::bad(&f.name(), f.detail()))?;
    let posts = board::by_key(&w.t, &w.table, &th, terms::floor(w.chain_id), eravon_chain::seam::Upto::Latest).map_err(|f| Said::bad(&f.name(), f.detail()))?;
    let sellers = posts.iter().rev().filter_map(|p| eravon_link::listing::listing(&p.document).ok()).map(|s| s.order.seller_key);
    let found = sellers.into_iter().find_map(|s| {
        let own: Vec<board::Post> = posts.iter().filter(|p| p.poster.eq_ignore_ascii_case(&s)).cloned().collect();
        match terms::chosen(if own.is_empty() { &posts } else { &own }, &th, &s) {
            terms::Found::Document(d) => Some(d),
            _ => None,
        }
    });
    Ok(found.map(|d| Posted { tx: d.post.tx, document: d.post.document, receipt: bytes }))
}

pub fn rebuilt(w: &crate::shared::Wire, receipt: &[u8]) -> Result<Option<Vec<u8>>, crate::deskops::said::Said> {
    use crate::deskops::said::Said;
    use eravon_standard as a1;
    let bad = |f: eravon_link::token::Fault| Said::bad(f.token.name(), "");
    let Some(Posted { tx, document, receipt: bytes }) = posted(w, receipt)? else { return Ok(None) };
    let (p, r, _) = eravon_link::receipt::bind_receipt_bytes(&document, &bytes).map_err(|v| Said::bad(eravon_link::token::Token::Receipt.name(), format!("{v:?}")))?;
    let o = crate::shared::order_of(p.terms_text.as_bytes(), r.candidate, &r.buyer_key, &r.buyer_payout, r.open_by, &r.prev).and_then(|o| Ok(o.derive(p.chain_id, &p.logic)?)).map_err(|f| Said::bad(f.name(), f.detail()))?;
    let link = eravon_goods::link::link_of(p.chain_id, &tx, &document).map_err(|(n, d)| Said::bad(&n, d))?;
    let (link, _) = eravon_link::transport::decode_link(link.as_bytes()).map_err(bad)?;
    eravon_order_form::papers::pack(p.chain_id, &o.instance, &a1::order::hex_of(&o.salt), &link, &document, &bytes, &[]).map(Some).map_err(bad)
}

pub fn receipts_text(site: &str, address: &str, nonce: &str, expires: u64) -> String {
    format!("{}\nsite:{site}\naddress:{}\nnonce:{nonce}\nexpires:{expires}", lit::TEXT_RECEIPTS, address.to_ascii_lowercase())
}

pub fn walked<E>(mut blank: impl FnMut(u32) -> Result<bool, E>) -> Result<Vec<u32>, E> {
    let (mut found, mut quiet, mut i) = (Vec::new(), 0, 0);
    while quiet < QUIET_KEYS {
        if blank(i)? {
            quiet += 1;
        } else {
            quiet = 0;
            found.push(i);
        }
        i += 1;
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAIR: [u8; 32] = [7; 32];
    const KEY: [u8; 32] = [0x11; 32];
    const OWNER: [u8; 32] = [0x22; 32];

    fn at(k: &[u8; 32]) -> String {
        derive::address(k).expect("an address")
    }

    fn terms(seat: Seat) -> Terms {
        Terms { address: at(&KEY), seat, payout: format!("0x{}", "a5".repeat(20)), fund: (seat == Seat::Seller).then(|| format!("0x{}", "b6".repeat(20))), chains: vec![8453], at: 1_767_200_000 }
    }

    fn first(seat: Seat) -> Handed {
        Handed::Key { terms: terms(seat), key: KEY, id: "0123456789abcdef".into(), owner: at(&OWNER), site: "eravon.shop.example".into() }
    }

    fn change(t: &Terms, by: &[u8; 32]) -> Handed {
        Handed::Change { terms: t.clone(), sig: signed(by, &t.change_text()).expect("signed") }
    }

    fn name<T>(r: Result<T, No>) -> &'static str {
        r.err().map_or("", |n| n.name)
    }

    #[test]
    fn a_line_opens_with_its_own_pairing_alone_and_says_when_it_is_not_whole() {
        let to = half(&PAIR).expect("half");
        for seat in [Seat::Buyer, Seat::Seller] {
            let line = sealed(&first(seat), &to).expect("sealed");
            assert!(line.len() < 1_000, "{} characters", line.len());
            println!("{} first {}", seat.word(), line.len());
            assert!(opened(&line, &PAIR).is_ok_and(|h| h == first(seat)));
            assert!(opened(&format!("好的,请导入:\n{line}\n谢谢"), &PAIR).is_ok(), "words around it");
            assert!(opened(&format!("{}\n{}", &line[..300], &line[300..]), &PAIR).is_ok(), "a line broken by the chat");
            assert_eq!(name(opened(&line, &[8; 32])), E_KEY_PAIRING, "victim: one whose computer was made anew and who sends the line sealed for the old one");
            for cut in [line.len() - 1, line.len() - 40, 60, 14] {
                assert_eq!(name(opened(&line[..cut], &PAIR)), E_KEY_LINE, "victim: one who copied part of it and is told the pairing is wrong");
            }
            let mut b = line.clone().into_bytes();
            b[200] = if b[200] == b'A' { b'B' } else { b'A' };
            assert_eq!(name(opened(&String::from_utf8(b).expect("ascii"), &PAIR)), E_KEY_LINE, "one character changed");
        }
        assert_eq!(name(opened("eravon.key/1", &PAIR)), E_KEY_LINE);
        assert_eq!(name(opened("", &PAIR)), E_KEY_LINE);
    }

    #[test]
    fn a_change_is_taken_from_the_owner_alone_newer_and_with_no_network_fewer() {
        let had = terms(Seat::Seller);
        let owner = at(&OWNER);
        let take = |t: &Terms, by: &[u8; 32]| match &change(t, by) {
            Handed::Change { terms, sig } => fits_after(terms, sig, &owner, &had),
            _ => unreachable!(),
        };
        let to = Terms { payout: format!("0x{}", "c7".repeat(20)), at: had.at + 1, ..had.clone() };
        assert_eq!(take(&to, &OWNER), Ok(true));
        assert_eq!(name(take(&to, &KEY)), E_KEY_OWNER, "victim: one whose agent, holding the key itself, makes up another payout");
        assert_eq!(name(take(&Terms { at: had.at, ..to.clone() }, &OWNER)), E_KEY_OLDER, "victim: one whose earlier address comes back by an old line");
        assert_eq!(name(take(&Terms { at: had.at - 5, ..to.clone() }, &OWNER)), E_KEY_OLDER);
        assert_eq!(take(&had, &OWNER), Ok(false), "the same one again is already so");
        assert_eq!(name(take(&Terms { chains: vec![10], ..to.clone() }, &OWNER)), E_KEY_CHAINS, "victim: one whose order on a dropped network can no longer be acted on");
        assert_eq!(take(&Terms { chains: vec![10, 8453], ..to.clone() }, &OWNER), Ok(true));
        assert_eq!(name(take(&Terms { address: at(&[0x33; 32]), ..to }, &OWNER)), E_KEY_OTHER);
        let line = sealed(&change(&had, &OWNER), &half(&PAIR).expect("half")).expect("sealed");
        println!("seller change {}", line.len());
        assert!(!format!("{}", String::from_utf8_lossy(&change(&had, &OWNER).bytes())).contains("key"), "a change carries no key");
    }

    #[test]
    fn terms_that_send_money_to_the_key_itself_or_name_no_network_are_not_read() {
        let t = terms(Seat::Seller);
        for bad in [
            Terms { payout: t.address.clone(), ..t.clone() },
            Terms { fund: Some(t.address.clone()), ..t.clone() },
            Terms { fund: None, ..t.clone() },
            Terms { chains: vec![], ..t.clone() },
            Terms { chains: vec![8453, 10], ..t.clone() },
            Terms { chains: vec![10, 10], ..t.clone() },
            Terms { payout: "0x00".into(), ..t.clone() },
            Terms { payout: format!("0x{}", "0".repeat(40)), ..t.clone() },
            Terms { payout: t.payout.to_uppercase().replace("0X", "0x"), ..t.clone() },
            Terms { at: 0, ..t.clone() },
        ] {
            assert!(bad.misfit().is_some(), "{bad:?}");
            let h = Handed::Key { terms: bad, key: KEY, id: "0123456789abcdef".into(), owner: at(&OWNER), site: String::new() };
            assert_eq!(name(opened(&sealed(&h, &half(&PAIR).expect("half")).expect("sealed"), &PAIR)), E_KEY_LINE);
        }
        assert!(Terms { fund: Some(t.payout.clone()), ..terms(Seat::Buyer) }.misfit().is_some(), "a buyer has no deposit wallet");
    }

    #[test]
    fn the_words_registered_with_a_marketplace_are_the_agreed_bytes() {
        let t = Terms { address: format!("0x{}", "12".repeat(20)), payout: format!("0x{}", "34".repeat(20)), chains: vec![1, 8453], ..terms(Seat::Buyer) };
        let owner = format!("0x{}", "56".repeat(20));
        assert_eq!(
            t.register_text("akhuzanmarket.xyz", &owner),
            format!("eravon.agent-key/1\nsite akhuzanmarket.xyz\naddress {}\nseat buyer\npayout {}\nfund -\nchains 1,8453\nat 1767200000\nowner {owner}", t.address, t.payout)
        );
        let b = String::from_utf8(register_body(&t, &owner, Some("0xaa"), "0xbb")).expect("text");
        assert_eq!(b, format!(r#"{{"address":"{}","at":1767200000,"chains":[1,8453],"owner":"{owner}","ownerSig":"0xbb","payout":"{}","seat":"buyer","sig":"0xaa","v":"eravon.agent-key/1"}}"#, t.address, t.payout));
        assert!(!signed_by(&t.change_text(), &signed(&OWNER, &t.register_text("x.example", &owner)).expect("signed"), &at(&OWNER)), "one signature never stands for the other");
    }

    #[test]
    fn a_pairing_link_reads_back_and_none_of_its_parts_may_be_missing_or_given_twice() {
        let p = Pair { half: half(&PAIR).expect("half"), id: "0123456789abcdef".into(), seat: Seat::Seller, until: 1_767_203_600 };
        let link = p.link("https://eravon.shop.example");
        let (site, rest) = link.split_once('#').expect("nothing goes to the server");
        assert_eq!(site, "https://eravon.shop.example/");
        assert_eq!(Pair::read(&format!("#{rest}")), Some(p.clone()));
        assert_eq!(Pair::read(rest), Some(p));
        for bad in [rest.replace("&seat=seller", ""), format!("{rest}&seat=buyer"), rest.replace("seller", "judge"), rest.replace("0123456789abcdef", "0123"), rest.replace("&x=", "&y="), rest.replace("pair=", "pair=AA")] {
            assert_eq!(Pair::read(&bad), None, "{bad}");
        }
    }

    #[test]
    fn the_wallets_site_is_an_https_origin_and_nothing_more() {
        assert_eq!(wallet_origin(" https://eravon.Shop.example/ "), Ok("https://eravon.shop.example".into()));
        for bad in ["http://eravon.shop.example", "https://eravon.shop.example/wallet", "https://eravon.shop.example/?a=1", "https://eravon.shop.example:8443", "https://me@eravon.shop.example", "eravon.shop.example", "https://eravon.shop.example#x", ""] {
            assert_eq!(name(wallet_origin(bad)), E_KEY_WALLET, "{bad}");
        }
    }

    #[test]
    fn a_top_up_link_names_what_and_which_and_never_how_much() {
        let (key, order) = (format!("0x{}", "12".repeat(20)), format!("0x{}", "34".repeat(20)));
        let t = Topup { what: Top::Lf, chain: 8453, key: key.clone(), order: Some(order.clone()) };
        let link = t.link("https://eravon.shop.example");
        assert_eq!(link, format!("https://eravon.shop.example/#topup=lf&chain=8453&key={key}&order={order}"));
        assert_eq!(Topup::read(link.split_once('/').map(|x| x.1.split_once('#').expect("a fragment").1).expect("a fragment")), Some(t));
        assert_eq!(Topup::read(&format!("topup=fee&chain=8453&key={key}")), Some(Topup { what: Top::Fee, chain: 8453, key: key.clone(), order: None }));
        for bad in [format!("topup=lf&chain=8453&key={key}"), format!("topup=all&chain=8453&key={key}"), format!("topup=fee&chain=0&key={key}"), "topup=fee&chain=8453&key=0x12".into(), format!("topup=fee&chain=8453&key={key}&order=x")] {
            assert_eq!(Topup::read(&bad), None, "{bad}");
        }
    }

    #[test]
    fn what_a_wallets_page_is_asked_reads_back_and_carries_no_secret() {
        let e = Errand { key: at(&KEY), seat: Seat::Seller, made: true, on: vec![(8453, vec![Do::Register, Do::Fee(U256::from_u64(5_000_000)), Do::Zero, Do::Limit(U256::from_u64(200_000_000))]), (10, vec![Do::Lf { order: at(&OWNER), amount: U256::from_u64(2) }, Do::Eth(U256::from_u64(9))])] };
        assert_eq!(Errand::read(&e.text()), Some(e.clone()));
        assert_eq!(Errand::read(e.link("https://w.example").split_once('#').expect("a fragment").1), Some(e));
        assert_eq!(Errand::read("AAAA"), None);
    }

    #[test]
    fn keys_are_looked_for_until_three_in_a_row_are_blank() {
        let used = [0u32, 2, 5];
        assert_eq!(walked(|i| Ok::<bool, ()>(!used.contains(&i))), Ok(vec![0, 2, 5]), "victim: one who changed keys twice and whose last key is not found from the words");
        assert_eq!(walked(|_| Ok::<bool, ()>(true)), Ok(vec![]));
        assert_eq!(walked(|i| if i == 1 { Err("down") } else { Ok(false) }), Err("down"), "a node that does not answer is not a blank key");
    }
}
