use super::*;

pub(super) fn list(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let ks = eravon_vault::keyset::buyer(&*c.session(f.one("--passcode"))?, &who).map_err(home::down)?;
    let unread = shared::no_nodes(f, c, &who)?;
    let w = if unread { None } else { Some(shared::wire(f, c, Some(&who))?) };
    let chain = w.as_ref().map_or(c.chain, |w| w.chain_id);
    let sweep = match &w {
        Some(w) => {
            let from = f.int_or("--from-block", 0).map_err(|_| Fault::Arg("--from-block 要是整数".into()))?;
            let to = shared::upto(f)?;
            Some(eravon_scan::scan::by_keys(&w.t, &w.table, &w.logic, eravon_scan::scan::Side::Buyer, &ks.keys, from, to, &[])?)
        }
        None => None,
    };
    let on_chain: Vec<String> = sweep.iter().flat_map(|s| s.cases.iter().map(|x| x.case_id.clone())).collect();
    let pack_chain = |owner: &str, r: &eravon_store::record::Record| c.read().ok().and_then(|s| s.part(owner, Box_::Packs, &r.id, "pack.json").ok()).and_then(|b| k3::pack::pack(&b).ok()).map(|p| p.chain_id);
    let mut pending: Vec<Out> = Vec::new();
    for owner in &ks.owners {
        let held = home::or_missing((|| Ok(c.read()?.list(owner, Box_::Packs)?))())?;
        for r in held.iter().filter(|r| r.field("caseId").is_some_and(|c| !on_chain.iter().any(|x| x.eq_ignore_ascii_case(c)))) {
            let on = pack_chain(owner, r);
            if on.is_some_and(|x| x != chain) {
                continue;
            }
            let Out::O(mut m) = r.row() else { continue };
            m.push(("chainId", Out::N(on.unwrap_or(chain))));
            m.sort_by(|a, b| a.0.cmp(b.0));
            pending.push(Out::O(m));
        }
    }
    let cases: Vec<Out> = sweep
        .iter()
        .flat_map(|s| s.cases.iter())
        .map(|x| {
            Out::O(vec![
                ("block", Out::N(x.block)),
                ("caseId", Out::S(x.case_id.clone())),
                ("chainId", Out::N(chain)),
                ("instance", Out::S(x.instance.clone())),
                ("seller", Out::S(x.seller.clone())),
                ("tx", Out::S(x.tx.clone())),
            ])
        })
        .collect();
    let count = cases.len() as u64;
    let mut rows = vec![
        ("agreement", Out::S(sweep.as_ref().map(|s| s.agreement.to_string()).unwrap_or_default())),
        ("chainId", Out::N(chain)),
        ("cases", Out::A(cases)),
        ("count", Out::N(count)),
        ("foreign", Out::N(sweep.as_ref().map_or(0, |s| s.foreign))),
        ("pending", Out::A(pending)),
        ("rows", page_rows(c, f, &who, w.as_ref(), chain)?),
    ];
    match &w {
        Some(w) => rows.extend(w.rows()),
        None => {
            rows.push(("unscanned", shared::no_nodes_said(chain).out()));
            rows.extend(shared::unread_wire());
        }
    }
    Ok(ok(rows))
}

fn page_rows(c: &Ctx, f: &Flags, who: &str, w: Option<&shared::Wire>, chain: u64) -> R<Out> {
    use crate::deskops::buyerpage as bp;
    let done = match f.opt("--tab").as_deref() {
        None => None,
        Some("active") => Some(false),
        Some("done") => Some(true),
        Some(x) => return Err(Fault::Arg(format!("--tab 只有 active 与 done 两种,给的是 {x:?}"))),
    };
    let session = c.session(f.one("--passcode"))?;
    let tokens = eravon_vault::tokens::list(&c.data);
    let shut = |at: String, kind: String, why: String| format!("{at} · {kind} · {why}");
    let page = bp::Page { tokens: &tokens, private_goods: "", company_shut: &shut, company_row: bp::Page::company_row_of, column_holder: bp::column_holder };
    let mut owners = Vec::new();
    let got = match w {
        Some(w) => bp::rows_of(&session, &c.data, who, w, &page, &mut owners),
        None => {
            let said = shared::no_nodes_said(chain);
            bp::rows_unread(&session, &c.data, who, chain, (said.name, said.detail), &page, &mut owners)
        }
    };
    let t = match got {
        Ok(t) => t,
        Err(s) => return Ok(s.out()),
    };
    let (shown, bad) = bp::shown_of(&t.rows, done, f.one("--q").unwrap_or(""), f.one("--from").unwrap_or(""), f.one("--to").unwrap_or(""));
    if let Some(s) = bad {
        return Err(Fault::Arg(format!("{}:{}", s.name, s.detail)));
    }
    let txs = moved(c, who, &owners, chain);
    let list = shown
        .into_iter()
        .map(|r| {
            let owed = matches!(bp::pre_state(r), Some(bp::Pre::AwaitOpen));
            let row = bp::joined(bp::row_out(r, &tokens, bp::read_only), vec![("payment", bp::money_out(&txs, &tokens, r, None)), ("receipt", if owed { bp::receipt_out(r) } else { Out::Null })]);
            bp::beheld(row, &c.data, who, r)
        })
        .collect();
    let mut out = vec![("list", Out::A(list))];
    if let Some(s) = t.unscanned {
        out.push(("unscanned", s.out()));
    }
    Ok(Out::O(out))
}

fn moved(c: &Ctx, who: &str, owners: &[String], chain: u64) -> Vec<crate::deskops::receipts::Tx> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for o in owners.iter().map(String::as_str).chain([who]) {
        if seen.iter().any(|x| x.eq_ignore_ascii_case(o)) {
            continue;
        }
        seen.push(o.to_string());
        out.extend(crate::deskops::receipts::list_on(&c.data, o, Some(chain)).unwrap_or_default());
    }
    out.sort_by(|a, b| b.at.cmp(&a.at));
    out
}

fn back_on_chain(w: &shared::Wire, logic: &str, instance: &str) -> Option<crate::deskops::buyerpage::Back> {
    let hist = eravon_scan::scan::history(&w.t, &w.table, w.chain_id, logic, instance, eravon_chain::read::Deployed::Look, 0, eravon_chain::seam::Upto::Latest).ok()?;
    let m = hist.iter().rev().find(|m| m.name == crate::deskops::buyerpage::REFUNDED)?;
    let ow = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic, registries: &w.registries };
    Some(crate::deskops::buyerpage::Back { at: eravon_orders::detail::chain_time(&ow, m.block).unwrap_or(0), tx: m.tx.clone() })
}

pub(super) fn show(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let w = shared::wire(f, c, Some(&who))?;
    let instance = f.opt("--instance").ok_or_else(|| Fault::Arg("要 --instance".into()))?;
    let (row, unopened, detail, opened, logic) = page_row(c, f, &who, &w, &instance)?;
    let mut rows = if unopened {
        vec![
            ("agreement", Out::Null),
            ("feeQuoted", Out::A(Vec::new())),
            ("history", Out::A(Vec::new())),
            ("row", row),
            ("instance", Out::S(instance)),
            ("status", Out::Null),
        ]
    } else {
        let (st, fq) = a1::chain::status_and_fee(&w.t, &w.table, &instance)?;
        let first = opened.map_or(0, |b| eravon_chain::read::instance_from(&w.table, b));
        let from = f.int_or("--from-block", first).map_err(|_| Fault::Arg("--from-block 要是整数".into()))?;
        let deployed = opened.map_or(eravon_chain::read::Deployed::Look, eravon_chain::read::Deployed::by);
        let hist = eravon_scan::scan::history(&w.t, &w.table, w.chain_id, &logic, &instance, deployed, from, shared::upto(f)?)?;
        vec![
            ("agreement", Out::S(st.agreement.to_string())),
            ("feeQuoted", Out::A(fq.value.iter().map(word_row).collect())),
            (
                "history",
                Out::A(
                    hist.iter()
                        .map(|m| {
                            Out::O(vec![
                                ("block", Out::N(m.block)),
                                ("name", Out::S(m.name.clone())),
                                ("tx", Out::S(m.tx.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("row", row),
            ("instance", Out::S(instance)),
            ("status", status_row(&st.value)),
        ]
    };
    rows.push(("detail", detail.unwrap_or(Out::Null)));
    rows.extend(w.rows());
    Ok(ok(rows))
}

fn paid_out(c: &Ctx, who: &str, w: &shared::Wire, owners: &[String], tokens: &[eravon_store::settings::TokenRow], r: &crate::deskops::buyerpage::BRow) -> Out {
    use crate::deskops::buyerpage as bp;
    let txs = moved(c, who, owners, w.chain_id);
    let empty = !matches!(&r.budget, Some(Ok(b)) if b.have != "0");
    let ask = bp::over_unopened(r) && empty && bp::back_here(&txs, r).is_none_or(|b| b.at == 0);
    let logic = if r.row.logic.is_empty() { &w.logic } else { &r.row.logic };
    let seen = ask.then(|| back_on_chain(w, logic, &r.row.instance)).flatten();
    bp::money_out(&txs, tokens, r, seen)
}

fn page_row(c: &Ctx, f: &Flags, who: &str, w: &shared::Wire, instance: &str) -> R<(Out, bool, Option<Out>, Option<u64>, String)> {
    use crate::deskops::buyerpage as bp;
    let session = c.session(f.one("--passcode"))?;
    let tokens = eravon_vault::tokens::list(&c.data);
    let shut = |at: String, kind: String, why: String| format!("{at} · {kind} · {why}");
    let page = bp::Page { tokens: &tokens, private_goods: "", company_shut: &shut, company_row: bp::Page::company_row_of, column_holder: bp::column_holder };
    let mut owners = Vec::new();
    Ok(match bp::row_one(&session, &c.data, who, w, &page, &mut owners, instance) {
        Ok(t) => t.rows.iter().find(|r| r.row.instance.eq_ignore_ascii_case(instance)).map_or((Out::Null, false, None, None, w.logic.clone()), |r| (bp::row_out(r, &tokens, bp::read_only), r.budget.is_some(), Some(bp::joined(bp::with_messages(bp::detail_out(&c.data, r, w, &owners, bp::fee_line), &c.data, who, r), vec![("payment", paid_out(c, who, w, &owners, &tokens, r)), ("receipt", bp::receipt_out(r))])), eravon_orders::detail::opened_at(&r.row, None), if r.row.logic.is_empty() { w.logic.clone() } else { r.row.logic.clone() })),
        Err(s) => (s.out(), false, None, None, w.logic.clone()),
    })
}

pub fn status_row(v: &[Val]) -> Out {
    use eravon_standard::chain::status_col as c;
    let mut names: [(&str, usize); 16] = [
        ("claimedAt", c::CLAIMED_AT),
        ("deposit", c::DEPOSIT),
        ("disputedAt", c::DISPUTED_AT),
        ("drawBlock", c::DRAW_BLOCK),
        ("lfHeld", c::LF_HELD),
        ("panelHash", c::PANEL_HASH),
        ("panelIndex", c::PANEL_INDEX),
        ("panelSize", c::PANEL_SIZE),
        ("pendingRedraw", c::PENDING_REDRAW),
        ("phase", c::PHASE),
        ("premium", c::PREMIUM),
        ("redrawDeadline", c::REDRAW_DEADLINE),
        ("root", c::ROOT),
        ("router", c::ROUTER),
        ("seats", c::SEATS),
        ("unpaid", c::UNPAID),
    ];
    names.sort_by_key(|(n, _)| *n);
    Out::O(names.iter().map(|(n, i)| (*n, v.get(*i).map(word_row).unwrap_or(Out::S(String::new())))).collect())
}

pub(super) fn word_row(v: &Val) -> Out {
    match v {
        Val::Bool(b) => Out::B(*b),
        Val::B32(w) => Out::S(hex(w)),
        Val::Addr(a) => Out::S(hex(a)),
        Val::Bytes(b) => Out::S(hex(b)),
        Val::Str(x) => Out::S(x.clone()),
        Val::U256(w) => Out::S(k2::u256::U256::from_be(w).to_dec()),
        Val::Arr(xs) | Val::Tuple(xs) => Out::A(xs.iter().map(word_row).collect()),
    }
}
