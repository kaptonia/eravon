use eravon_store::record::Kind;
use eravon_store::seam::Box_;

use super::field;
use super::{Fault, PART_DRAFT, PART_EDIT};
use crate::draft::Draft;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub id: String,
    pub chain: u64,
    pub published: bool,
    pub revoked: bool,
    pub company: bool,
    pub stale: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limit {
    pub group: String,
    pub cap: u64,
    pub short: bool,
    pub pieces: Vec<Piece>,
    pub ever: Vec<String>,
}

impl Limit {
    pub fn revocable(&self) -> Vec<&Piece> {
        self.pieces.iter().filter(|p| p.published && !p.company && (!p.revoked || !p.stale.is_empty())).collect()
    }

    pub fn revoked(&self) -> bool {
        self.pieces.iter().any(|p| p.published && p.revoked)
    }

    pub fn on(&self) -> bool {
        self.cap > 0
    }

    pub fn published(&self) -> bool {
        self.pieces.iter().any(|p| p.published)
    }

    pub fn holds(&self, terms_hash: &str) -> bool {
        let h = bare(terms_hash);
        self.ever.iter().any(|x| *x == h)
    }
}

pub fn bare(h: &str) -> String {
    let h = h.trim().to_ascii_lowercase();
    h.strip_prefix("0x").unwrap_or(&h).to_string()
}

struct Seen {
    group: String,
    cap: Option<u64>,
    short: bool,
    limitable: bool,
    piece: Piece,
    ever: Vec<String>,
}

fn seen(data: &str, me: &str) -> Result<Vec<Seen>, Fault> {
    let s = eravon_vault::store::open_read(data)?;
    let mut out = Vec::new();
    let every: Vec<eravon_store::record::Record> = super::records(data, me)?.into_iter().map(|(_, r)| r).collect();
    for owner in eravon_vault::store::archive_of(data, me)? {
        let rows = match s.list(&owner, Box_::Products) {
            Ok(r) => r,
            Err(eravon_store::fault::Fault::Missing(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        for r in rows.iter().filter(|r| r.kind == Kind::Product) {
            if out.iter().any(|x: &Seen| x.piece.id == r.id) {
                continue;
            }
            let chain = super::item_chain(&s, &owner, r, data, me);
            let Some(d) = s.part(&owner, Box_::Products, &r.id, PART_DRAFT).ok().and_then(|b| Draft::open(&b, chain)) else { continue };
            let prefix = format!("terms-{}-v", r.id);
            let docs: Vec<_> = rows.iter().filter(|t| t.kind == Kind::TermsDocument && t.id.starts_with(&prefix)).collect();
            let ever = docs.iter().filter_map(|t| t.field(field::TERMS_HASH)).map(bare).collect();
            let current = r.field(field::TERMS_ID);
            let stale = docs.iter().filter(|t| Some(t.id.as_str()) != current && t.field(field::REVOKED).is_none()).map(|t| t.id.clone()).collect();
            let group = super::group_word(r);
            let (own, stock) = (crate::opening::cap_of(&d), super::auto::cap_in(&every, &group));
            out.push(Seen {
                group,
                cap: least(own, stock),
                short: stock.is_some_and(|s| own.is_none_or(|o| s <= o)),
                limitable: !crate::opening::later_stage(&d),
                piece: Piece {
                    id: r.id.clone(),
                    chain,
                    published: r.field(field::DRAFT) == Some("false"),
                    revoked: r.field(field::REVOKED).is_some(),
                    company: r.field(field::COMPANY).is_some(),
                    stale,
                },
                ever,
            });
        }
    }
    Ok(out)
}

pub fn least(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    a.into_iter().chain(b).min()
}

fn gather(all: &[Seen], group: &str, cap: u64) -> Limit {
    let mates: Vec<&Seen> = all.iter().filter(|y| y.group == group).collect();
    Limit {
        group: group.to_string(),
        cap,
        short: mates.iter().any(|y| y.short),
        pieces: mates.iter().map(|y| y.piece.clone()).collect(),
        ever: mates.iter().flat_map(|y| y.ever.iter().cloned()).collect(),
    }
}

pub fn groups(data: &str, me: &str) -> Result<Vec<Limit>, Fault> {
    let all = seen(data, me)?;
    let mut out: Vec<Limit> = Vec::new();
    for x in &all {
        let Some(cap) = x.cap else { continue };
        if out.iter().any(|l| l.group == x.group) {
            continue;
        }
        out.push(gather(&all, &x.group, cap));
    }
    Ok(out)
}

pub fn docs(data: &str, me: &str) -> Result<Vec<(String, Vec<String>)>, Fault> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for x in seen(data, me)? {
        match out.iter_mut().find(|(g, _)| *g == x.group) {
            Some((_, d)) => d.extend(x.ever),
            None => out.push((x.group, x.ever)),
        }
    }
    Ok(out)
}

pub fn item(data: &str, me: &str, id: &str) -> Result<Option<Limit>, Fault> {
    let all = seen(data, me)?;
    let Some(x) = all.iter().find(|x| x.piece.id == id).filter(|x| x.limitable) else { return Ok(None) };
    let cap = all.iter().filter(|y| y.group == x.group).find_map(|y| y.cap).unwrap_or(0);
    Ok(Some(gather(&all, &x.group, cap)))
}

pub fn of_terms(data: &str, me: &str, terms_hash: &str) -> Option<Limit> {
    groups(data, me).ok()?.into_iter().find(|l| l.holds(terms_hash))
}

pub fn of_piece(data: &str, me: &str, id: &str) -> Result<Option<Limit>, Fault> {
    Ok(groups(data, me)?.into_iter().find(|l| l.pieces.iter().any(|p| p.id == id)))
}

pub fn set_cap(data: &str, writer: &str, me: &str, now: u64, id: &str, cap: u64) -> Result<usize, Fault> {
    let pieces = super::pieces_of(data, me, id)?;
    let s = eravon_vault::store::open_write(data, writer, now)?;
    let owners = eravon_vault::store::archive_of(data, me)?;
    let mut n = 0;
    for p in &pieces {
        let Some((owner, rec)) = owners.iter().find_map(|o| s.get(o, Box_::Products, &p.id).ok().map(|r| (o.clone(), r))) else { continue };
        let chain = super::item_chain(&s, &owner, &rec, data, me);
        let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
        for name in [PART_DRAFT, PART_EDIT] {
            if !rec.parts.iter().any(|(x, _)| x == name) {
                continue;
            }
            let b = s.part(&owner, Box_::Products, &p.id, name)?;
            let mut d = Draft::open(&b, chain).ok_or_else(|| Fault::Form(p.id.clone()))?;
            if d.max_orders != Some(cap) {
                d.max_orders = Some(cap);
                parts.push((name.to_string(), d.seal()));
            }
        }
        if parts.is_empty() {
            continue;
        }
        s.put(&owner, Kind::Product, &p.id, &rec.fields, &parts, now)?;
        n += 1;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_790_000_000;

    fn seller() -> (String, String, eravon_vault::session::Session) {
        let data = eravon_vault::testing::fresh();
        let mut v = eravon_vault::vault::create("48261537", eravon_store::vault::Seat::Seller, "主钥", Some("test test test test test test test test test test test junk"), NOW).expect("建得出库");
        v.write(&data).expect("落得下盘");
        let mut session = eravon_vault::session::Session::locked(&data);
        session.unlock("48261537").expect("开得了");
        let me = eravon_vault::accounts::who(&data, eravon_store::vault::Seat::Seller).expect("首枚钥").to_ascii_lowercase();
        let s = eravon_vault::store::open_write(&data, "goods-test", NOW).expect("可写");
        s.init(&eravon_store::settings::Global::default()).expect("铺得下");
        s.init_identity(&me, NOW).expect("登记身份");
        (data, me, session)
    }

    fn piece(data: &str, me: &str, id: &str, chain: u64, group: &str, d: &Draft, docs: &[&str], revoked: bool) {
        let s = eravon_vault::store::open_write(data, "goods-test", NOW).expect("可写");
        let mut fields = vec![
            (field::DRAFT.to_string(), "false".to_string()),
            (field::VERSION.to_string(), docs.len().to_string()),
            (field::CHAIN.to_string(), chain.to_string()),
            (field::GROUP.to_string(), group.to_string()),
            (field::TERMS_ID.to_string(), format!("terms-{id}-v{}", docs.len())),
        ];
        if revoked {
            fields.push((field::REVOKED.to_string(), "0xdd".to_string()));
        }
        s.put(me, Kind::Product, id, &fields, &[(PART_DRAFT.to_string(), d.seal())], NOW).expect("落档");
        for (i, h) in docs.iter().enumerate() {
            s.put(me, Kind::TermsDocument, &format!("terms-{id}-v{}", i + 1), &[(field::TERMS_HASH.to_string(), format!("0x{}", h.repeat(32)))], &[], NOW).expect("条款");
        }
    }

    #[test]
    fn an_item_on_two_chains_is_one_limit_over_every_document_of_both() {
        let (data, me, _session) = seller();
        let on = Draft { limit_orders: true, max_orders: Some(2), ..Draft::default() };
        piece(&data, &me, "p1", 1, "g1", &on, &["aa", "ab"], false);
        piece(&data, &me, "p2", 2, "g1", &on, &["bc"], false);
        piece(&data, &me, "q1", 1, "g2", &Draft::default(), &["cc"], false);
        let all = groups(&data, &me).expect("读得出");
        assert_eq!(all.len(), 1, "an item with the switch off has no limit");
        let l = &all[0];
        assert_eq!(l.cap, 2);
        let mut ever = l.ever.clone();
        ever.sort();
        assert_eq!(ever, vec!["aa".repeat(32), "ab".repeat(32), "bc".repeat(32)], "victim: a seller whose item sold past the cap on links of an older version; every version of every chain counts");
        assert!(l.holds(&format!("0x{}", "aa".repeat(32))), "an order on an older document is this item's and counts");
        assert_eq!(of_terms(&data, &me, &format!("0X{}", "BC".repeat(32))).map(|x| x.group), Some("g1".to_string()));
        assert_eq!(of_terms(&data, &me, &format!("0x{}", "cc".repeat(32))), None);
        assert_eq!(l.revocable().len(), 2);
        assert!(!l.revoked());
        assert!(l.published());
    }

    #[test]
    fn an_item_with_the_switch_off_is_still_found_with_every_document_it_had() {
        let (data, me, _session) = seller();
        piece(&data, &me, "q1", 1, "g2", &Draft::default(), &["cc", "cd"], false);
        let l = item(&data, &me, "q1").expect("读得出").expect("一件");
        assert_eq!((l.cap, l.ever.len(), l.published()), (0, 2, true), "victim: a seller who turns the limit on for an item already sold and gets a cap the old orders eat at once");
        assert_eq!(item(&data, &me, "nope").expect("读得出"), None);
        let mut d = Draft { limit_orders: true, ..Draft::default() };
        d.series_id = format!("0x{}", "ab".repeat(32));
        d.stages = "2".into();
        d.stage = "2".into();
        piece(&data, &me, "s2", 1, "g3", &d, &["dd"], false);
        assert_eq!(item(&data, &me, "s2").expect("读得出"), None, "a later stage of a series has no limit of its own");
    }

    #[test]
    fn one_chain_taken_down_and_the_other_not_leaves_the_other_to_retry() {
        let (data, me, _session) = seller();
        let on = Draft { limit_orders: true, ..Draft::default() };
        piece(&data, &me, "p1", 1, "g1", &on, &["aa"], true);
        piece(&data, &me, "p2", 2, "g1", &on, &["bc"], false);
        let l = of_piece(&data, &me, "p1").expect("读得出").expect("有限制");
        assert!(l.revoked(), "the card shows the item taken down");
        assert_eq!(l.revocable().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["p2"], "victim: a buyer let to order on the chain whose take-down did not go through");
    }

    fn stale_of(data: &str, me: &str, id: &str) -> Vec<String> {
        let l = of_piece(data, me, id).expect("读得出").expect("有限制");
        let mut v = l.pieces.iter().find(|p| p.id == id).map(|p| p.stale.clone()).unwrap_or_default();
        v.sort();
        v
    }

    #[test]
    fn every_older_version_of_a_full_item_is_left_to_take_down_until_its_document_is_marked() {
        let (data, me, _session) = seller();
        let on = Draft { limit_orders: true, max_orders: Some(1), ..Draft::default() };
        piece(&data, &me, "p1", 1, "g1", &on, &["aa", "ab", "ac"], true);
        assert_eq!(stale_of(&data, &me, "p1"), ["terms-p1-v1", "terms-p1-v2"], "victim: a buyer paying on a link of an older version after the item filled; the current version alone was taken down");
        let l = of_piece(&data, &me, "p1").expect("读得出").expect("有限制");
        assert_eq!(l.revocable().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["p1"], "the current version taken down still leaves the older ones to send");
        super::super::save::version_revoked(&data, &me, "goods-test", NOW + 1, "terms-p1-v2", "0xb2").expect("记下");
        assert_eq!(stale_of(&data, &me, "p1"), ["terms-p1-v1"], "a version that did not go through is the only one sent again");
        super::super::save::version_revoked(&data, &me, "goods-test", NOW + 2, "terms-p1-v1", "0xb1").expect("记下");
        assert_eq!(stale_of(&data, &me, "p1"), Vec::<String>::new());
        assert!(of_piece(&data, &me, "p1").expect("读得出").expect("有限制").revocable().is_empty(), "every version taken down: nothing left to send");
        let r = eravon_vault::store::open_read(&data).expect("可读");
        assert_eq!(r.get(&me, Box_::Products, "terms-p1-v1").expect("那一份").field(field::TERMS_HASH), Some(format!("0x{}", "aa".repeat(32)).as_str()), "marking keeps the document's own fields");
    }

    #[test]
    fn taking_down_the_current_version_marks_its_document_and_one_version_is_as_before() {
        let (data, me, _session) = seller();
        let on = Draft { limit_orders: true, max_orders: Some(1), ..Draft::default() };
        piece(&data, &me, "p1", 1, "g1", &on, &["aa"], false);
        assert_eq!(stale_of(&data, &me, "p1"), Vec::<String>::new(), "one version: only the current one to take down");
        super::super::save::revoked_recorded(&data, &me, "goods-test", NOW + 1, "p1", "0xd1").expect("记撤单");
        let r = eravon_vault::store::open_read(&data).expect("可读");
        assert_eq!(r.get(&me, Box_::Products, "terms-p1-v1").expect("那一份").field(field::REVOKED), Some("0xd1"), "victim: a seller whose item is published again; the version taken down is not sent a second time");
        drop(r);
        assert!(of_piece(&data, &me, "p1").expect("读得出").expect("有限制").revocable().is_empty());
    }

    #[test]
    fn the_cap_is_written_to_every_record_of_the_item_at_once() {
        let (data, me, _session) = seller();
        let on = Draft { limit_orders: true, ..Draft::default() };
        piece(&data, &me, "p1", 1, "g1", &on, &["aa"], false);
        piece(&data, &me, "p2", 2, "g1", &on, &["bc"], false);
        assert_eq!(set_cap(&data, "goods-test", &me, NOW + 1, "p1", 5).expect("写得下"), 2);
        let r = eravon_vault::store::open_read(&data).expect("可读");
        for id in ["p1", "p2"] {
            let d = Draft::open(&r.part(&me, Box_::Products, id, PART_DRAFT).expect("那一份"), 1).expect("读得回");
            assert_eq!(d.max_orders, Some(5), "victim: a seller whose other chain kept the old cap; {id}");
        }
        drop(r);
        assert_eq!(set_cap(&data, "goods-test", &me, NOW + 2, "p2", 5).expect("写得下"), 0, "the same number writes nothing");
        assert_eq!(of_piece(&data, &me, "p2").expect("读得出").map(|l| l.cap), Some(5));
    }

    #[test]
    fn a_new_number_left_on_a_product_on_sale_writes_no_edit_draft() {
        let (data, me, _session) = seller();
        let on = Draft { limit_orders: true, max_orders: Some(2), ..Draft::default() };
        piece(&data, &me, "p1", 1, "g1", &on, &["aa"], false);
        assert_eq!(set_cap(&data, "goods-test", &me, NOW + 1, "p1", 4).expect("写得下"), 1);
        let r = eravon_vault::store::open_read(&data).expect("可读");
        let rec = r.get(&me, Box_::Products, "p1").expect("那一件");
        assert_eq!(rec.field(field::EDITING), None, "victim: a seller who changes the orders left from the command line and finds an edit draft nobody asked for on the product on sale");
        assert!(!rec.parts.iter().any(|(x, _)| x == PART_EDIT));
        assert_eq!(rec.field(field::DRAFT), Some("false"));
        assert_eq!(Draft::open(&r.part(&me, Box_::Products, "p1", PART_DRAFT).expect("那一份"), 1).expect("读得回").max_orders, Some(4));
    }

    #[test]
    fn a_later_stage_of_a_series_has_no_limit_of_its_own() {
        let (data, me, _session) = seller();
        let mut d = Draft { limit_orders: true, ..Draft::default() };
        d.series_id = format!("0x{}", "ab".repeat(32));
        d.stages = "2".into();
        d.stage = "2".into();
        piece(&data, &me, "p1", 1, "g1", &d, &["aa"], false);
        assert_eq!(groups(&data, &me).expect("读得出"), Vec::new(), "victim: a buyer of stage 1 whose stage 2 the seller took down");
    }
}
