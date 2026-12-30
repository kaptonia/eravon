use eravon_dispute::view::CaseView;
use eravon_standard as a1;

use eravon_literals::json::Out;
use eravon_orders::table::Row;
use eravon_store::record::Kind;
use eravon_store::seam::Box_;

use super::said::Said;
use crate::shared::Wire;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Key,
    ByCall,
    Company,
}

impl Access {
    pub fn of(s: &str) -> Access {
        match s {
            "byCall" => Access::ByCall,
            _ => Access::Key,
        }
    }

    pub const fn note(self) -> &'static str {
        match self {
            Access::Key => "",
            Access::ByCall => "此订单以调用同意",
            Access::Company => "公司订单:操作将导出提案",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Case {
    pub instance: String,
    pub case_id: String,
    pub buyer_key: String,
    pub token: String,
    pub seller: String,
    pub access: Access,
    pub pack: Option<Vec<u8>>,
    pub chain: Option<CaseView>,
    pub handed: bool,
}

impl Case {
    pub fn past(&self) -> bool {
        self.chain.as_ref().is_some_and(|v| v.past) || self.listed().is_some_and(|g| g.is_past())
    }

    fn listed(&self) -> Option<eravon_literals::constants::Generation> {
        let p = self.pack.as_ref().and_then(|b| eravon_orders::table::pack_of(b))?;
        eravon_literals::constants::generation_of_logic(p.chain_id, &p.listing.logic)
    }

    pub fn logic(&self) -> String {
        match (&self.chain, self.listed()) {
            (Some(v), _) if !v.logic.is_empty() => v.logic.clone(),
            (_, Some(g)) => g.row().logic.to_string(),
            _ => String::new(),
        }
    }
}

pub const PAST_LACKS_ACTS: &[&str] = &["openCase"];

pub fn unopened(c: &Case) -> Option<a1::order::Order> {
    if c.chain.as_ref().is_some_and(|v| v.phase != 0) {
        return None;
    }
    let pk = c.pack.as_ref().and_then(|b| eravon_orders::table::pack_of(b))?;
    crate::shared::order_of(pk.listing.terms_text.as_bytes(), pk.receipt.candidate, &pk.receipt.buyer_key, &pk.receipt.buyer_payout, pk.receipt.open_by, &pk.receipt.prev).ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Take {
    No,
    Lapsed,
    Revoked,
    Stage(u16),
}

pub fn closed(w: &Wire, c: &Case, now: u64) -> Result<Option<Take>, eravon_standard::fault::Fault> {
    let Some(o) = unopened(c) else { return Ok(None) };
    if taken_as(&o, now) == Take::Lapsed {
        return Ok(Some(Take::Lapsed));
    }
    let logic = c.pack.as_ref().and_then(|b| eravon_orders::table::pack_of(b)).map_or_else(|| w.logic.clone(), |p| p.listing.logic.clone());
    if a1::chain::revoked(&w.t, &w.table, &logic, &o.offer.seller_key, &o.offer.terms_hash)?.value {
        return Ok(Some(Take::Revoked));
    }
    if o.prev.eq_ignore_ascii_case(a1::order::NO_PREV) {
        return Ok(None);
    }
    Ok(a1::chain::stage(&w.t, &w.table, &o.prev).ok().map(|r| r.value).filter(a1::chain::Stage::later_cancellable).map(|v| Take::Stage(v.buyer_bps)))
}

pub fn taken_as(o: &a1::order::Order, now: u64) -> Take {
    if a1::precheck::in_window(o.offer.expiry.min(o.open_by), now).is_err() { Take::Lapsed } else { Take::Revoked }
}

impl Take {
    pub fn end(self) -> eravon_watch::order::State {
        if self == Take::Revoked { eravon_watch::order::State::Revoked } else { eravon_watch::order::State::Expired }
    }
}

pub fn take_from(how: Option<Take>, funded: bool) -> Take {
    match how {
        Some(t) if funded => t,
        _ => Take::No,
    }
}

pub fn wallet_uri(chain_id: u64, to: &str, data: &[u8], value_wei: &str) -> String {
    let word = |b: &[u8]| -> String { b.iter().map(|x| format!("{x:02x}")).collect() };
    let addr = |w: &[u8]| format!("0x{}", word(&w[12..32]));
    let uint = |w: &[u8]| eravon_terms::u256::U256::from_be(w.try_into().unwrap_or(&[0u8; 32])).to_dec();
    let to = to.to_ascii_lowercase();
    if data.len() == 4 + 64 {
        let (sel, a, b) = (&data[..4], &data[4..36], &data[36..68]);
        let name = match sel {
            [0xa9, 0x05, 0x9c, 0xbb] => Some("transfer"),
            [0x09, 0x5e, 0xa7, 0xb3] => Some("approve"),
            _ => None,
        };
        if let Some(n) = name {
            return format!("ethereum:{to}@{chain_id}/{n}?address={}&uint256={}", addr(a), uint(b));
        }
    }
    if data.is_empty() {
        return format!("ethereum:{to}@{chain_id}?value={value_wei}");
    }
    format!("ethereum:{to}@{chain_id}?value={value_wei}&data=0x{}", word(data))
}

pub fn company_mode(data: &str, addr: &str) -> Option<(String, bool)> {
    let ident = eravon_vault::store::read_identity(data, addr).ok()?;
    (ident.company_on() && !ident.company.is_empty()).then(|| (ident.company.to_ascii_lowercase(), ident.time_check_on()))
}

pub fn acts_for(company: &str, recorded: &str, acting: Option<String>) -> bool {
    acting.as_deref().unwrap_or(recorded).eq_ignore_ascii_case(company)
}

pub fn acting_on(w: &Wire, instance: &str, case_id: &str, key: &str) -> Option<String> {
    let g = eravon_standard::chain::case_generation(&w.t, &w.table, instance, &w.logic, eravon_standard::chain::CaseOf::Text(case_id), None).ok()?;
    eravon_standard::chain::acting_key(&w.t, &w.table, key, g.trial()).ok()
}

pub const E_READONLY: &str = "E_P6_READONLY";

pub fn key_party(r: &BRow) -> Result<(), &'static str> {
    if r.access == Access::Key { Ok(()) } else { Err(r.access.note()) }
}

#[derive(Clone, Debug)]
pub struct BRow {
    pub row: Row,
    pub owner: String,
    pub record: String,
    pub access: Access,
    pub pack: Option<Vec<u8>>,
    pub seller: String,
    pub product: String,
    pub lf_gap: Option<Result<String, Said>>,
    pub budget: Option<Result<Budget, Said>>,
    pub receipt: Option<String>,
    pub offers: Offers,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offers {
    pub posted: Vec<(String, u64)>,
    pub until: Option<u64>,
    pub unread: Option<Said>,
}

impl Offers {
    pub fn read(posted: Vec<(String, u64)>, now: u64) -> Offers {
        let until = posted.iter().map(|(_, e)| *e).filter(|e| *e > now).max();
        Offers { posted, until, unread: None }
    }
}

pub const BACK_PAGE_PART: &str = "back-page.txt";
pub const SHIP_PART: &str = "ship.txt";
pub const SHIP_AUTO_PART: &str = "ship-auto.txt";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ship {
    pub wanted: bool,
    pub auto: bool,
}

impl Ship {
    pub fn at_payment(data: &str, me: &str, wanted: bool) -> Ship {
        Ship { wanted, auto: wanted && eravon_orders::shipto::auto_on(data, me).unwrap_or(false) }
    }

    fn word(self) -> &'static str {
        match (self.wanted, self.auto) {
            (true, true) => "ship auto",
            (true, false) => "ship",
            (false, _) => "no-ship",
        }
    }

    fn of(word: &[u8]) -> Option<Ship> {
        [Ship { wanted: true, auto: true }, Ship { wanted: true, auto: false }, Ship { wanted: false, auto: false }].into_iter().find(|s| s.word().as_bytes() == word)
    }

    pub fn part(self) -> (String, Vec<u8>) {
        (SHIP_PART.to_string(), self.word().as_bytes().to_vec())
    }
}

pub fn ship_out(data: &str, me: &str, ship: Ship) -> Out {
    let label = eravon_orders::shipto::book(data, me).ok().and_then(|b| b.default_one().map(|k| k.address.label.clone())).filter(|_| ship.auto);
    Out::O(vec![("auto", Out::B(ship.auto)), ("label", label.map_or(Out::Null, Out::S)), ("wanted", Out::B(ship.wanted))])
}

pub fn keep_ship(s: &eravon_vault::store::Store, owner: &str, id: &str, ship: Ship, now: u64) -> Result<(), eravon_store::fault::Fault> {
    let r = s.get(owner, Box_::Packs, id)?;
    s.put(owner, Kind::OrderFile, id, &r.fields, &[ship.part()], now).map(|_| ())
}

pub fn keep_auto_letter(s: &eravon_vault::store::Store, owner: &str, id: &str, letter: &str, now: u64) -> Result<(), eravon_store::fault::Fault> {
    let r = s.get(owner, Box_::Packs, id)?;
    s.put(owner, Kind::OrderFile, id, &r.fields, &[(SHIP_AUTO_PART.to_string(), letter.as_bytes().to_vec())], now).map(|_| ())
}

pub fn auto_letter(data: &str, owner: &str, record: &str) -> Option<String> {
    let st = eravon_vault::store::open_read(data).ok()?;
    String::from_utf8(st.part(owner, Box_::Packs, record, SHIP_AUTO_PART).ok()?).ok()
}

pub fn ship_of(data: &str, owner: &str, record: &str) -> Option<Ship> {
    if record.is_empty() {
        return None;
    }
    let st = eravon_vault::store::open_read(data).ok()?;
    Ship::of(&st.part(owner, Box_::Packs, record, SHIP_PART).ok()?)
}


pub fn back_page(data: &str, r: &BRow) -> Option<String> {
    if r.record.is_empty() {
        return None;
    }
    let st = eravon_vault::store::open_read(data).ok()?;
    let b = st.part(&r.owner, Box_::Packs, &r.record, BACK_PAGE_PART).ok()?;
    String::from_utf8(b).ok().filter(|s| !s.is_empty())
}

pub fn receipt_of(pack: Option<&[u8]>) -> Option<String> {
    let pk = eravon_orders::table::pack_of(pack?)?;
    Some(eravon_link::transport::encode_receipt(&pk.receipt.bytes))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Budget {
    pub have: String,
    pub need: String,
    pub owe: String,
    pub until: u64,
    pub lapsed: bool,
    pub revoked: bool,
    pub emptied: Option<Take>,
    pub stage_off: Option<u16>,
    pub buyer_may_open: bool,
    pub payout: String,
    pub receipt: String,
    pub pay_uri: String,
    pub deposit_short: bool,
    pub payable: bool,
}

impl Budget {
    pub fn paid(&self) -> bool {
        self.owe == "0"
    }
}

pub fn pre_open(r: &BRow) -> bool {
    use eravon_orders::status::Word;
    r.row.chain.as_ref().is_none_or(|v| v.phase == 0) && matches!(r.row.status.as_ref().map(|s| s.word), Ok(Word::AwaitDeploy | Word::AwaitPay | Word::Revoked))
}

pub fn budget_of(w: &Wire, data: &str, r: &BRow, now: Option<u64>) -> Option<Result<Budget, Said>> {
    use eravon_terms::u256::U256;
    if !pre_open(r) {
        return None;
    }
    let pk = r.pack.as_ref().and_then(|b| eravon_orders::table::pack_of(b))?;
    Some((|| {
        let have = U256::from_be(&eravon_standard::chain::erc20_balance(&w.t, &w.table, &r.row.token, &r.row.instance).map_err(|e| Said::bad(&e.name(), e.detail()))?.value);
        let need = pk.listing.order.amount;
        let owe = if have.cmp_u(&need) == std::cmp::Ordering::Less { need.overflowing_sub(&have).0 } else { U256::ZERO };
        let short = !owe.is_zero() && deposit_short(w, r);
        let until = eravon_orders::table::open_until(&pk);
        let how = match now {
            Some(n) => closed(w, &r.case(), n).map_err(|f| Said::bad(&f.name(), f.detail()))?,
            None => None,
        };
        let (how, stage_off) = match how {
            Some(Take::Stage(bps)) => (None, Some(bps)),
            how => (how, None),
        };
        let payable = match crate::buyer::order_payable(w, data, &r.owner, &pk.listing, &r.row.instance, &pk.receipt.prev) {
            Ok(()) => true,
            Err(crate::fault::Fault::Down { token, .. }) if token == a1::fault::PAST_LISTING => false,
            Err(f) => return Err(Said::bad(f.name(), f.detail())),
        };
        let pay_uri = if owe.is_zero() || short || stage_off.is_some() || !payable {
            String::new()
        } else {
            let call = eravon_standard::call::erc20_transfer(&r.row.token, &r.row.instance, &owe.to_be()).map_err(|e| Said::bad(&e.name(), e.detail()))?;
            wallet_uri(w.chain_id, &call.to, &call.data, "0")
        };
        let take = take_from(how, !have.is_zero());
        let unlisted = matches!(r.row.status.as_ref().map(|s| s.word), Ok(eravon_orders::status::Word::Revoked));
        let revoked = take == Take::Revoked || (now.is_none() && unlisted && !have.is_zero());
        let emptied = if have.is_zero() { how.or_else(|| unlisted.then_some(Take::Revoked)) } else { None };
        Ok(Budget {
            pay_uri,
            have: have.to_dec(),
            need: need.to_dec(),
            owe: owe.to_dec(),
            until,
            lapsed: take == Take::Lapsed || revoked,
            revoked,
            emptied,
            stage_off,
            buyer_may_open: pk.listing.order.buyer_may_open,
            payout: pk.receipt.buyer_payout.to_ascii_lowercase(),
            receipt: receipt_of(r.pack.as_deref()).unwrap_or_default(),
            deposit_short: short,
            payable,
        })
    })())
}

pub fn deposit_short(w: &Wire, r: &BRow) -> bool {
    let Some(pk) = r.pack.as_ref().and_then(|b| eravon_orders::table::pack_of(b)) else { return false };
    let Ok(o) = crate::shared::order_of(pk.listing.terms_text.as_bytes(), pk.receipt.candidate, &pk.receipt.buyer_key, &pk.receipt.buyer_payout, pk.receipt.open_by, &pk.receipt.prev) else { return false };
    let w = w.listed(&pk.listing.logic);
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    matches!(crate::buyer::act_gate(&sw, &o).0, crate::buyer::Gate::DepositShort(..))
}

impl BRow {
    pub fn case(&self) -> Case {
        Case {
            instance: self.row.instance.clone(),
            case_id: self.row.case_id.clone(),
            buyer_key: self.row.buyer.to_ascii_lowercase(),
            token: self.row.token.clone(),
            seller: self.seller.clone(),
            access: self.access,
            pack: self.pack.clone(),
            chain: self.row.chain.clone(),
            handed: self.row.handed,
        }
    }
}

pub fn key_set(s: &eravon_vault::session::Session, me: &str) -> Result<(Vec<String>, Vec<String>), Said> {
    eravon_vault::keyset::buyer(s, me).map(|b| (b.owners, b.keys)).map_err(|e| Said::bad(e.name(), e.detail()))
}

pub fn company_row(company: Option<&str>, buyer: &str, acting: impl FnOnce() -> Option<String>) -> bool {
    company.is_some_and(|c| acts_for(c, buyer, acting()))
}

pub fn column_holder(co: &crate::company::Company) -> &str {
    &co.views.wallet
}

fn lf_gap(w: &Wire, co: &crate::company::Company, row: &Row, holder: for<'c> fn(&'c crate::company::Company) -> &'c str) -> Result<String, Said> {
    use eravon_terms::u256::U256;
    let (_, _, need) = crate::after_company::refund_need(w, &row.instance, &row.case_id).map_err(|(n, d)| Said::bad(&n, d))?;
    let have = U256::from_be(&eravon_standard::chain::erc20_balance(&w.t, &w.table, &row.token, holder(co)).map_err(|e| Said::bad(&e.name(), e.detail()))?.value);
    Ok(if need.cmp_u(&have) == std::cmp::Ordering::Greater { need.overflowing_sub(&have).0.to_dec() } else { "0".to_string() })
}

pub fn company_of(w: &Wire, data: &str, me: &str, shut: &dyn Fn(String, String, String) -> String) -> Option<Result<crate::company::Company, Said>> {
    let (company, _) = company_mode(data, me)?;
    Some(match eravon_standard::company::open(&w.t, &w.table, &company) {
        Err(f) => Err(Said::bad(&f.name(), f.detail())),
        Ok(Err(sh)) => Err(Said::bad("E_P5_COMPANY_SHUT", shut(sh.at.to_string(), sh.kind.word().to_string(), sh.why.to_string()))),
        Ok(Ok((views, _))) => Ok(crate::company::Company { address: company, views }),
    })
}

type Local = (String, String, Access, Option<Vec<u8>>, String);

pub struct Files {
    st: Option<eravon_vault::store::Store>,
    by: std::collections::BTreeMap<String, (String, String, Access)>,
}

impl Files {
    pub fn of(data: &str, owners: &[String]) -> Files {
        let st = eravon_vault::store::open_read(data).ok();
        let mut by = std::collections::BTreeMap::new();
        for o in owners {
            let Some(Ok(list)) = st.as_ref().map(|st| st.list(o, Box_::Packs)) else { continue };
            for r in list.into_iter().filter(|r| r.kind == Kind::OrderFile) {
                let Some(instance) = r.field("instance").map(str::to_ascii_lowercase) else { continue };
                let access = Access::of(r.field("mode").unwrap_or("key"));
                by.entry(instance).or_insert_with(|| (o.clone(), r.id.clone(), access));
            }
        }
        Files { st, by }
    }

    fn at(&self, instance: &str) -> Option<Local> {
        let (o, id, access) = self.by.get(&instance.to_ascii_lowercase())?.clone();
        let part = |name: &str| self.st.as_ref()?.part(&o, Box_::Packs, &id, name).ok();
        let pack = part("pack.json");
        let seller = part("rebuilt.json").and_then(|b| eravon_literals::json::read(&b).ok().and_then(|v| v.get("seller").and_then(|x| x.as_str()).map(str::to_string))).unwrap_or_default();
        Some((o, id, access, pack, seller))
    }

    pub fn product_and_seller(&self, instance: &str, private: &str) -> (String, String) {
        let Some((_, _, _, pack, rebuilt_seller)) = self.at(instance) else { return Default::default() };
        let (product, pack_seller) = facts(pack.as_deref(), private);
        (product, if pack_seller.is_empty() { rebuilt_seller } else { pack_seller })
    }
}

fn fill_from_pack(row: &mut Row, pack: Option<&[u8]>) {
    if !row.token.is_empty() && !row.amount.is_empty() && !row.buyer.is_empty() {
        return;
    }
    let Some(pk) = pack.and_then(|b| eravon_orders::table::pack_of(b)) else { return };
    if row.buyer.is_empty() {
        row.buyer = pk.receipt.buyer_key.to_ascii_lowercase();
    }
    if row.token.is_empty() {
        row.token = pk.listing.token.to_ascii_lowercase();
    }
    if row.amount.is_empty() {
        row.amount = pk.listing.order.amount.to_dec();
    }
}

pub fn product_held(pack: Option<&[u8]>) -> bool {
    let Some(pk) = pack.and_then(|b| eravon_orders::table::pack_of(b)) else { return false };
    let held = pk.attachments.iter().map(|a| a.text_md.clone()).find(|t| eravon_goods::terms::goods_of(&pk.listing.terms.block, Some(t)).is_some());
    eravon_goods::terms::goods_of(&pk.listing.terms.block, held.as_deref()).is_some()
}

fn facts(pack: Option<&[u8]>, private: &str) -> (String, String) {
    let Some(pk) = pack.and_then(|b| eravon_orders::table::pack_of(b)) else { return Default::default() };
    let held = pk.attachments.iter().map(|a| a.text_md.clone()).find(|t| eravon_goods::terms::goods_of(&pk.listing.terms.block, Some(t)).is_some());
    let title = match eravon_goods::terms::goods_of(&pk.listing.terms.block, held.as_deref()) {
        Some(text) => eravon_goods::terms::name_of(&text),
        None => private.to_string(),
    };
    (title, pk.listing.order.seller_key.clone())
}

pub struct Page<'a> {
    pub tokens: &'a [eravon_store::settings::TokenRow],
    pub private_goods: &'a str,
    pub company_shut: &'a dyn Fn(String, String, String) -> String,
    pub company_row: fn(Option<&str>, &str, &dyn Fn() -> Option<String>) -> bool,
    pub column_holder: for<'c> fn(&'c crate::company::Company) -> &'c str,
}

pub struct Table {
    pub rows: Vec<BRow>,
    pub unscanned: Option<Said>,
}

fn sw(w: &Wire) -> eravon_watch::Wire<'_> {
    eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries }
}

pub fn rows_of(s: &eravon_vault::session::Session, data: &str, me: &str, w: &Wire, p: &Page, owners_out: &mut Vec<String>) -> Result<Table, Said> {
    rows_for(s, data, me, w, p, owners_out, None)
}

fn named(data: &str, me: &str, mut rows: Vec<BRow>) -> Vec<BRow> {
    let book = eravon_orders::label::all(data, me).unwrap_or_default();
    for r in &mut rows {
        if !r.seller.is_empty() {
            r.row.party = r.seller.to_ascii_lowercase();
        }
        r.row.label = eravon_addrbook::named(&book, &r.row.party).map(|e| e.label.clone()).unwrap_or_default();
    }
    rows
}

pub fn rows_unread(s: &eravon_vault::session::Session, data: &str, me: &str, chain: u64, why: (String, String), p: &Page, owners_out: &mut Vec<String>) -> Result<Table, Said> {
    let (owners, keys) = key_set(s, me)?;
    *owners_out = owners.clone();
    let t = eravon_orders::table::rows_unread(data, &owners, &keys, eravon_scan::scan::Side::Buyer, chain, why).map_err(|(n, d)| Said::bad(&n, d))?;
    let unscanned = t.unscanned.as_ref().map(|(n, d)| Said::bad(n, d.clone()));
    let files = Files::of(data, &owners);
    let rows = t
        .rows
        .into_iter()
        .map(|mut row| {
            let (owner, record, access, pack, rebuilt_seller) = files.at(&row.instance).unwrap_or((me.to_ascii_lowercase(), String::new(), Access::Key, None, String::new()));
            fill_from_pack(&mut row, pack.as_deref());
            let (product, pack_seller) = facts(pack.as_deref(), p.private_goods);
            let seller = if pack_seller.is_empty() { rebuilt_seller } else { pack_seller };
            let receipt = receipt_of(pack.as_deref());
            let mut r = BRow { row, owner, record, access, pack, seller, product, lf_gap: None, budget: None, receipt, offers: Offers::default() };
            worded(&mut r);
            r
        })
        .collect();
    Ok(Table { rows: named(data, me, rows), unscanned })
}

pub fn row_one(s: &eravon_vault::session::Session, data: &str, me: &str, w: &Wire, p: &Page, owners_out: &mut Vec<String>, instance: &str) -> Result<Table, Said> {
    rows_for(s, data, me, w, p, owners_out, Some(instance))
}

fn rows_for(s: &eravon_vault::session::Session, data: &str, me: &str, w: &Wire, p: &Page, owners_out: &mut Vec<String>, only: Option<&str>) -> Result<Table, Said> {
    let (owners, keys) = key_set(s, me)?;
    *owners_out = owners.clone();
    let t = eravon_orders::table::table_for(data, &owners, &keys, eravon_scan::scan::Side::Buyer, &sw(w), only).map_err(|(n, d)| Said::bad(&n, d))?;
    let unscanned = t.unscanned.as_ref().map(|(n, d)| Said::bad(n, d.clone()));
    let co = company_of(w, data, me, p.company_shut);
    let co_addr = eravon_vault::store::parties_of(data, me).map_err(|e| Said::bad(e.name(), e.detail()))?.into_iter().nth(1);
    let now = std::cell::OnceCell::new();
    let files = Files::of(data, &owners);
    let rows: Vec<BRow> = t.rows
        .into_iter()
        .map(|mut row| {
            let l = files.at(&row.instance);
            let (owner, record, access, pack, rebuilt_seller) = l.unwrap_or((me.to_ascii_lowercase(), String::new(), Access::Key, None, String::new()));
            fill_from_pack(&mut row, pack.as_deref());
            if row.decimals.is_none() && eravon_vault::tokens::find(p.tokens, w.table.on, &row.token).is_none() && !row.token.is_empty() {
                row.decimals = eravon_standard::chain::side_decimals(&w.t, &w.table, &row.token);
            }
            let (product, pack_seller) = facts(pack.as_deref(), p.private_goods);
            let seller = if pack_seller.is_empty() { rebuilt_seller } else { pack_seller };
            let ours = (p.company_row)(co_addr.as_deref(), &row.buyer, &|| acting_on(w, &row.instance, &row.case_id, &row.buyer));
            let access = if ours { Access::Company } else { access };
            let opened = row.chain.as_ref().is_some_and(|v| v.phase != 0);
            let lf_gap = match (&co, ours && opened) {
                (Some(Ok(c)), true) => Some(lf_gap(w, c, &row, p.column_holder)),
                (Some(Err(s)), true) => Some(Err(s.clone())),
                _ => None,
            };
            let receipt = receipt_of(pack.as_deref());
            BRow { row, owner, record, access, pack, seller, product, lf_gap, budget: None, receipt, offers: Offers::default() }
        })
        .collect();
    let mut rows = rows;
    {
        let sw = sw(w);
        let mut again: Vec<(String, &mut eravon_orders::table::Row)> = rows.iter_mut().filter(|r| pre_open(r)).map(|r| (r.owner.clone(), &mut r.row)).collect();
        let _ = eravon_orders::table::reread_many(data, eravon_scan::scan::Side::Buyer, &sw, &mut again);
    }
    let at = rows.iter().any(pre_open).then(|| *now.get_or_init(|| eravon_standard::precheck::chain_now(&w.t, &w.table).ok())).flatten();
    eravon_chain::read::together(&w.t, &w.table, || {
        let pre: Vec<&BRow> = rows.iter().filter(|r| pre_open(r)).collect();
        a1::chain::ahead_erc20_balances(&w.t, &w.table, &pre.iter().map(|r| (r.row.token.clone(), r.row.instance.clone())).collect::<Vec<_>>());
        if let Some(now) = at {
            let views: Vec<(String, Vec<u8>)> = pre
                .iter()
                .filter_map(|r| {
                    let c = r.case();
                    let o = unopened(&c).filter(|o| a1::precheck::in_window(o.offer.expiry.min(o.open_by), now).is_ok())?;
                    let logic = c.pack.as_ref().and_then(|b| eravon_orders::table::pack_of(b)).map_or_else(|| w.logic.clone(), |p| p.listing.logic.clone());
                    let k = a1::order::addr_of("卖家钥", &o.offer.seller_key).ok()?;
                    Some((logic, a1::call::revoked(&k, &o.offer.terms_hash).ok()?))
                })
                .collect();
            a1::chain::ahead_views(&w.t, &w.table, &views);
        }
    });
    let wire = std::sync::Arc::new(w.clone());
    let held = data.to_string();
    let budgets = eravon_chain::read::side_by_side(rows.to_vec(), move |r| budget_of(&wire, &held, &r, at));
    for (r, b) in rows.iter_mut().zip(budgets) {
        r.budget = b;
        worded(r);
    }
    offers_read(w, &mut rows, || *now.get_or_init(|| eravon_standard::precheck::chain_now(&w.t, &w.table).ok()));
    Ok(Table { rows: named(data, me, rows), unscanned })
}

fn offers_read(w: &Wire, rows: &mut [BRow], now: impl Fn() -> Option<u64>) {
    let mut open: Vec<(&mut BRow, eravon_scan::board::OfCase, u64)> = Vec::new();
    for r in rows.iter_mut() {
        let Some((of, at)) = super::settle::case_of(&r.row) else { continue };
        open.push((r, of, at));
    }
    let Some(from) = open.iter().map(|x| x.2).min() else { return };
    let (mut rows, cases): (Vec<&mut BRow>, Vec<_>) = open.into_iter().map(|(r, c, _)| (r, c)).unzip();
    let read = eravon_scan::board::settles_by_cases(&w.t, &w.table, &cases, w.chain_id, from).map_err(|f| Said::bad(&f.name(), f.detail()));
    match (read, now()) {
        (Ok(got), Some(now)) => rows.iter_mut().zip(got).for_each(|(r, v)| r.offers = Offers::read(v.into_iter().map(|(p, st)| (p.tx, st.expiry)).collect(), now)),
        (Ok(_), None) => {}
        (Err(why), _) => rows.iter_mut().for_each(|r| r.offers.unread = Some(why.clone())),
    }
}

pub fn shown_of<'a>(rows: &'a [BRow], done: Option<bool>, q: &str, from: &str, to: &str) -> (Vec<&'a BRow>, Option<Said>) {
    let all: Vec<Row> = rows.iter().map(|x| x.row.clone()).collect();
    let tab: Vec<&BRow> = rows.iter().filter(|x| done.is_none_or(|d| eravon_orders::table::done_in(&all, &x.row) == d)).collect();
    if q.trim().is_empty() && from.trim().is_empty() && to.trim().is_empty() {
        return (tab, None);
    }
    let searched: Vec<Row> = rows
        .iter()
        .map(|x| {
            let mut row = x.row.clone();
            if row.product.is_empty() {
                row.product = x.product.clone();
            }
            row
        })
        .collect();
    match eravon_orders::table::search(&searched, q, from, to) {
        Ok(h) => (tab.into_iter().filter(|x| h.iter().any(|i| i.instance.eq_ignore_ascii_case(&x.row.instance))).collect(), None),
        Err((n, d)) => (tab, Some(Said::bad(&n, d))),
    }
}

pub fn acts(r: &BRow, read_only: fn(&BRow) -> bool) -> Vec<&'static str> {
    acts_under(r, eravon_literals::constants::past_switch(), read_only)
}

pub fn acts_under(r: &BRow, switch: bool, read_only: fn(&BRow) -> bool) -> Vec<&'static str> {
    if r.row.trial() && !switch {
        return Vec::new();
    }
    shown_acts(r, read_only).iter().copied().filter(|a| !past_lacks(r, read_only).contains(a)).collect()
}

pub fn past_lacks(r: &BRow, read_only: fn(&BRow) -> bool) -> Vec<&'static str> {
    if !r.row.trial() {
        return Vec::new();
    }
    shown_acts(r, read_only).iter().copied().filter(|a| PAST_LACKS_ACTS.contains(a)).collect()
}

pub fn shown_acts(r: &BRow, read_only: fn(&BRow) -> bool) -> Vec<&'static str> {
    use eravon_orders::status::Word;
    let pastes = r.row.status.as_ref().is_ok_and(|s| matches!(s.word, Word::Disputed | Word::JudgeOverdue));
    word_acts(r, read_only).iter().copied().filter(|a| *a != "settle" || pastes || r.offers.until.is_some()).collect()
}

fn word_acts(r: &BRow, read_only: fn(&BRow) -> bool) -> &'static [&'static str] {
    use eravon_orders::status::Word;
    if read_only(r) {
        return &[];
    }
    match r.row.status.as_ref().map(|s| s.word) {
        Ok(Word::AwaitDeploy) | Ok(Word::AwaitPay) => match &r.budget {
            Some(Ok(b)) => budget_acts(b),
            _ => &["expire"],
        },
        Ok(Word::Revoked) if r.row.chain.as_ref().is_none_or(|v| v.phase == 0) => match &r.budget {
            Some(Ok(b)) if b.emptied.is_some() => &[],
            _ => &["expire"],
        },
        Ok(_) => r.row.status.as_ref().map_or(&[], |s| s.buyer_acts(r.access == Access::Company)),
        Err(_) => &[],
    }
}

pub fn budget_acts(b: &Budget) -> &'static [&'static str] {
    if b.emptied.is_some() {
        &[]
    } else if b.lapsed {
        &["expire"]
    } else if b.stage_off.is_some() {
        &["cancel"]
    } else if b.paid() && b.buyer_may_open {
        &["openCase", "cancel"]
    } else {
        &["cancel"]
    }
}

pub fn read_only(r: &BRow) -> bool {
    !matches!(r.access, Access::Key | Access::Company) || r.row.unrecorded()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pre {
    RevokedOpen,
    Ended(eravon_orders::status::Word),
    LapsedOpen,
    StageOff,
    AwaitOpen,
    AwaitPay,
}

impl Pre {
    pub fn word(self) -> &'static str {
        match self {
            Pre::RevokedOpen => "revokedOpen",
            Pre::Ended(w) => w.word(),
            Pre::LapsedOpen => "lapsedOpen",
            Pre::StageOff => "stageOff",
            Pre::AwaitOpen => "awaitOpen",
            Pre::AwaitPay => eravon_orders::status::Word::AwaitPay.word(),
        }
    }
}

pub fn pre_state(r: &BRow) -> Option<Pre> {
    match r.budget.as_ref()? {
        Ok(b) if b.revoked => Some(Pre::RevokedOpen),
        Ok(b) if b.emptied.is_some() => Some(Pre::Ended(ended_word(b))),
        Ok(b) if b.lapsed => Some(Pre::LapsedOpen),
        Ok(b) if b.stage_off.is_some() => Some(Pre::StageOff),
        Ok(b) if b.paid() => Some(Pre::AwaitOpen),
        Ok(_) => Some(Pre::AwaitPay),
        Err(_) => None,
    }
}

pub fn worded(r: &mut BRow) {
    if let Some(Pre::Ended(word)) = pre_state(r) {
        r.row.status = Ok(eravon_orders::status::Status { cleared: true, ..eravon_orders::status::Status::of(word) });
    }
}

pub fn ended_word(b: &Budget) -> eravon_orders::status::Word {
    use eravon_orders::status::Word;
    if b.emptied == Some(Take::Revoked) { Word::Revoked } else { Word::Expired }
}

pub fn row_out(r: &BRow, tokens: &[eravon_store::settings::TokenRow], read_only: fn(&BRow) -> bool) -> Out {
    let (word, say) = match &r.row.status {
        Ok(s) => (s.word.word().to_string(), s.word.say().to_string()),
        Err((n, d)) => (n.clone(), d.clone()),
    };
    let mut v = vec![
        ("access", Out::S(match r.access {
            Access::Key => "key",
            Access::ByCall => "byCall",
            Access::Company => "company",
        }
        .into())),
        ("acts", Out::A(acts(r, read_only).iter().map(|a| Out::S((*a).into())).collect())),
        ("amount", Out::S(r.row.amount.clone())),
        ("amountWord", Out::S(eravon_orders::table::amount_pair_in(tokens, r.row.chain_id, &eravon_vault::tokens::ZH, &r.row.amount, r.row.decimals, &r.row.token).0)),
        ("buyer", Out::S(r.row.buyer.clone())),
        ("caseId", Out::S(r.row.case_id.clone())),
        ("chainId", Out::N(r.row.chain_id)),
        ("ended", crate::deskops::orderpage::ended_out(&r.row)),
        ("instance", Out::S(r.row.instance.clone())),
        ("lead", r.row.status.as_ref().ok().filter(|_| !read_only(r)).and_then(|s| s.buyer_lead(r.access == Access::Company)).map_or(Out::Null, |a| Out::S(a.into()))),
        ("number", Out::S(r.row.number.clone())),
        ("past", Out::B(r.row.past)),
        ("placed", Out::N(r.row.placed)),
        ("preState", Out::S(pre_state(r).map_or("", Pre::word).to_string())),
        ("productHeld", Out::B(product_held(r.pack.as_deref()))),
        ("product", Out::S(r.product.clone())),
        ("record", Out::S(r.record.clone())),
        ("say", Out::S(say)),
        ("seller", Out::S(r.seller.clone())),
        ("sellerLabel", Out::S(r.row.label.clone())),
        ("series", crate::deskops::orderpage::series_out(&r.row.series)),
        ("state", Out::S(word)),
    ];
    v.extend(r.row.unread.as_ref().map(|(n, _)| ("unread", Out::S(n.clone()))));
    v.extend(r.offers.until.map(|u| ("offerUntil", Out::N(u))));
    if let Some(u) = eravon_literals::constants::explorer_of(r.row.chain_id, &r.row.instance) {
        v.push(("explorer", Out::S(u)));
    }
    match &r.lf_gap {
        Some(Ok(g)) => v.push(("lfGap", Out::S(g.clone()))),
        Some(Err(s)) => v.push(("lfGap", s.out())),
        None => {}
    }
    match &r.budget {
        Some(Ok(b)) => v.push((
            "budget",
            Out::O(vec![
                ("buyerMayOpen", Out::B(b.buyer_may_open)),
                ("depositShort", Out::B(b.deposit_short)),
                ("have", Out::S(b.have.clone())),
                ("lapsed", Out::B(b.lapsed)),
                ("revoked", Out::B(b.revoked)),
                ("need", Out::S(b.need.clone())),
                ("owe", Out::S(b.owe.clone())),
                ("payUri", Out::S(b.pay_uri.clone())),
                ("until", Out::N(b.until)),
            ]),
        )),
        Some(Err(s)) => v.push(("budget", s.out())),
        None => {}
    }
    v.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(v)
}

impl Page<'_> {
    pub fn company_row_of(company: Option<&str>, buyer: &str, acting: &dyn Fn() -> Option<String>) -> bool {
        company_row(company, buyer, acting)
    }
}

#[cfg(test)]
pub(crate) mod page_tests {
    use super::*;
    use eravon_orders::status::{Status, Word};

    pub(crate) fn row(word: Word, instance: &str, series: Option<eravon_terms::doc::Series>) -> BRow {
        let row = Row {
            chain_id: 1,
            instance: instance.into(),
            case_id: String::new(),
            record: "kept".into(),
            number: String::new(),
            buyer: String::new(),
            party: String::new(),
            label: String::new(),
            product: String::new(),
            amount: "10".into(),
            token: String::new(),
            status: Ok(Status::of(word)),
            deadline: 0,
            placed: 0,
            block: None,
            chain: None,
            local: None,
            handed: false,
            note: String::new(),
            seen: Default::default(),
            terms_hash: String::new(),
            decimals: None,
            past: false,
            logic: String::new(),
            series,
            unread: None,
        };
        BRow { row, owner: String::new(), record: String::new(), access: Access::Key, pack: None, seller: String::new(), product: String::new(), lf_gap: None, budget: None, receipt: None, offers: Offers::default() }
    }

    fn budget(owe: &str, lapsed: bool, revoked: bool) -> Budget {
        Budget { have: "0".into(), need: "10".into(), owe: owe.into(), until: 0, lapsed, revoked, emptied: None, stage_off: None, buyer_may_open: true, payout: String::new(), receipt: String::new(), pay_uri: String::new(), deposit_short: false, payable: true }
    }

    #[test]
    fn an_order_whose_product_was_taken_down_is_done_once_its_money_is_back_and_says_taken_down() {
        let mut r = row(Word::Revoked, "0xa3", None);
        assert!(!eravon_orders::table::done(&r.row), "taken down with money still in it: not done");
        r.budget = Some(Ok(Budget { emptied: Some(Take::Revoked), lapsed: true, ..budget("0", true, false) }));
        worded(&mut r);
        assert!(r.row.status.as_ref().is_ok_and(|s| s.word == Word::Revoked) && eravon_orders::table::done(&r.row), "victim: a buyer paid back by the seller whose order stays under way for good");
    }

    fn moved(kind: &str, order: &str, amount: &str, at: u64, status: &str) -> crate::deskops::receipts::Tx {
        crate::deskops::receipts::Tx {
            id: String::new(), hash: format!("0x{kind}"), from: String::new(), to: String::new(), payee: String::new(), kind: kind.into(), order: order.into(), token: String::new(), amount: amount.into(), block: String::new(),
            status: status.into(), gas_used: String::new(), gas_price: String::new(), fee: String::new(), at, chain: 1, tx_index: None, l1_fee: String::new(), fee_whole: None, service_fee: String::new(), bought: String::new(),
        }
    }

    #[test]
    fn an_order_that_ended_unopened_says_what_was_paid_and_whether_it_came_back() {
        let at = |r: &BRow, txs: &[crate::deskops::receipts::Tx], seen: Option<Back>| String::from_utf8(eravon_literals::json::write(&money_out(txs, &[], r, seen))).expect("utf8");
        let mut r = row(Word::AwaitDeploy, "0xa1", None);
        assert_eq!(at(&r, &[], None), "null", "still under way");
        r.budget = Some(Ok(Budget { emptied: Some(Take::Lapsed), lapsed: true, ..budget("10", true, false) }));
        worded(&mut r);
        let paid = [moved("expire", "0xa1", "0", 90, "1"), moved("pay", "0xa1", "10", 50, "1"), moved("pay", "0xa1", "7", 40, "0"), moved("pay", "0xb2", "99", 60, "1")];
        let said = at(&r, &paid, None);
        assert!(["\"state\":\"returned\"", "\"amount\":\"10\"", "\"paidAt\":50", "\"returnedAt\":90"].iter().all(|w| said.contains(w)), "victim: a buyer whose agent says three times over that they never paid: {said}");
        let never = at(&r, &[], None);
        assert!(never.contains("\"state\":\"noRecordHere\"") && never.contains("\"amount\":null"), "an order nobody paid is not said to be returned: {never}");
        let elsewhere = at(&r, &[], Some(Back { at: 77, tx: "0xc".into() }));
        assert!(elsewhere.contains("\"state\":\"returned\"") && elsewhere.contains("\"returnedAt\":77"), "paid from another wallet, read off the chain: {elsewhere}");
        let mut blind = row(Word::Expired, "0xa1", None);
        blind.budget = Some(Err(Said::bad("E_NODE", "no node answered")));
        let unseen = at(&blind, &paid[1..2], None);
        assert!(unseen.contains("\"state\":\"notSeenBack\"") && unseen.contains("\"returnedAt\":null"), "victim: a buyer told the money is back while no node was read and it waits at the order's address: {unseen}");
        r = row(Word::AwaitDeploy, "0xa1", None);
        r.budget = Some(Ok(Budget { have: "10".into(), ..budget("0", true, false) }));
        let held = at(&r, &paid[1..2], None);
        assert!(held.contains("\"state\":\"stillIn\"") && held.contains("buyer-expire"), "victim: a buyer who thinks the money is back while it waits at the order's address: {held}");
    }

    #[test]
    fn a_budget_taken_back_reads_expired_and_done_whatever_the_local_record() {
        let mut r = row(Word::AwaitDeploy, "0xa1", None);
        r.budget = Some(Ok(Budget { emptied: Some(Take::Lapsed), lapsed: true, ..budget("0", true, false) }));
        worded(&mut r);
        assert_eq!(r.row.status.as_ref().map(|s| s.word).ok(), Some(Word::Expired));
        assert!(eravon_orders::table::done_in(std::slice::from_ref(&r.row), &r.row), "进「已完成」");
        let mut u = row(Word::AwaitDeploy, "0xa2", None);
        u.budget = Some(Err(Said::bad("E_X", "读不成".to_string())));
        worded(&mut u);
        assert_eq!(u.row.status.as_ref().map(|s| s.word).ok(), Some(Word::AwaitDeploy), "预算读不成照原状态词");
    }

    fn key(o: &Out, k: &str) -> Option<Out> {
        match o {
            Out::O(m) => m.iter().find(|(x, _)| *x == k).map(|(_, v)| v.clone()),
            _ => None,
        }
    }

    fn said(o: Option<Out>) -> Option<String> {
        o.map(|x| String::from_utf8(eravon_literals::json::write(&x)).expect("utf8"))
    }

    #[test]
    fn a_row_says_its_instance_series_actions_and_head_word() {
        let series = eravon_terms::doc::Series { id: format!("0x{}", "11".repeat(32)), stage: 2, stages: 3 };
        let mut r = row(Word::AwaitPay, "0x00000000000000000000000000000000000000d4", Some(series));
        r.budget = Some(Ok(budget("0", true, true)));
        let out = row_out(&r, &[], read_only);
        assert_eq!(said(key(&out, "instance")), said(Some(Out::S("0x00000000000000000000000000000000000000d4".into()))));
        assert!(matches!(key(&out, "series"), Some(Out::O(_))));
        assert_eq!(said(key(&out, "preState")), said(Some(Out::S("revokedOpen".into()))));
        assert_eq!(said(key(&out, "acts")), said(Some(Out::A(vec![Out::S("expire".into())]))), "已下架,可取回:只留取回");
        let mut paid = row(Word::AwaitPay, "0x00000000000000000000000000000000000000d5", None);
        paid.budget = Some(Ok(budget("0", false, false)));
        assert_eq!(pre_state(&paid).map(Pre::word), Some("awaitOpen"));
        paid.budget = Some(Ok(budget("3", false, false)));
        assert_eq!(pre_state(&paid).map(Pre::word), Some("awaitPay"));
        paid.budget = Some(Ok(Budget { stage_off: Some(10_000), ..budget("0", false, false) }));
        assert_eq!((pre_state(&paid).map(Pre::word), shown_acts(&paid, read_only)), (Some("stageOff"), vec!["cancel"]), "victim: a buyer whose earlier installment was refunded, told to wait months for a case that can never open");
    }

    #[test]
    fn the_tabs_split_the_rows_as_the_page_does() {
        let rows = vec![row(Word::Expired, "0x00000000000000000000000000000000000000e1", None), row(Word::AwaitPay, "0x00000000000000000000000000000000000000e2", None)];
        let done: Vec<&str> = shown_of(&rows, Some(true), "", "", "").0.iter().map(|r| r.row.instance.as_str()).collect();
        let active: Vec<&str> = shown_of(&rows, Some(false), "", "", "").0.iter().map(|r| r.row.instance.as_str()).collect();
        assert_eq!(done, vec!["0x00000000000000000000000000000000000000e1"]);
        assert_eq!(active, vec!["0x00000000000000000000000000000000000000e2"]);
        assert_eq!(shown_of(&rows, None, "", "", "").0.len(), 2);
        assert!(shown_of(&rows, None, "", "2026/01/02", "").1.is_some(), "日期写错即说拒");
    }
}

pub type FeeLine = fn(&Row, bool, String) -> String;

pub fn fee_line(row: &Row, earns: bool, s2: String) -> String {
    match &row.chain {
        Some(v) if v.accepted != 0 && !earns && !v.events.iter().any(|e| e.name == "Closed") => "0".to_string(),
        _ => s2,
    }
}

pub fn earns(w: &Wire, r: &BRow) -> Result<bool, Said> {
    let Some(v) = &r.row.chain else { return Ok(false) };
    let now = eravon_standard::precheck::chain_now(&w.t, &w.table).map_err(|e| Said::bad(&e.name(), e.detail()))?;
    let seat = v.seat_state.map(|state| eravon_standard::precheck::Seat { state, accepted: v.accepted != 0, window_end: v.window_end });
    Ok(eravon_standard::precheck::premium_to_judge(eravon_standard::precheck::Close::Settle, v.phase, seat, now))
}

pub fn fee_rows(amount: String, judge_fee: Out, split: Option<&(String, String, String, String)>, mine: Result<Option<(String, usize)>, Said>) -> Vec<(&'static str, Out)> {
    let mut v = vec![("amount", Out::S(amount)), ("judgeFee", judge_fee)];
    if let Some((b, se, j, bb)) = split {
        let s = |x: &String| Out::S(x.clone());
        v.push(("split", Out::O(vec![("bondToBuyer", s(bb)), ("buyer", s(b)), ("judge", s(j)), ("seller", s(se))])));
    }
    match mine {
        Ok(Some((wei, n))) => {
            v.push(("mineFee", Out::S(wei)));
            v.push(("mineTxs", Out::N(n as u64)));
        }
        Ok(None) => {}
        Err(e) => v.push(("mineFee", e.out())),
    }
    v
}

pub type Beside = fn(&str, &str, &BRow, bool) -> Beheld;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Beheld {
    pub in_messages: bool,
    pub ship: Option<ShipStand>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShipStand {
    pub state: String,
    pub asked: bool,
    pub at: u64,
    pub id: String,
    pub say: String,
}

static BESIDE: std::sync::OnceLock<Beside> = std::sync::OnceLock::new();

pub fn beside_by(f: Beside) {
    let _ = BESIDE.set(f);
}

pub fn with_messages(detail: Out, data: &str, me: &str, r: &BRow) -> Out {
    let (Out::O(mut m), Some(read)) = (detail.clone(), BESIDE.get()) else { return detail };
    let done = m.iter().any(|(k, v)| *k == "delivery" && matches!(v, Out::O(d) if d.iter().any(|(k, v)| *k == "done" && matches!(v, Out::B(true)))));
    let b = read(data, me, r, done);
    if let Some((_, Out::O(d))) = m.iter_mut().find(|(k, _)| *k == "delivery") {
        d.push(("inMessages", Out::B(b.in_messages)));
        d.push(("say", Out::S(delivery_say(done, b.in_messages).to_string())));
        d.sort_by(|a, b| a.0.cmp(b.0));
    }
    m.push(("shipTo", b.ship.map_or(Out::Null, |x| ship_stand_out(&x))));
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

pub fn beheld(row: Out, data: &str, me: &str, r: &BRow) -> Out {
    let (Out::O(mut m), Some(read)) = (row.clone(), BESIDE.get()) else { return row };
    m.push(("shipTo", read(data, me, r, false).ship.map_or(Out::Null, |x| ship_stand_out(&x))));
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

const RETURNED: &str = "returned";
const STILL_IN: &str = "stillIn";
const NOT_SEEN_BACK: &str = "notSeenBack";
const NOT_PAID_HERE: &str = "noRecordHere";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Back {
    pub at: u64,
    pub tx: String,
}

pub fn over_unopened(r: &BRow) -> bool {
    use eravon_orders::status::Word;
    matches!(pre_state(r), Some(Pre::Ended(_) | Pre::LapsedOpen | Pre::RevokedOpen)) || matches!(r.row.status.as_ref().map(|s| s.word), Ok(Word::Expired | Word::Cancelled))
}

pub fn paid_here(txs: &[crate::deskops::receipts::Tx], instance: &str) -> Option<(String, u64, String)> {
    let mine: Vec<_> = txs.iter().filter(|t| t.kind == "pay" && t.went_to(instance)).collect();
    let last = mine.first()?;
    let sum = mine.iter().fold(eravon_terms::u256::U256::ZERO, |s, t| s.overflowing_add(&eravon_terms::u256::U256::from_dec(&t.amount).unwrap_or(eravon_terms::u256::U256::ZERO)).0);
    Some((sum.to_dec(), last.at, last.hash.clone()))
}

pub fn back_here(txs: &[crate::deskops::receipts::Tx], r: &BRow) -> Option<Back> {
    let here = txs.iter().find(|t| matches!(t.kind.as_str(), "expire" | "cancel") && t.went_to(&r.row.instance)).map(|t| Back { at: t.at, tx: t.hash.clone() });
    here.or_else(|| r.row.chain.as_ref().and_then(|v| v.events.iter().rev().find(|e| e.name == REFUNDED)).map(|e| Back { at: 0, tx: e.tx.clone() }))
}

pub const REFUNDED: &str = "Refunded";

pub fn money_out(txs: &[crate::deskops::receipts::Tx], tokens: &[eravon_store::settings::TokenRow], r: &BRow, seen: Option<Back>) -> Out {
    if !over_unopened(r) {
        return Out::Null;
    }
    let paid = paid_here(txs, &r.row.instance);
    let still = matches!(&r.budget, Some(Ok(b)) if b.have != "0");
    let back = seen.or_else(|| back_here(txs, r));
    let emptied = matches!(pre_state(r), Some(Pre::Ended(_)));
    let state = match (still, back.is_some() || (emptied && paid.is_some()), paid.is_some()) {
        (true, _, _) => STILL_IN,
        (false, true, _) => RETURNED,
        (false, false, true) => NOT_SEEN_BACK,
        (false, false, false) => NOT_PAID_HERE,
    };
    let say = match state {
        STILL_IN => crate::out::say("付过款,钱还在这一单的地址里,没有退回:用 buyer-expire 取回", "This order was paid and the money is still at its address, not returned: take it back with buyer-expire"),
        RETURNED => crate::out::say("付过款,这一单没有开案,款已原数退回", "This order was paid; no case opened, and the whole payment was returned"),
        NOT_SEEN_BACK => crate::out::say("本机付过这一单;这一回没有查到款还在地址里,也没有查到退回,用 buyer-show 再查", "This machine paid this order; this time neither the money at its address nor its return was seen: look again with buyer-show"),
        _ => crate::out::say("本机没有这一单的付款记录,地址里也没有钱;用别的钱包付的,用 buyer-show 查链上", "This machine holds no payment for this order and its address is empty; if it was paid from another wallet, buyer-show looks on the chain"),
    };
    let amount = paid.as_ref().map(|p| p.0.clone()).or_else(|| match &r.budget {
        Some(Ok(b)) if still => Some(b.have.clone()),
        _ => None,
    });
    let when = |at: u64| if at == 0 { Out::Null } else { Out::N(at) };
    let text = |x: Option<String>| x.filter(|x| !x.is_empty()).map_or(Out::Null, Out::S);
    let word = amount.as_ref().map(|a| eravon_orders::table::amount_pair_in(tokens, r.row.chain_id, &eravon_vault::tokens::ZH, a, r.row.decimals, &r.row.token).0);
    Out::O(vec![
        ("amount", text(amount)),
        ("amountWord", text(word)),
        ("paidAt", when(paid.as_ref().map_or(0, |p| p.1))),
        ("paidTx", text(paid.map(|p| p.2))),
        ("returnedAt", when(back.as_ref().map_or(0, |b| b.at))),
        ("returnedTx", text(back.map(|b| b.tx))),
        ("say", Out::S(say.to_string())),
        ("state", Out::S(state.to_string())),
    ])
}

pub fn receipt_out(r: &BRow) -> Out {
    let Some(text) = receipt_of(r.pack.as_deref()) else { return Out::Null };
    let owed = matches!(pre_state(r), Some(Pre::AwaitOpen));
    let next = if owed { crate::out::say("已付款、还没开案:把 text 整段原样交给卖家,卖家才看得到这一单", "Paid and not opened yet: give text to the seller exactly as it is, or they do not see this order").to_string() } else { String::new() };
    Out::O(vec![("next", if next.is_empty() { Out::Null } else { Out::S(next) }), ("text", Out::S(text))])
}

pub fn joined(row: Out, more: Vec<(&'static str, Out)>) -> Out {
    let Out::O(mut m) = row else { return row };
    m.extend(more);
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

fn delivery_say(done: bool, in_messages: bool) -> &'static str {
    match (done, in_messages) {
        (false, _) => crate::out::say("卖家还没有申报交付", "The seller has not claimed delivery yet"),
        (true, true) => crate::out::say("卖家已交付,交付内容在案内消息里:用 buyer-message-list 读,附件用 buyer-message-fetch 取", "Delivered; what was delivered is in the case messages: read them with buyer-message-list and fetch attachments with buyer-message-fetch"),
        (true, false) => crate::out::say("卖家已申报交付;本机还没有收到卖家在案内消息里发的内容,先用 buyer-message-list 取一次,仍没有就在消息里问卖家", "The seller has claimed delivery; this machine holds nothing from the seller in the case messages yet: fetch them with buyer-message-list, and if there is still nothing ask the seller there"),
    }
}

fn ship_stand_out(x: &ShipStand) -> Out {
    let next = match x.state.as_str() {
        "sent" | "sending" => "",
        "failed" => crate::out::say("没有投到:用 buyer-message-resend 重投", "It did not get through: send it again with buyer-message-resend"),
        "later" if !x.asked => crate::out::say("这一单要寄实物的话,判官接单之后用 buyer-shipto-send --send true 只给这一单发地址", "If this order ships something, send its address once a judge accepts: buyer-shipto-send --send true, for this order alone"),
        "later" => crate::out::say("判官接单之后才发得出:到时用 buyer-shipto-send --send true 只给这一单发。这一单还欠着这一步,记得回来办", "It can go only once a judge accepts: then use buyer-shipto-send --send true, for this order alone. This order still owes that step; come back for it"),
        "auto" => crate::out::say("判官接单后自动发出;桌面没开着时,再调一次 buyer-shipto-auto --send true 才会发", "It goes by itself once a judge accepts; with no desktop running, call buyer-shipto-auto --send true again to have it go"),
        _ => crate::out::say("现在就可以发:buyer-shipto-send --send true", "It can go now: buyer-shipto-send --send true"),
    };
    Out::O(vec![
        ("asked", Out::B(x.asked)),
        ("at", if x.at == 0 { Out::Null } else { Out::N(x.at) }),
        ("id", if x.id.is_empty() { Out::Null } else { Out::S(x.id.clone()) }),
        ("next", if next.is_empty() { Out::Null } else { Out::S(next.to_string()) }),
        ("say", Out::S(x.say.clone())),
        ("state", Out::S(x.state.clone())),
    ])
}

pub fn detail_out(data: &str, r: &BRow, w: &Wire, owners: &[String], fee_line: FeeLine) -> Out {
    let ov = eravon_orders::detail::overview(data, &r.owner, &r.row, None);
    let terms = match r.pack.as_deref().and_then(|b| eravon_orders::table::pack_of(b)) {
        Some(_) => "saved",
        None => "missing",
    };
    let ctx = std::sync::Arc::new((w.clone(), r.row.clone(), data.to_string(), r.owner.clone()));
    let read_record = {
        let c = ctx.clone();
        move || eravon_orders::detail::record(&sw(&c.0), &c.1, None, eravon_orders::detail::signed_since(&c.2, &c.3, &c.1, None))
    };
    let read_delivery = {
        let c = ctx.clone();
        move || eravon_orders::detail::delivery(&c.2, &c.3, &sw(&c.0), &c.1, None)
    };
    let read_dispute = {
        let c = ctx.clone();
        move || eravon_orders::detail::dispute(&c.2, &c.3, &sw(&c.0), &c.1, None)
    };
    let (record, (delivery, dispute)) = if eravon_chain::recall::current().is_none() {
        eravon_chain::read::both(read_record, move || eravon_chain::read::both(read_delivery, read_dispute))
    } else {
        (read_record(), (read_delivery(), read_dispute()))
    };
    let record = record
        .map(|v| Out::A(v.iter().map(|m| Out::O(vec![("at", Out::N(m.at)), ("name", Out::S(m.name.clone())), ("say", Out::S(m.say.clone())), ("tx", Out::S(m.tx.clone()))])).collect()))
        .unwrap_or_else(|(n, d)| Said::bad(&n, d).out());
    let fee = eravon_orders::detail::fee(&r.row);
    let judge_fee = match (&r.row.chain, r.pack.as_deref().and_then(|b| eravon_orders::table::pack_of(b))) {
        (None, Some(pk)) => match usize::try_from(pk.receipt.candidate) {
            Ok(n) => crate::deskops::paypage::signed_premium(w, &pk.listing, n, &pk.receipt.buyer_key).map_or_else(|(n, d)| Said::bad(&n, d).out(), Out::S),
            Err(_) => Said::bad("E_P3_QUOTE", "清单没有这一位候选").out(),
        },
        _ => match earns(w, r) {
            Ok(e) => Out::S(fee_line(&r.row, e, fee.judge_fee.clone())),
            Err(s) => s.out(),
        },
    };
    let judge = if ov.judge.addr.is_empty() {
        r.pack.as_deref().and_then(|b| eravon_orders::table::pack_of(b)).and_then(|pk| eravon_orders::detail::chosen(&pk.listing, pk.receipt.candidate)).unwrap_or_default()
    } else {
        ov.judge.addr.clone()
    };
    Out::O(vec![
        ("delivery", Out::O(vec![("at", if delivery.at == 0 { Out::Null } else { Out::N(delivery.at) }), ("done", Out::B(delivery.done)), ("tx", if delivery.tx.is_empty() { Out::Null } else { Out::S(delivery.tx) })])),
        (
            "dispute",
            match dispute {
                Some(d) => Out::O(vec![("deadline", Out::N(d.deadline)), ("evidence", Out::N(d.evidence.iter().filter(|e| e.kind == "evidence").count() as u64)), ("lf", Out::S(d.lf))]),
                None => Out::S(String::new()),
            },
        ),
        ("fee", Out::O(fee_rows(fee.amount, judge_fee, fee.split.as_ref(), crate::deskops::receipts::order_fee(data, owners, r.row.chain_id, &r.row.instance)))),
        ("overview", Out::O(vec![("backPage", Out::B(back_page(data, r).is_some())), ("judge", Out::S(judge)), ("judgeState", Out::S(ov.judge.state.into())), ("terms", Out::S(terms.into()))])),
        ("record", record),
    ])
}

#[cfg(test)]
mod fee_tab {
    #[test]
    fn the_fee_rows_carry_the_split_once_the_case_closed() {
        use eravon_literals::json::Out;
        let split = ("70".to_string(), "30".to_string(), "5".to_string(), "0".to_string());
        let with = String::from_utf8(eravon_literals::json::write(&Out::O(super::fee_rows("100".into(), Out::S("5".into()), Some(&split), Ok(None))))).unwrap_or_default();
        assert!(with.contains(r#""split":{"bondToBuyer":"0","buyer":"70","judge":"5","seller":"30"}"#), "{with}");
        let before = String::from_utf8(eravon_literals::json::write(&Out::O(super::fee_rows("100".into(), Out::S("5".into()), None, Ok(None))))).unwrap_or_default();
        assert!(!before.contains("split"), "{before}");
    }
}

#[cfg(test)]
mod delivery_tab {
    use eravon_literals::json::Out;

    fn text(o: &Out) -> String {
        String::from_utf8_lossy(&eravon_literals::json::write(o)).into_owned()
    }

    #[test]
    fn what_to_do_next_about_the_address_is_said_for_every_state_that_still_waits() {
        let at = |state: &str| text(&super::ship_stand_out(&super::ShipStand { state: state.into(), asked: true, ..Default::default() }));
        for (state, tool) in [("later", "buyer-shipto-send"), ("auto", "buyer-shipto-auto"), ("hold", "buyer-shipto-send"), ("notSent", "buyer-shipto-send"), ("failed", "buyer-message-resend")] {
            assert!(at(state).contains(tool), "victim: a buyer who paid and left, whose agent comes back and is not told the address is still owed: {state} {}", at(state));
        }
        assert!(at("sent").contains("\"next\":null") && at("sending").contains("\"next\":null"));
    }

    #[test]
    fn a_buyer_is_told_where_what_was_delivered_is_and_never_that_there_is_none() {
        let said = [super::delivery_say(true, true), super::delivery_say(true, false)];
        assert!(said.iter().all(|s| s.contains("buyer-message-list")), "victim: a buyer whose agent reads two empty cells and says the seller delivered nothing: {said:?}");
        assert!(!super::delivery_say(false, false).contains("buyer-message-list"));
    }
}

#[cfg(test)]
mod fee_line_tests {
    use eravon_standard::precheck::{premium_to_judge, Close, Seat, PHASE_DISPUTED};
    use eravon_terms::u256::U256;

    const PREMIUM: &str = "125000";

    fn on_chain(phase: u64, accepted: bool, closed: bool) -> super::Row {
        let v = eravon_dispute::view::CaseView {
            phase,
            seats: 1,
            premium: U256::from_dec(PREMIUM).expect("number"),
            deposit: U256::ZERO,
            lf_held: U256::ZERO,
            pending_redraw: false,
            redraw_deadline: 0,
            judge: String::new(),
            accepted: u64::from(accepted),
            window_end: 1_000,
            seat_state: Some(0),
            amount: U256::ZERO,
            token: String::new(),
            buyer_payout: String::new(),
            seller_fund: String::new(),
            seller_payout: String::new(),
            lf: U256::ZERO,
            events: if closed { vec![eravon_dispute::view::Ev { name: "Closed".into(), block: 1, log_index: 0, tx: String::new(), args: Vec::new() }] } else { Vec::new() },
            past: false,
            logic: String::new(),
        };
        super::Row { chain: Some(v), ..super::page_tests::row(eravon_orders::status::Word::AwaitAccept, "0x00000000000000000000000000000000000000c1", None).row }
    }

    fn earns(r: &super::Row, now: u64) -> bool {
        let v = r.chain.as_ref().expect("on chain");
        premium_to_judge(Close::Settle, v.phase, v.seat_state.map(|state| Seat { state, accepted: v.accepted != 0, window_end: v.window_end }), now)
    }

    #[test]
    fn the_judges_fee_line_is_this_cases_fee_until_the_judge_who_took_it_loses_it_by_the_rule() {
        let waiting = on_chain(1, false, false);
        assert!(!earns(&waiting, 500), "A1: a judge who has not accepted earns nothing yet");
        assert_eq!(super::fee_line(&waiting, earns(&waiting, 500), PREMIUM.into()), PREMIUM, "victim: a buyer who paid and opened, looking at the fee tab before the judge accepts, told the judge's fee is zero");
        let inside = on_chain(PHASE_DISPUTED, true, false);
        assert_eq!(super::fee_line(&inside, earns(&inside, 500), PREMIUM.into()), PREMIUM, "accepted and within the ruling window: this case's fee");
        let late = on_chain(PHASE_DISPUTED, true, false);
        assert!(!earns(&late, 2_000), "A1: past the ruling window the judge who took the case earns nothing");
        assert_eq!(super::fee_line(&late, earns(&late, 2_000), PREMIUM.into()), "0", "victim: a buyer settling after the judge let the ruling window pass, reckoning with a fee the judge no longer gets");
        let closed = on_chain(PHASE_DISPUTED, true, true);
        assert_eq!(super::fee_line(&closed, earns(&closed, 2_000), "40000".into()), "40000", "closed: the split's judge share, as read from S2");
    }
}
