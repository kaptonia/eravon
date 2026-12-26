use eravon_cands::table::Side;
use eravon_goods::bundle::{self, Bundle, Refused};
use eravon_goods::goods::{self as g1, Act, Ctx, Done, Saved};

pub const E_BUNDLE_CANDS_UNREAD: &str = "E_BUNDLE_CANDS_UNREAD";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum No {
    Bundle(Refused),
    Cands(String, String),
    Goods(String, String),
}

impl No {
    pub fn said(&self) -> (String, String) {
        match self {
            No::Bundle(r) => (r.name.to_string(), r.detail.clone()),
            No::Cands(n, d) | No::Goods(n, d) => (n.clone(), d.clone()),
        }
    }

    pub fn args(&self) -> Vec<String> {
        match self {
            No::Bundle(r) => r.args.clone(),
            _ => Vec::new(),
        }
    }
}

fn goods(e: g1::Fault) -> No {
    let (n, d) = e.said();
    No::Goods(n, d)
}

fn cands(e: eravon_cands::fault::Fault) -> No {
    No::Cands(e.name().to_string(), e.detail())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub bundle: Bundle,
    pub chains: Vec<u64>,
    pub skipped: Vec<u64>,
    pub token_missing: Vec<u64>,
    pub adding: Vec<usize>,
    pub having: Vec<usize>,
    pub imported: Vec<String>,
    pub board: super::restock::Board,
}

impl Plan {
    pub fn asks_again(&self) -> bool {
        !self.imported.is_empty() && (self.bundle.form == bundle::Form::One || (0..self.bundle.drafts.len()).any(|i| self.bundle.key(i).is_none()))
    }
}

pub fn side_of(kind: &str) -> Side {
    if kind == bundle::KIND_GUILD { Side::Guild } else { Side::Judge }
}

pub fn read(bytes: &[u8]) -> Result<Bundle, No> {
    bundle::open(bytes).map_err(No::Bundle)
}

pub fn imported(data: &str, me: &str, fingerprint: &str) -> Vec<(String, usize)> {
    let Ok(recs) = g1::records(data, me) else { return Vec::new() };
    let mut out: Vec<(String, usize)> = recs
        .iter()
        .filter_map(|(_, r)| {
            let (fp, i) = r.field(g1::BUNDLE)?.split_once(':')?;
            (fp == fingerprint).then(|| (r.id.clone(), i.parse().unwrap_or(0)))
        })
        .collect();
    out.sort();
    out
}

fn held_already(rows: &[eravon_store::record::Candidate], address: &str) -> bool {
    rows.iter().any(|r| r.address.eq_ignore_ascii_case(address))
}


fn from_of(b: &Bundle) -> Option<eravon_store::record::From> {
    Some(eravon_store::record::From { bundle: b.fingerprint.clone(), site: b.from.name.clone() })
}


pub fn plan(data: &str, me: &str, b: Bundle, now: u64) -> Result<Plan, No> {
    let home = eravon_cands::table::home_chains(data, me).map_err(cands)?;
    let chains: Vec<u64> = b.chains.iter().copied().filter(|c| home.contains(c)).collect();
    let skipped: Vec<u64> = b.chains.iter().copied().filter(|c| !home.contains(c)).collect();
    if chains.is_empty() {
        let list = b.chains.iter().map(u64::to_string).collect::<Vec<_>>().join(", ");
        return Err(No::Bundle(Refused { name: bundle::E_BUNDLE_NO_CHAIN, args: vec![list.clone()], detail: format!("none of the bundle's chains is added here: {list}") }));
    }
    let token_missing: Vec<u64> = chains.iter().copied().filter(|c| g1::pick_token(data, *c, &b.token).is_err()).collect();
    let rows = match eravon_cands::table::list(data, me) {
        Ok(r) => r,
        Err(eravon_cands::fault::Fault::Missing(_)) => Vec::new(),
        Err(e) => return Err(cands(e)),
    };
    let (mut adding, mut having) = (Vec::new(), Vec::new());
    for (i, c) in b.candidates.iter().enumerate() {
        if held_already(&rows, &c.address) {
            having.push(i);
        } else {
            adding.push(i);
        }
    }
    let cap = eravon_literals::constants::CANDIDATE_CAP;
    if rows.len() + adding.len() > cap {
        return Err(No::Bundle(Refused { name: bundle::E_BUNDLE_CANDS_FULL, args: vec![cap.to_string(), rows.len().to_string(), adding.len().to_string()], detail: format!("the candidate table holds at most {cap}; it has {} and the bundle adds {}", rows.len(), adding.len()) }));
    }
    let imported = imported(data, me, &b.fingerprint).into_iter().map(|(id, _)| id).collect();
    let on: Vec<u64> = chains.iter().copied().filter(|c| !token_missing.contains(c)).collect();
    let board = super::restock::judge(data, me, &b, &on, now)?;
    Ok(Plan { bundle: b, chains, skipped, token_missing, adding, having, imported, board })
}

#[derive(Clone, Debug)]
pub struct Imported {
    pub fingerprint: String,
    pub added: Vec<String>,
    pub pieces: Vec<(usize, Vec<Done>)>,
    pub series: Option<String>,
}

pub fn order(b: &Bundle) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..b.drafts.len()).collect();
    idx.sort_by_key(|i| bundle::stage_of(&b.drafts[*i]));
    idx
}

fn site_of(b: &Bundle, i: usize) -> Option<g1::origin::Origin> {
    b.host().map(|site| g1::origin::Origin {
        site,
        key: b.key(i).unwrap_or_default().to_string(),
        group: b.group(i).unwrap_or_default().to_string(),
        cands: b.candidates.iter().map(|c| c.address.to_ascii_lowercase()).collect(),
        draft: b.draft_digest(i),
        digital: b.digital(i),
    })
}

#[allow(clippy::too_many_arguments)]
pub fn import<'a>(p: &Plan, make: &dyn Fn(u64) -> Ctx<'a>, route: &eravon_goods::company::Route, registries: &[String], still: &dyn Fn() -> bool) -> Result<Imported, No> {
    let first = make(p.chains[0]);
    let (data, me, writer, now) = (first.data, first.me, first.writer, first.now);
    let b = &p.bundle;
    if p.chains.iter().all(|c| p.token_missing.contains(c)) {
        let on = p.chains.iter().map(u64::to_string).collect::<Vec<_>>().join(", ");
        return Err(No::Bundle(Refused { name: bundle::E_BUNDLE_NO_CHAIN, args: vec![on.clone()], detail: format!("the token {} is not known here on any of the bundle's chains: {on}", b.token) }));
    }
    let mut adding: Vec<eravon_cands::table::Adding> = Vec::new();
    for i in &p.adding {
        let c = &b.candidates[*i];
        let side = side_of(&c.kind);
        let seen = match eravon_cands::view::seen_read(route, side, &c.address, registries, now) {
            Ok(s) => s,
            Err(eravon_cands::fault::Absent::Unreachable(why)) => return Err(No::Cands(E_BUNDLE_CANDS_UNREAD.into(), format!("{}: {why}", c.address))),
            Err(_) => String::new(),
        };
        adding.push(eravon_cands::table::Adding { side, input: c.pointer(p.chains[0]), label: c.label.clone(), seen, from: from_of(b) });
    }
    if !still() {
        return Err(No::Goods("E_GOODS_STALE".into(), String::new()));
    }
    let added = eravon_cands::table::add_all(data, writer, now, me, &adding).map_err(cands)?.into_iter().map(|r| r.address).collect();
    let addresses: Vec<String> = b.candidates.iter().map(|c| c.address.clone()).collect();
    let series = if b.series() { Some(eravon_goods::series::fresh().map_err(|e| No::Goods("E_GOODS_SERIES".into(), e))?) } else { None };
    let chains: Vec<u64> = p.chains.iter().copied().filter(|c| !p.token_missing.contains(c)).collect();
    let mut pieces = Vec::new();
    let set: Vec<(u64, String)> = chains.iter().filter_map(|c| g1::pick_token(data, *c, &b.token).ok().map(|t| (*c, t))).collect();
    for i in order(b) {
        let mut from = g1::origin::Source { bundle: format!("{}:{i}", b.fingerprint), origin: site_of(b, i), swap: p.board.named };
        if let Some(it) = p.board.held(i) {
            from.swap = it.fate != super::restock::Fate::Same;
            pieces.push((i, super::restock::write(it, make, &chains, &set, &from).map_err(goods)?));
            continue;
        }
        let mut d = bundle::draft_of(b, i, chains[0], &addresses).map_err(No::Bundle)?;
        if let Some(s) = &series {
            d.series_id = s.clone();
        }
        let (done, _) = g1::save_group_marked(make, None, &d, chains[0], &chains, false, &set, &[], Act::Save, Some(&from)).map_err(goods)?;
        pieces.push((i, done));
    }
    for g in &p.board.gone {
        for (chain, id) in &g.pieces {
            g1::origin::drop_with(&make(*chain), id, (!g.keep).then_some(b.fingerprint.as_str())).map_err(goods)?;
        }
    }
    Ok(Imported { fingerprint: b.fingerprint.clone(), added, pieces, series })
}

pub const E_BUNDLE_IMPORTED: &str = "E_BUNDLE_IMPORTED";

pub fn again_gate(p: &Plan, again: bool) -> Result<(), No> {
    if !p.asks_again() || again {
        return Ok(());
    }
    Err(No::Goods(E_BUNDLE_IMPORTED.into(), format!("this bundle was imported before as {}; pass --reimport true to import it once more", p.imported.join(", "))))
}

pub fn live_of(pieces: &[g1::Row], lead: &str) -> Option<(u64, Vec<u64>)> {
    live_on(pieces, lead, &|r| !r.revoked)
}

pub fn live_on(pieces: &[g1::Row], lead: &str, takes: &dyn Fn(&g1::Row) -> bool) -> Option<(u64, Vec<u64>)> {
    let on: Vec<u64> = pieces.iter().filter(|r| takes(r)).map(|r| r.chain).collect();
    let first = *on.first()?;
    Some((pieces.iter().find(|r| r.id == lead && takes(r)).map_or(first, |r| r.chain), on))
}

#[derive(Clone, Debug)]
pub struct Signed {
    pub draft: usize,
    pub stage: u64,
    pub chain: u64,
    pub id: String,
    pub got: Result<Saved, (String, String)>,
}

pub const E_BUNDLE_PREV_STAGE: &str = "E_BUNDLE_PREV_STAGE";


pub fn groups(data: &str, me: &str, fingerprint: &str) -> Vec<(usize, String)> {
    let mut seen_groups: Vec<String> = Vec::new();
    let mut out: Vec<(usize, String)> = Vec::new();
    let Ok(all) = g1::list(data, me, "") else { return out };
    for (id, i) in imported(data, me, fingerprint) {
        let Ok(pieces) = g1::pieces_in(&all, &id) else { continue };
        let Some(g) = pieces.first().map(|r| r.group.clone()) else { continue };
        if seen_groups.contains(&g) {
            continue;
        }
        seen_groups.push(g);
        out.push((i, g1::lead_of(&pieces, &pieces.iter().map(|r| r.chain).collect::<Vec<_>>()).map(|k| pieces[k].id.clone()).unwrap_or(id)));
    }
    out
}

pub fn sign<'a>(data: &str, me: &str, fingerprint: &str, make: &dyn Fn(u64) -> Ctx<'a>) -> Result<Vec<Signed>, No> {
    let list = groups(data, me, fingerprint);
    if list.is_empty() {
        return Err(No::Goods("E_GOODS_NOTHING".into(), format!("no product came from bundle {fingerprint}")));
    }
    sign_these(data, me, list, make, &|r| !r.revoked)
}

pub fn sign_these<'a>(data: &str, me: &str, mut list: Vec<(usize, String)>, make: &dyn Fn(u64) -> Ctx<'a>, on: &dyn Fn(&g1::Row) -> bool) -> Result<Vec<Signed>, No> {
    let stage_of = |id: &str| g1::load_edit(data, me, id).ok().and_then(|d| d.stage.parse::<u64>().ok()).unwrap_or(0);
    list.sort_by_key(|(_, id)| stage_of(id));
    let mut out: Vec<Signed> = Vec::new();
    let mut broke: Vec<u64> = Vec::new();
    for (i, lead) in list {
        let d = g1::load_edit(data, me, &lead).map_err(goods)?;
        let stage = d.stage.parse::<u64>().unwrap_or(0);
        let pieces = g1::pieces_of(data, me, &lead).map_err(goods)?;
        let Some((from, chains)) = live_on(&pieces, &lead, on) else { continue };
        if stage > 1 && !broke.is_empty() {
            for r in &pieces {
                out.push(Signed { draft: i, stage, chain: r.chain, id: r.id.clone(), got: Err((E_BUNDLE_PREV_STAGE.into(), "the previous installment did not publish".into())) });
            }
            continue;
        }
        let own = g1::own_cands(data, me, &pieces, &lead, &d.cands);
        match g1::save_group(make, Some(&lead), &d, from, &chains, false, &[], &own, Act::PublishDue) {
            Ok((done, _)) => {
                for x in done {
                    let got = x.got.map_err(|e| e.said());
                    if got.is_err() {
                        broke.push(x.chain);
                    }
                    out.push(Signed { draft: i, stage, chain: x.chain, id: x.id.unwrap_or_default(), got });
                }
            }
            Err(e) => {
                broke.push(from);
                for r in &pieces {
                    out.push(Signed { draft: i, stage, chain: r.chain, id: r.id.clone(), got: Err(e.said()) });
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_bundle_imported_before_is_imported_again_only_when_asked() {
        let b = eravon_goods::bundle::Bundle { form: Default::default(), whole: false, fingerprint: "f".repeat(64), from: eravon_goods::bundle::From { name: String::new(), url: String::new() }, chains: vec![1], token: String::new(), candidates: Vec::new(), drafts: Vec::new(), files: Vec::new() };
        let plan = |imported: Vec<String>| super::Plan { bundle: b.clone(), chains: vec![1], skipped: Vec::new(), token_missing: Vec::new(), adding: Vec::new(), having: Vec::new(), imported, board: Default::default() };
        assert!(super::again_gate(&plan(Vec::new()), false).is_ok());
        let e = super::again_gate(&plan(vec!["p1".into()]), false).expect_err("victim: a seller left with two drafts of one bundle from the command line");
        assert_eq!(e.said().0, super::E_BUNDLE_IMPORTED);
        assert!(super::again_gate(&plan(vec!["p1".into()]), true).is_ok());
    }

    #[test]
    fn a_bundle_whose_token_is_known_on_none_of_its_chains_is_refused_and_adds_nothing() {
        let b = eravon_goods::bundle::Bundle { form: Default::default(), whole: false, fingerprint: "f".repeat(64), from: eravon_goods::bundle::From { name: String::new(), url: String::new() }, chains: vec![1, 10], token: "ZZZ".into(), candidates: Vec::new(), drafts: Vec::new(), files: Vec::new() };
        let plan = super::Plan { bundle: b, chains: vec![1, 10], skipped: Vec::new(), token_missing: vec![1, 10], adding: Vec::new(), having: Vec::new(), imported: Vec::new(), board: Default::default() };
        let signer = eravon_goods::sign::Signer::locked();
        let route: eravon_goods::company::Route = Err(("E_X".to_string(), String::new()));
        let make = |chain: u64| eravon_goods::goods::Ctx { data: "", me: "0x00", writer: "t", now: 1, chain, route: route.clone(), registries: &[], signer: &signer, mark: None };
        let e = super::import(&plan, &make, &route, &[], &|| true).expect_err("victim: a seller told a bundle was imported while no product of it was");
        assert_eq!(e.said().0, eravon_goods::bundle::E_BUNDLE_NO_CHAIN);
    }

    #[test]
    fn a_product_taken_off_on_every_chain_has_no_chain_to_publish_on() {
        let row = |id: &str, chain: u64, revoked: bool| eravon_goods::goods::Row { id: id.into(), chain, revoked, ..Default::default() };
        assert_eq!(super::live_of(&[row("a", 1, true), row("b", 10, true)], "a"), None, "victim: a seller whose bundle page crashed on a product revoked on every chain");
        assert_eq!(super::live_of(&[row("a", 1, true), row("b", 10, false)], "a"), Some((10, vec![10])));
        assert_eq!(super::live_of(&[row("a", 1, false), row("b", 10, false)], "a"), Some((1, vec![1, 10])));
    }

    #[test]
    fn one_bound_holds_for_a_bundle_and_a_file_read_from_the_command_line() {
        assert_eq!(eravon_goods::bundle::BUNDLE_MAX, crate::home::FILE_BOUND, "victim: a seller whose bundle the window takes and the command line refuses");
    }
}
