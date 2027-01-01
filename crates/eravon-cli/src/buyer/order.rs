use super::*;

pub use eravon_buyer::buyer::order::*;

pub(super) struct Linked {
    pub link: Vec<u8>,
    pub listing: Vec<u8>,
    pub at: u64,
    pub s: k3::listing::Listing,
    pub kind: &'static str,
    pub back: bool,
    pub ship: Option<bool>,
    pub follow: Option<crate::deskops::follow::Followed>,
    pub unfollowed: Option<(String, String)>,
    pub unsought: Option<eravon_vault::lang::Key>,
}

pub(super) fn linked(c: &Ctx, f: &Flags) -> R<Linked> {
    followed(c, f, linked_as_given(c, f)?)
}

fn linked_as_given(c: &Ctx, f: &Flags) -> R<Linked> {
    let text = f.opt("--link").ok_or_else(|| Fault::Arg("要 --link".into()))?;
    let (link, kind, back, ship) = match home::read_bounded(&text) {
        Ok(b) => (b, "file", false, None),
        Err(_) => {
            let s = crate::deskops::launch::split(text.trim());
            (k3::transport::decode_link(s.link.as_bytes()).map_err(Fault::from)?.0, "link", s.back.is_some(), s.ship)
        }
    };
    let who = c.who(f.one("--address")).ok();
    let w = shared::wire(f, c, who.as_deref())?;
    let (listing, at) = posted_at(&w, &link)?;
    match k3::link::resolve(&link, &listing).map_err(Fault::from)? {
        k3::link::Resolved::Listing(s) => Ok(Linked { link, listing, at, s: *s, kind, back, ship, follow: None, unfollowed: None, unsought: None }),
        k3::link::Resolved::Settle(_) => Err(Fault::Arg("这条链接指向和解要约,不是清单".into())),
    }
}

pub(super) fn unsought(l: &Linked) -> Option<(&'static str, Out)> {
    l.unsought.map(|k| {
        let (zh, en) = eravon_vault::lang::both(k);
        ("followUnsought", Out::S(crate::out::pick(zh.to_string(), en.to_string())))
    })
}

pub const E_ORDER_REVISED: &str = "E_ORDER_REVISED";

const FIELD_GIVEN: &str = "openedFrom";

fn given_hash(l: &Linked) -> String {
    l.follow.as_ref().map_or(&l.s.terms_hash, |x| &x.from_hash).to_ascii_lowercase()
}

pub(super) fn as_opened(c: &Ctx, who: &str, l: &Linked) -> R<()> {
    let given = given_hash(l);
    let rows = match eravon_vault::store::open_read(&c.data)?.list(who, Box_::Products) {
        Ok(r) => r,
        Err(eravon_store::fault::Fault::Missing(_)) => Vec::new(),
        Err(e) => return Err(e.into()),
    };
    let last = rows.iter().filter(|r| r.kind == Kind::Payload && r.field(FIELD_GIVEN) == Some(given.as_str())).max_by_key(|r| r.updated);
    let seen = last.and_then(|r| r.field("termsHash")).unwrap_or(given.as_str());
    if seen.eq_ignore_ascii_case(&l.s.terms_hash) {
        return Ok(());
    }
    let version = l.follow.as_ref().map(|x| format!("第 {} 版,", x.to_version)).unwrap_or_default();
    Err(Fault::Named { name: E_ORDER_REVISED, why: format!("这条链接现在到的是另一版({version}termsHash {}),与上次打开时的 {seen} 不同;没有签名。请先用 buyer-open 打开看过,再签", l.s.terms_hash) })
}

pub(super) fn unread_first(l: &Linked, e: Fault) -> Fault {
    match &l.unfollowed {
        Some((_, d)) => Fault::Named { name: crate::deskops::follow::E_FOLLOW_UNREAD, why: format!("{d};{}: {}", e.name(), e.detail()) },
        None => e,
    }
}

pub(super) fn back_unfollowed(l: &Linked) -> Option<(&'static str, Out)> {
    l.back.then(|| {
        let (zh, en) = eravon_vault::lang::both(eravon_vault::lang::Key::CliBackUnfollowed);
        ("backNotFollowed", Out::S(crate::out::pick(zh.to_string(), en.to_string())))
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn act_of(w: &shared::Wire, p: &k3::listing::Listing, candidate: u64, buyer: &str, payout: &str, open_by: u64, prev: &str, held: Option<&str>) -> R<(a1::order::Order, Result<eravon_cands::act::Passed, eravon_cands::act::Refused>)> {
    let o = shared::order_of(p.terms_text.as_bytes(), candidate, buyer, payout, open_by, prev)?;
    let w = &w.listed(&p.logic);
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    if let Err(f) = a1::precheck::not_revoked(&w.t, &w.table, &o, &w.logic) {
        super::standing::key_stands(&sw, &o).map_err(|(token, why)| Fault::Down { layer: "P3", token, why })?;
        return Err(f.into());
    }
    if let Some(why) = held {
        return Ok((o, Err(eravon_cands::act::Refused { gate: GATE_SERIES, name: E_SERIES_SAME.to_string(), why: why.to_string() })));
    }
    let got = eravon_watch::act::check(&sw, &o);
    Ok((o, got))
}

pub(super) fn act_row(n: u64, got: &Result<eravon_cands::act::Passed, eravon_cands::act::Refused>) -> Out {
    match got {
        Ok(p) => Out::O(vec![
            ("candidate", Out::N(n)),
            ("deposit", Out::S(p.priced.deposit.to_dec())),
            ("lf", Out::S(p.priced.lf.to_dec())),
            ("ok", Out::B(true)),
            ("premium", Out::S(p.priced.premium.to_dec())),
        ]),
        Err(r) => Out::O(vec![
            ("candidate", Out::N(n)),
            ("depositShort", Out::B(deposit_gate(r))),
            ("gate", Out::S(r.gate.to_string())),
            ("ok", Out::B(false)),
            ("token", Out::S(r.name.clone())),
            ("why", Out::S(r.why.clone())),
        ]),
    }
}

pub(super) fn held_segment(c: &Ctx, who: &str, p: &k3::listing::Listing, part: &str) -> Option<String> {
    let id = seller::record_id(Kind::Payload, None, &p.terms_hash[2..18]);
    let b = c.read().ok()?.part(who, Box_::Products, &id, part).ok()?;
    String::from_utf8(b).ok()
}

pub(super) fn segments(c: &Ctx, who: &str, p: &k3::listing::Listing) -> Vec<(&'static str, String, Option<String>)> {
    let block = &p.terms.block;
    let mut out = Vec::new();
    for (seg, key, part) in [("goods", "goodsHash", eravon_goods::goods::PART_GOODS_TEXT), ("delivery", "deliveryHash", eravon_goods::goods::PART_DELIVERY_TEXT)] {
        if let Some(h) = block.get(key).and_then(eravon_galeed::Value::as_str) {
            let held = held_segment(c, who, p, part).filter(|t| eravon_goods::terms::segment_hash(t).eq_ignore_ascii_case(h));
            out.push((seg, h.to_string(), held));
        }
    }
    out
}

fn followed(c: &Ctx, f: &Flags, l: Linked) -> R<Linked> {
    use crate::deskops::follow as fw;
    use crate::deskops::paypage as pp;
    let Ok(who) = c.who(f.one("--address")) else { return Ok(Linked { unsought: Some(eravon_vault::lang::Key::CliFollowNoBuyer), ..l }) };
    let w = shared::wire(f, c, Some(&who))?;
    let (registries, registry) = match eravon_cands::wire::registries(&w.registries) {
        Ok(r) => (r, Ok(())),
        Err(a) => (Vec::new(), Err((a.name().to_string(), a.detail()))),
    };
    let cw = eravon_cands::wire::Wire { t: w.t.clone(), table: w.table.clone(), registries, now: c.now };
    let chain = pp::PayChain { w: &w, cw: &cw, registry, buyer: &who.to_ascii_lowercase(), now: c.now, data: &c.data };
    let page = |link: &[u8], listing: &[u8]| pp::verify_listing(link, listing, &who, Ok(&chain), &pp::PayHooks::plain(pp::PayWords::default()), &|_| {}).ok();
    let Some(o) = page(&l.link, &l.listing) else { return Ok(Linked { unsought: Some(eravon_vault::lang::Key::CliFollowUnchecked), ..l }) };
    let found = match fw::after(&o, &w, &l.listing, l.at, c.now) {
        Ok(x) => x,
        Err(e) => return Ok(Linked { unfollowed: Some(e), ..l }),
    };
    let mut tried: Vec<(pp::Opened, &fw::Found)> = Vec::new();
    for x in &found {
        let Some(n) = page(&x.link, &x.listing) else { continue };
        let ok = fw::payable(&n, c.now);
        tried.push((n, x));
        if ok {
            break;
        }
    }
    let pages: Vec<pp::Opened> = tried.iter().map(|(n, _)| n.clone()).collect();
    let Some(i) = fw::chosen(&o, &pages, c.now) else { return Ok(l) };
    let x = tried[i].1;
    match k3::link::resolve(&x.link, &x.listing).map_err(Fault::from)? {
        k3::link::Resolved::Listing(s) => Ok(Linked { link: x.link.clone(), listing: x.listing.clone(), at: l.at, s: *s, kind: l.kind, back: l.back, ship: l.ship, follow: Some(x.followed.clone()), unfollowed: None, unsought: None }),
        k3::link::Resolved::Settle(_) => Ok(l),
    }
}

pub(super) fn open(c: &Ctx, f: &Flags) -> R<Out> {
    let l = linked(c, f)?;
    let follow = l.follow.clone();
    let (p, kind) = (&l.s, l.kind);
    let mut pool = Vec::new();
    for g in &p.guilds {
        pool.push(Out::O(vec![
            ("amanahHash", Out::S(g.amanah_hash.clone())),
            ("bookCodeHash", Out::S(hex(&k2::derive::proxy_code_hash(&p.logic)))),
            ("bookChainId", Out::N(p.chain_id)),
            ("guild", Out::S(g.address.clone())),
        ]));
    }
    let (stored, why) = match c.who(f.one("--address")) {
        Err(_) => (String::new(), "这一家还没有买家席的当前钥,故只读不存"),
        Ok(who) => {
            let id = seller::record_id(Kind::Payload, f.opt("--id"), &p.terms_hash[2..18]);
            c.write()?.put(
                &who,
                Kind::Payload,
                &id,
                &[("termsHash".into(), p.terms_hash.clone()), (FIELD_GIVEN.into(), given_hash(&l))],
                &[(eravon_goods::goods::PART_LISTING.into(), l.listing.clone())],
                c.now,
            )?;
            (id, "")
        }
    };
    let mut rows = vec![
        ("chainId", Out::N(p.chain_id)),
        ("stored", Out::S(stored)),
        ("storedWhy", Out::S(why.to_string())),
        ("candidates", Out::N((p.judges.len() + p.guilds.len()) as u64)),
        ("expiry", Out::N(p.order.expiry)),
        ("guilds", Out::A(pool)),
        (
            "judges",
            Out::A(
                p.judges
                    .iter()
                    .map(|j| {
                        Out::O(vec![
                            ("amanahHash", Out::S(j.amanah_hash.clone())),
                            ("judge", Out::S(j.judge.clone())),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("kind", Out::S(kind.to_string())),
        ("logic", Out::S(p.logic.clone())),
        ("amount", Out::S(p.order.amount.to_dec())),
        ("sellerKey", Out::S(p.order.seller_key.clone())),
        ("sellerPayout", Out::S(p.order.seller_payout.clone())),
        ("openWindow", Out::N(p.order.open_window)),
        ("termsHash", Out::S(p.terms_hash.clone())),
        ("token", Out::S(p.token.clone())),
    ];
    let gate = gate_of(c, f, p);
    let mut choosable: Option<Vec<usize>> = None;
    if let Ok(who) = c.who(f.one("--address")) {
        let w = shared::wire(f, c, Some(&who))?;
        let open_by = shared::open_by_at(p.order.expiry, p.order.open_window, c.now)?;
        let total = (p.judges.len() + p.guilds.len()) as u64;
        let mut acts = Vec::new();
        let prev = series_prev(&c.data, &who, &who, p, &live_on(&w, c.now));
        let held = prev.as_ref().err().and_then(series_held);
        let prev = prev.unwrap_or_else(|_| a1::order::NO_PREV.to_string());
        let payout = shared::payout_flag(f, &c.data, &who)?;
        let ctx = std::sync::Arc::new((w.clone(), p.clone(), who.clone(), payout.clone(), prev.clone(), held.clone()));
        for (n, got) in (0..total).zip(eravon_chain::read::side_by_side((0..total).collect(), move |n| act_of(&ctx.0, &ctx.1, n, &ctx.2, &ctx.3, open_by, &ctx.4, ctx.5.as_deref()))) {
            let (_, got) = got.map_err(|e| unread_first(&l, e))?;
            acts.push(act_row(n, &got));
        }
        rows.push(("acts", Out::A(acts)));
        rows.push(("openBy", Out::N(open_by)));
        let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
        rows.push(("standing", super::standing(&sw, &l.listing, p, &who, &super::Money::None).out()));
        let segs = segments(c, &who, p);
        rows.push(("segments", Out::A(segs.iter().map(|(s, h, held)| Out::O(vec![("hash", Out::S(h.clone())), ("held", Out::B(held.is_some())), ("segment", Out::S((*s).to_string()))])).collect())));
        let (page, now_choosable) = page_of(c, &w, &l, &who);
        choosable = Some(now_choosable);
        rows.push(("page", page));
    }
    rows.extend(gate_rows(p, &gate, choosable.as_deref()));
    rows.extend(back_unfollowed(&l));
    rows.extend(unsought(&l));
    if let Some((n, d)) = &l.unfollowed {
        rows.push(("followUnread", Out::O(vec![("detail", Out::S(d.clone())), ("token", Out::S(n.clone()))])));
    }
    if let Some(x) = follow {
        rows.push(("followed", x.out()));
    }
    Ok(ok(rows))
}

fn page_of(c: &Ctx, w: &shared::Wire, l: &Linked, who: &str) -> (Out, Vec<usize>) {
    use crate::deskops::paypage as pp;
    let (registries, registry) = match eravon_cands::wire::registries(&w.registries) {
        Ok(r) => (r, Ok(())),
        Err(a) => (Vec::new(), Err((a.name().to_string(), a.detail()))),
    };
    let cw = eravon_cands::wire::Wire { t: w.t.clone(), table: w.table.clone(), registries, now: c.now };
    let chain = pp::PayChain { w, cw: &cw, registry, buyer: &who.to_ascii_lowercase(), now: c.now, data: &c.data };
    match pp::verify_listing(&l.link, &l.listing, who, Ok(&chain), &pp::PayHooks::plain(pp::PayWords::default()), &|_| {}) {
        Ok(o) => (pp::opened_rows(&o), o.cands.iter().filter(|x| x.choosable).map(|x| x.n).collect()),
        Err(s) => (s.out(), Vec::new()),
    }
}

pub(super) fn choose(c: &Ctx, f: &Flags) -> R<Out> {
    let l = linked(c, f)?;
    let p = &l.s;
    let n = f.int("--candidate").map_err(|_| Fault::Arg("要 --candidate".into()))?;
    let total = (p.judges.len() + p.guilds.len()) as u64;
    let n = pick_candidate(n, total)?;
    must_pass(&gate_of(c, f, p), n).map_err(|e| unread_first(&l, e))?;
    let offer = p.candidate_offer(n as usize);
    let sig = p.candidate_sig(n as usize).to_string();
    Ok(ok(vec![
        ("candidate", Out::N(n)),
        ("offerSig", Out::S(sig)),
        ("quoteHash", Out::S(hex(&offer.quote_hash))),
        ("sellerKey", Out::S(offer.seller_key.clone())),
    ]))
}

pub(super) fn pick_candidate(n: u64, total: u64) -> R<u64> {
    match n < total {
        true => Ok(n),
        false => Err(Fault::Arg(format!("这一份清单上只有 {total} 位候选"))),
    }
}


pub(super) fn pool_seq(c: &Ctx, f: &Flags, p: &k3::listing::Listing, candidate: u64) -> R<Option<u64>> {
    let n = candidate as usize;
    if n.checked_sub(p.judges.len()).and_then(|i| p.guilds.get(i)).is_none() {
        return Ok(None);
    }
    let who = c.who(f.one("--address")).ok();
    let w = shared::wire(f, c, who.as_deref())?;
    pool_seq_on(&w, p, candidate)
}

pub const LINKS_MOST: usize = 3;
pub const E_ORDER_LINKS: &str = "E_ORDER_LINKS";

struct Goods {
    chain: u64,
    seller: String,
    payout: String,
    amount: String,
    text: Option<String>,
}

fn goods_of(c: &Ctx, f: &Flags) -> R<Goods> {
    let l = linked(c, f)?;
    let t = k2::doc::terms(l.s.terms_text.as_bytes()).map_err(Fault::from)?;
    let text = ["goods_md", "goodsHash"].iter().find_map(|k| t.block.get(k).and_then(|v| v.as_str()).map(str::to_string));
    Ok(Goods { chain: l.s.chain_id, seller: t.seller_key.to_ascii_lowercase(), payout: t.seller_payout.to_ascii_lowercase(), amount: t.amount.to_dec(), text })
}

fn one_product(all: &[Goods]) -> Result<(), String> {
    let Some((first, rest)) = all.split_first() else { return Ok(()) };
    if let Some(x) = all.iter().enumerate().find_map(|(i, g)| all[..i].iter().any(|h| h.chain == g.chain).then_some(g.chain)) {
        return Err(format!("two links are on chain {x}: give one link per network"));
    }
    match rest.iter().find(|g| g.seller != first.seller || g.payout != first.payout || g.amount != first.amount || g.text.is_none() || g.text != first.text) {
        Some(g) => Err(format!("the link on chain {} is not the same product from the same seller at the same price", g.chain)),
        None => Ok(()),
    }
}

pub(super) fn order_signs(f: &Flags) -> Result<Out, Misuse> {
    let links: Vec<String> = f.many("--link").iter().flat_map(|x| x.split_whitespace().map(str::to_string).collect::<Vec<_>>()).collect();
    if links.len() < 2 || home::read_bounded(f.one("--link").unwrap_or_default()).is_ok() {
        return super::one(f, order_sign);
    }
    let no = |why: String| Ok(crate::answer::refuse(&Fault::Down { layer: "V2", token: E_ORDER_LINKS.into(), why }));
    if links.len() > LINKS_MOST {
        return no(format!("at most {LINKS_MOST} links in one answer, one per network"));
    }
    if let Some(k) = ["--chain", "--id", "--out-receipt", "--out-pack", "--export-proposal", "--endpoint"].iter().find(|k| f.one(k).is_some()) {
        return no(format!("{k} goes with one link only"));
    }
    let each: Vec<Flags> = links.iter().map(|l| f.clone_with(&[("--link", l)])).collect();
    let goods = std::cell::RefCell::new(Vec::new());
    for x in &each {
        let looked = super::one(x, |c, f| {
            goods.borrow_mut().push(goods_of(c, f)?);
            Ok(ok(Vec::new()))
        })?;
        if !answered(&looked) {
            return Ok(looked);
        }
    }
    if let Err(why) = one_product(&goods.borrow()) {
        return no(why);
    }
    let (mut orders, mut receipts) = (Vec::new(), Vec::new());
    for x in &each {
        let Out::O(m) = super::one(x, order_sign)? else { continue };
        let text = m.iter().find(|(k, _)| *k == "receiptText").and_then(|(_, v)| if let Out::S(s) = v { k3::transport::decode_receipt(s.as_bytes()).ok().map(|(b, _)| b) } else { None });
        let Some(receipt) = text else {
            let mut m = m;
            m.push(("orders", Out::A(orders)));
            return Ok(Out::O(m));
        };
        receipts.push(receipt);
        orders.push(Out::O(m));
    }
    let Some(receipt) = crate::deskops::batch::encode(&receipts) else { return no("the receipts cannot be joined".into()) };
    Ok(ok(vec![("orders", Out::A(orders)), ("receiptText", Out::S(receipt))]))
}

fn answered(o: &Out) -> bool {
    matches!(o, Out::O(m) if m.iter().any(|(k, v)| *k == "ok" && matches!(v, Out::B(true))))
}

pub(super) fn order_sign(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    if let Some(path) = exporting(f) {
        return order_export(c, f, &who, &path);
    }
    let s = c.session(f.one("--passcode"))?;
    let mut current = s.key_for(&who).map_err(home::down)?;
    current.fill(0);
    let l = linked(c, f)?;
    as_opened(c, &who, &l)?;
    let follow = l.follow.clone();
    let p = &l.s;
    let candidate = f.int("--candidate").map_err(|_| Fault::Arg("要 --candidate".into()))?;
    let payout = shared::payout_flag(f, &c.data, &who)?;
    let w = shared::wire(f, c, Some(&who))?.listed(&p.logic);
    let (trade, prev) = signing(&w, &c.data, &who, p, series_prev(&c.data, &who, &who, p, &live_on(&w, c.now)))?;
    let seq = pool_seq(c, f, p, candidate)?;
    let open_by = shared::open_by_given(f, p.order.expiry, p.order.open_window, c.now)?;
    let second = f.opt("--open-by").is_none().then_some(c.now);
    let pick = key_pick(&s, &who, &w, p, candidate as usize, &payout, open_by, second, &prev)?;
    let open_by = pick.open_by;
    super::sign_gate(&w, &l.listing, p, &pick.address, candidate).map_err(|e| unread_first(&l, e))?;
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let o = shared::order_of(p.terms_text.as_bytes(), candidate, &pick.address, &payout, open_by, &prev)?;
    let gate = super::pay_gate(&sw, &o);
    let note = gate.refusal().map(|r| (r.name.clone(), format!("{}:{}", r.gate, r.why), format!("{}:{}", r.name, r.why)));
    let unadded = gate.unadded().to_vec();
    let deposit_short = match (gate.signs(), note) {
        (true, n) => n.map(|(_, _, say)| say),
        (false, Some((token, why, _))) => return Err(unread_first(&l, Fault::Down { layer: "V2", token, why })),
        (false, None) => None,
    };
    if let Some(id) = f.opt("--id") {
        id_free(c, f, &who, &id, &o.derive(w.chain_id, &p.logic)?.instance)?;
    }
    h2::bound::order(&c.data, &who, &payout, w.chain_id).map_err(home::down)?;
    let mut key = signing_key(&s, &who, &pick)?;
    let segs = segments(c, &who, p);
    let attachments: Vec<String> = segs.iter().filter_map(|(_, _, held)| held.clone()).collect();
    let missing: Vec<String> = segs.iter().filter(|(_, _, held)| held.is_none()).map(|(s, _, _)| s.to_string()).collect();
    let signed = sign_order(&SignIn { key: &key, buyer: &pick.address, payout: &payout, link: &l.link, listing: &l.listing, p, candidate, seq, open_by, prev: &prev, trade, attachments: &attachments });
    key.fill(0);
    let _ = std::hint::black_box(&key);
    let sd = signed?;
    let id = f.opt("--id").unwrap_or_else(|| super::case::pack_record_id(c, &who, &sd.case_id, l.s.chain_id));
    let decimals = shared::wire(f, c, Some(&who)).ok().and_then(|w| a1::chain::erc20_decimals(&w.t, &w.table, &p.token));
    let ship = l.ship.map(|wanted| crate::deskops::buyerpage::Ship::at_payment(&c.data, &who, wanted));
    crate::write::free(&[("--out-receipt", sd.receipt.as_slice()), ("--out-pack", sd.pack.as_slice())].iter().filter_map(|(k, b)| f.one(k).map(|p| (p, *b))).collect::<Vec<_>>())?;
    keep_order(&c.write()?, &who, &id, &sd, decimals, c.now, None, ship)?;
    let (receipt_bytes, pack_bytes, case_id, sig) = (sd.receipt.clone(), sd.pack.clone(), sd.case_id.clone(), sd.sig.clone());
    let d_instance = sd.instance.clone();
    let d_digest = sd.order_digest.clone();
    for (k, p2) in [("--out-receipt", &receipt_bytes), ("--out-pack", &pack_bytes)] {
        if let Some(path) = f.one(k) {
            crate::write::land(path, p2)?;
        }
    }
    let mut answer = vec![
        ("budget", Out::S(d_instance.clone())),
        ("caseId", Out::S(case_id)),
        ("depositShort", Out::S(deposit_short.unwrap_or_default())),
        ("id", Out::S(id)),
        ("instance", Out::S(d_instance)),
        ("openBy", Out::N(open_by)),
        ("orderDigest", Out::S(d_digest)),
        ("prev", Out::S(prev)),
        ("receiptText", Out::S(k3::transport::encode_receipt(&receipt_bytes))),
        ("segmentsMissing", strs(&missing)),
        ("sig", Out::S(sig)),
    ];
    if !unadded.is_empty() {
        answer.push(("unadded", Out::A(unadded.into_iter().map(eravon_cands::judge::unadded_out).collect())));
    }
    answer.extend(back_unfollowed(&l));
    answer.extend(unsought(&l));
    answer.extend(ship.map(|x| ("ship", crate::deskops::buyerpage::ship_out(&c.data, &who, x))));
    if let Some(x) = follow {
        answer.push(("followed", x.out()));
    }
    Ok(ok(answer))
}

pub fn signing_key(s: &h2::session::Session, me: &str, pick: &Pick) -> R<[u8; 32]> {
    if pick.stuck {
        return Err(Fault::Down { layer: "P3", token: "E_P3_OPEN_BY_PINNED".into(), why: "这一单的预算地址已被占用,且要约到期时间定死了 openBy:请卖家另出一版".into() });
    }
    s.key_for(me).map_err(home::down)
}

pub fn new_order_held(c: &Ctx, f: &Flags, w: &shared::Wire, who: &str) -> R<seller::Held> {
    let h = seller::held(c, f, w, who)?;
    let (_, p, _) = super::standing::listing_of_pack(&h.pack)?;
    order_payable(w, &c.data, who, &p, &h.o.derive(h.chain, &h.logic)?.instance, &h.o.prev)?;
    Ok(h)
}

pub fn keep_order(s: &eravon_vault::store::Store, owner: &str, id: &str, sd: &Signed, decimals: Option<u64>, now: u64, back: Option<&str>, ship: Option<crate::deskops::buyerpage::Ship>) -> R<()> {
    let mut fields = vec![("caseId".to_string(), sd.case_id.clone()), ("instance".to_string(), sd.instance.clone())];
    if let Some(d) = decimals {
        fields.push((eravon_watch::units::FIELD.to_string(), d.to_string()));
    }
    let mut parts = vec![("pack.json".to_string(), sd.pack.clone()), ("receipt.json".to_string(), sd.receipt.clone())];
    if let Some(b) = back.filter(|b| !b.is_empty()) {
        parts.push((crate::deskops::buyerpage::BACK_PAGE_PART.to_string(), b.as_bytes().to_vec()));
    }
    parts.extend(ship.map(|x| x.part()));
    s.put(owner, Kind::OrderFile, id, &fields, &parts, now)?;
    Ok(())
}

pub(super) fn pay(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let to = f.opt("--to").ok_or_else(|| Fault::Arg("要 --to(预算地址)".into()))?;
    let token = f.opt("--token").ok_or_else(|| Fault::Arg("要 --token".into()))?;
    let amount = shared::amount_flag(f, "--amount", "--amount-text", || shared::decimals_for(&c.data, c.chain, shared::wire(f, c, Some(&who)).ok().as_ref(), &token))?
        .ok_or_else(|| Fault::Arg("要 --amount 或 --amount-text".into()))?;
    if let Some(path) = exporting(f) {
        let word = k2::u256::U256::from_dec(&amount).ok_or_else(|| Fault::Arg(format!("--amount 要是十进制整数:{amount}")))?;
        return company_export(c, f, &who, &path, |w, co| {
            order_check(c, f, w, &who, &to, &|| false)?;
            let (pc, abi) = a1::proposal::wallet_pay(&co.views.wallet, &token, &to, &word.to_be())?;
            Ok(crate::company::Export { verb: "pay", calls: vec![pc], originals: vec![abi], items: Vec::new(), face: Vec::new(), deal: crate::company::Deal::None })
        });
    }
    let w = shared::wire(f, c, Some(&who))?;
    let call = erc20_transfer(&token, &to, &amount)?;
    order_check(c, f, &w, &who, &to, &|| c.key(&who, None).and_then(|k| crate::send::resumes(&k, w.chain_id, &who, &call, "0")).unwrap_or(false))?;
    let have = a1::chain::erc20_balance(&w.t, &w.table, &token, &who)?;
    let balance = k2::u256::U256::from_be(&have.value).to_dec();
    let d = if shared::units_asked(f) { shared::decimals_for(&c.data, c.chain, Some(&w), &token) } else { None };
    let mut rows = shared::units_rows(f, "amount", &amount, d);
    rows.extend(shared::units_rows(f, "balance", &balance, d));
    let at = to.to_ascii_lowercase();
    let about = crate::deskops::underway::About { owner: who.to_ascii_lowercase(), kind: PAY_KIND.into(), order: at.clone(), token: token.to_ascii_lowercase(), amount: amount.clone(), payee: at, once: false };
    rows.extend(vec![("balance", Out::S(balance)), ("amount", Out::S(amount)), ("to", Out::S(to)), ("token", Out::S(token))]);
    rows.extend(shared::deliver_rows_about(c, f, &w, &who, &call, "0", Some(about))?);
    rows.extend(w.rows());
    Ok(ok(rows))
}

pub const E_ORDER_LATE: &str = "E_ORDER_LATE";
pub const E_ORDER_ID_HELD: &str = "E_ORDER_ID_HELD";

pub(super) fn id_taken(held: Option<&str>, new: &str, stands: impl FnOnce() -> Option<String>) -> Option<String> {
    held.filter(|old| !old.eq_ignore_ascii_case(new)).and_then(|_| stands())
}

fn id_free(c: &Ctx, f: &Flags, who: &str, id: &str, new: &str) -> R<()> {
    let s = c.read()?;
    let Ok(rec) = s.get(who, Box_::Packs, id) else { return Ok(()) };
    let old = rec.field("instance").unwrap_or_default().to_string();
    let why = id_taken(Some(&old).filter(|x| !x.is_empty()).map(String::as_str), new, || {
        let Some(pk) = s.part(who, Box_::Packs, id, "pack.json").ok().and_then(|b| k3::pack::pack(&b).ok()) else { return Some("读不成".into()) };
        let w = match shared::wire_on(f, c, Some(who), pk.chain_id) {
            Ok(w) => w,
            Err(e) => return Some(format!("读不到付没付款({})", e.name())),
        };
        let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
        match super::budget_at(&sw, &old, &pk.listing.token, a1::chain::CaseOf::Text(&pk.case_id), &ANY) {
            Ok(eravon_watch::poll::Budget::Opened(_)) => return Some("已开案".into()),
            Ok(eravon_watch::poll::Budget::Holds(_)) => return Some("已收到付款".into()),
            Ok(eravon_watch::poll::Budget::Lacks { .. }) => {}
            Err(Fault::Down { token, .. }) => return Some(format!("读不到付没付款({token})")),
            Err(e) => return Some(format!("读不到付没付款({})", e.name())),
        }
        match eravon_chain::sending::in_flight(&w.t, &w.table, who) {
            Ok(false) => None,
            Ok(true) => Some("本席有交易在途,可能是它的付款".into()),
            Err(e) => Some(format!("读不到付没付款({})", e.name())),
        }
    });
    why.map_or(Ok(()), |w| Err(Fault::Down { layer: "desk", token: E_ORDER_ID_HELD.into(), why: format!("--id {id} 已是另一张单 {old} 的号,那张单{w};换一个 --id,什么都没有签") }))
}

fn order_at(c: &Ctx, who: &str, instance: &str) -> R<Option<String>> {
    let s = c.read()?;
    let owners = eravon_vault::store::archive_of(&c.data, who).unwrap_or_else(|_| vec![who.to_string()]);
    Ok(owners.iter().find_map(|me| s.list(me, Box_::Packs).ok()?.into_iter().find(|r| r.kind == Kind::OrderFile && r.field("instance").is_some_and(|i| i.eq_ignore_ascii_case(instance))).map(|r| r.id)))
}

fn order_check(c: &Ctx, f: &Flags, w: &shared::Wire, who: &str, to: &str, resumes: &dyn Fn() -> bool) -> R<()> {
    let Some(id) = f.opt("--id").or(order_at(c, who, to)?) else { return Ok(()) };
    let h = seller::held_of(c, w, who, &id)?;
    if h.chain != w.chain_id {
        return Err(Fault::Down { layer: "desk", token: shared::E_CHAIN_PICK.into(), why: format!("这一单在链 {},这一趟站在链 {};用 --chain 指那一条", h.chain, w.chain_id) });
    }
    let w = &w.listed(&h.logic);
    let (listing, p, n) = super::standing::listing_of_pack(&h.pack)?;
    let (_, instance, _) = shared::derive_rows(&h.o, w.chain_id, &w.logic)?;
    order_payable(w, &c.data, who, &p, &instance, &h.o.prev)?;
    if let Some(until) = eravon_watch::poll::open_passed(&h.o, c.now) {
        return Err(Fault::Down { layer: "P3", token: E_ORDER_LATE.into(), why: format!("这张单的开案期限 {until} 已过,付了也开不了案;没有付款") });
    }
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    if super::standing::may_have_paid(&c.data, who, w.chain_id, &instance) && !resumes() {
        super::standing::not_yet_paid(&sw, &h.o)?;
    }
    super::stands(&sw, &listing, &p, &h.o.buyer_key, n, &super::Money::Held)?;
    super::standing::must_pay(&sw, &h.o)?;
    if !instance.eq_ignore_ascii_case(to) {
        return Err(Fault::Arg(format!("--to 不是这张订单的预算地址 {instance}")));
    }
    Ok(())
}

pub(super) fn erc20_transfer(token: &str, to: &str, amount_dec: &str) -> R<a1::call::Call> {
    let word = k2::u256::U256::from_dec(amount_dec)
        .ok_or_else(|| Fault::Arg(format!("--amount 要是十进制整数:{amount_dec}")))?;
    Ok(a1::call::erc20_transfer(token, to, &word.to_be())?)
}

pub(super) fn deploy(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    if let Some(path) = super::company::exporting(f) {
        return super::company::company_export(c, f, &who, &path, |w, co| {
            let h = new_order_held(c, f, w, &who)?;
            let (p, seller) = super::company::open_plan(w, &h.logic, &h.o, &h.sig_seller, h.guild.is_some(), c.now, &co.address)?;
            let mut e = crate::company::Export::of(p);
            e.deal = crate::company::Deal::Unopened(seller);
            Ok(e)
        });
    }
    if let Ok(Some(key)) = receipt_buyer(c, f, &who) {
        if !key.eq_ignore_ascii_case(&who) {
            return Err(Fault::Down { layer: "buyer", token: super::company::E_COMPANY_PROPOSES.into(), why: format!("这一单的 buyerKey 是 {key},不是本席钥:由它开案(公司以 --export-proposal 导出提案)") });
        }
    }
    seller::deploy(c, f)
}

fn receipt_buyer(c: &Ctx, f: &Flags, who: &str) -> R<Option<String>> {
    let Some(id) = f.opt("--id") else { return Ok(None) };
    let Ok(b) = c.read()?.part(who, Box_::Packs, &id, "pack.json") else { return Ok(None) };
    Ok(k3::pack::pack(&b).ok().map(|pk| pk.receipt.buyer_key))
}

pub const E_RECEIPT_NO_TERMS: &str = "E_RECEIPT_NO_TERMS";

fn of_receipt(c: &Ctx, f: &Flags, who: &str, receipt: &str, w: shared::Wire) -> R<(Vec<u8>, shared::Wire)> {
    let down = |s: crate::deskops::said::Said| Fault::Down { layer: "A3", token: s.name, why: s.detail };
    let mut on = vec![w];
    for chain in c.trade.iter().filter(|x| c.asked.is_none() && **x != on[0].chain_id).copied().collect::<Vec<_>>() {
        on.push(shared::wire_on(f, c, Some(who), chain)?);
    }
    for w in on {
        if let Some(pack) = eravon_buyer::agent::rebuilt(&w, receipt.trim().as_bytes()).map_err(down)? {
            return Ok((pack, w));
        }
    }
    Err(Fault::Down { layer: "A3", token: E_RECEIPT_NO_TERMS.into(), why: "这份回执指的商品条款,这几条链上都没有找到".into() })
}

pub fn keep_pack(s: &eravon_vault::store::Store, who: &str, bytes: &[u8], now: u64) -> R<Option<String>> {
    let pk = k3::pack::pack(bytes).map_err(Fault::from)?;
    let have = s.list(who, Box_::Packs).map_err(Fault::from)?.iter().any(|r| r.kind == Kind::OrderFile && r.field("instance").is_some_and(|i| i.eq_ignore_ascii_case(&pk.instance)));
    if have {
        return Ok(None);
    }
    let id = pk.case_id.get(2..18).unwrap_or(&pk.case_id).to_string();
    s.put(who, Kind::OrderFile, &id, &[("caseId".into(), pk.case_id.clone()), ("instance".into(), pk.instance.clone())], &[("pack.json".into(), bytes.to_vec())], now).map_err(Fault::from)?;
    Ok(Some(pk.instance))
}

pub(super) fn rebuild_tx(f: &Flags) -> Option<String> {
    f.opt("--tx")
}


pub(super) fn import(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let w = shared::wire(f, c, Some(&who))?;
    let (bytes, w) = match (f.opt("--pack"), f.opt("--receipt")) {
        (Some(text), None) => (home::read_bounded(&text)?, w),
        (None, Some(receipt)) => of_receipt(c, f, &who, &receipt, w)?,
        _ => return Err(Fault::Arg("--pack 与 --receipt 给一个".into())),
    };
    let pk = k3::pack::pack(&bytes).map_err(Fault::from)?;
    let mut rebuilt = Vec::new();
    if let Some(tx) = rebuild_tx(f) {
        rebuilt = match eravon_scan::scan::rebuild(&w.t, &w.table, &tx, w.chain_id, &w.logic, &pk.case_id).map_err(Fault::from)? {
            eravon_scan::scan::Rebuild::Done(r) => vec![
                ("amount", Out::S(r.amount.clone())),
                ("buyer", Out::S(r.buyer.clone())),
                ("caseId", Out::S(r.case_id.clone())),
                ("members", Out::N(r.members as u64)),
                ("path", Out::S(r.path.to_string())),
                ("seller", Out::S(r.seller.clone())),
                ("termsHash", Out::S(r.terms_hash.clone())),
                ("token", Out::S(r.token.clone())),
            ],
            eravon_scan::scan::Rebuild::Untraced => vec![
                ("state", Out::S("untraced".into())),
                ("why", Out::S(eravon_scan::scan::SAY_UNTRACED.into())),
            ],
        };
    }
    let id = f.opt("--id").unwrap_or_else(|| super::case::pack_record_id(c, &who, &pk.case_id, pk.chain_id));
    id_free(c, f, &who, &id, &pk.instance)?;
    c.write()?
        .put(
            &who,
            Kind::OrderFile,
            &id,
            &[("caseId".into(), pk.case_id.clone()), ("instance".into(), pk.instance.clone())],
            &[("pack.json".into(), bytes.clone())],
            c.now,
        )
        .map_err(Fault::from)?;
    let mut rows = vec![
        ("caseId", Out::S(pk.case_id.clone())),
        ("id", Out::S(id)),
        ("instance", Out::S(pk.instance.clone())),
        ("rebuilt", if rebuilt.is_empty() { Out::B(false) } else { Out::O(rebuilt) }),
    ];
    rows.extend(w.rows());
    Ok(ok(rows))
}

#[cfg(test)]
mod deposit_tests {
    #[test]
    fn the_three_deposit_gates_are_the_sellers_deposit_short() {
        use eravon_standard::precheck as p;
        for g in [p::GATE_BOND, p::GATE_FUNDS, p::GATE_ALLOWANCE] {
            assert!(super::deposit_short_gate(g), "{g}");
        }
        assert!(!super::deposit_short_gate(p::GATE_WINDOW));
    }

    #[test]
    fn the_deposit_gates_are_read_off_the_refusal_the_open_gives_whichever_its_form() {
        use eravon_standard::precheck as p;
        let at = |gate: &'static str| crate::seller::act_refused(eravon_cands::act::Refused { gate, name: "E_A1_PRECHECK".into(), why: "9.25 TST on hand, 300 TST wanted".into() });
        for g in [p::GATE_BOND, p::GATE_FUNDS, p::GATE_ALLOWANCE] {
            assert_eq!(super::deposit_short_of(&at(g)), Some(format!("{g}:9.25 TST on hand, 300 TST wanted")), "{g}");
            assert_eq!(super::deposit_short_of(&crate::fault::Fault::Precheck { gate: g.into(), why: "short".into() }), Some(format!("{g}:short")), "{g}");
        }
        for g in [p::GATE_WINDOW, p::GATE_SIG] {
            assert_eq!(super::deposit_short_of(&at(g)), None, "{g}");
        }
        let opened = crate::fault::Fault::Down { layer: "S4", token: crate::seller::E_OPEN_OPENED.into(), why: "0xab 的案已开(阶段 1),不必再开".into() };
        assert_eq!(super::deposit_short_of(&opened), None);
    }
}
