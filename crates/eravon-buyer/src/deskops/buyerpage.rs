use eravon_dispute::view::CaseView;
use eravon_orders::table::Row;
use eravon_standard as a1;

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

pub fn fill_from_pack(row: &mut Row, pack: Option<&[u8]>) {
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

pub fn facts(pack: Option<&[u8]>, private: &str) -> (String, String) {
    let Some(pk) = pack.and_then(|b| eravon_orders::table::pack_of(b)) else { return Default::default() };
    let held = pk.attachments.iter().map(|a| a.text_md.clone()).find(|t| eravon_goods::terms::goods_of(&pk.listing.terms.block, Some(t)).is_some());
    let title = match eravon_goods::terms::goods_of(&pk.listing.terms.block, held.as_deref()) {
        Some(text) => eravon_goods::terms::name_of(&text),
        None => private.to_string(),
    };
    (title, pk.listing.order.seller_key.clone())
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
