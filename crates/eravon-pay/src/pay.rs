use eravon_link as k3;
use eravon_standard as a1;
use eravon_terms as k2;

use crate::check::{self, Chain};
use crate::fault::{Fault, R};

pub struct PayIn<'a> {
    pub c: &'a Chain,
    pub s: &'a eravon_vault::session::Session,
    pub link: &'a [u8],
    pub listing: &'a [u8],
    pub p: &'a k3::listing::Listing,
    pub candidate: usize,
    pub payout: &'a str,
    pub writer: &'a str,
    pub attachments: &'a [String],
    pub stop: &'a dyn Fn() -> bool,
    pub at: &'a dyn Fn(u8),
    pub taken: Option<&'a Taken>,
}

#[derive(Clone, Debug)]
pub struct Taken {
    pub candidate: usize,
    pub payout: String,
    pub buyer_key: String,
    pub bumped: bool,
    pub open_by: u64,
    pub prev: String,
    pub signed: eravon_cli::buyer::Signed,
    pub sent: String,
}

#[derive(Clone, Debug)]
pub enum Stop {
    Short { address: String, gap: String, decimals: Option<u64> },
    FeeShort(Fault),
    Stale(Fault),
    Revoked(Fault),
    DepositShort(Fault),
    AwaitSeller { pay_tx: String },
    AwaitStage { pay_tx: String, prev: String },
    Opened { pay_tx: String, open_tx: String },
    Locked { pay_tx: String, funded: bool },
    OpenMissed { pay_tx: String, fault: Fault },
    Unsure(Fault),
}

#[derive(Clone, Debug)]
pub struct Paid {
    pub buyer_key: String,
    pub bumped: bool,
    pub instance: String,
    pub case_id: String,
    pub sig: String,
    pub id: String,
    pub stop: Stop,
}

pub fn pay(i: &PayIn<'_>, took: &mut Option<Taken>) -> R<Paid> {
    crate::mark::mark(crate::mark::FEATURE);
    (i.at)(0);
    let (c, p) = (i.c, i.p);
    let n = i.candidate;
    let me = c.buyer.clone();
    let terms = p.terms_text.as_bytes();
    let again = again_of(i.taken, n, i.payout);
    let mut fresh: Option<eravon_cli::buyer::Pick> = None;
    let (buyer_key, bumped, open_by, prev) = match again {
        Some(t) => (t.buyer_key.clone(), t.bumped, t.open_by, t.prev.clone()),
        None => {
            let open_by = eravon_cli::shared::open_by_at(p.order.expiry, p.order.open_window, c.now)?;
            let prev = eravon_cli::buyer::series_prev(i.s.data(), &me, &me, p, &eravon_cli::buyer::live_on(&c.w, c.now))?;
            let pick = eravon_cli::buyer::key_pick(i.s, &me, &c.w, p, n, i.payout, open_by, Some(c.now), &prev)?;
            eravon_cli::buyer::sign_gate(&c.w, i.listing, p, &pick.address, n as u64)?;
            let got = (pick.address.clone(), pick.bumped, pick.open_by, prev);
            fresh = Some(pick);
            got
        }
    };
    if let Some(t) = again.filter(|_| c.now >= open_by) {
        *took = Some(t.clone());
        let id = t.signed.case_id[2..18].to_string();
        let late = Fault::from(eravon_cli::fault::Fault::State(format!("这张单({id})的开案期限 {open_by} 已过,不再续做")));
        let at = k2::u256::U256::from_be(&a1::chain::erc20_balance(&c.w.t, &c.w.table, &p.token, &t.signed.instance)?.value);
        if at.is_zero() {
            return Err(late);
        }
        let s = &t.signed;
        return Ok(Paid { buyer_key, bumped, instance: s.instance.clone(), case_id: s.case_id.clone(), sig: s.sig.clone(), id, stop: Stop::OpenMissed { pay_tx: String::new(), fault: late } });
    }
    let o = eravon_cli::shared::order_of(terms, n as u64, &buyer_key, i.payout, open_by, &prev)?;
    let sw = eravon_watch::Wire { t: &c.w.t, table: &c.w.table, chain_id: c.w.chain_id, logic: &c.w.logic, registries: &c.w.registries };
    let gate = eravon_cli::buyer::pay_gate(&sw, &o);
    let unsigned = |stop: Stop| -> R<Paid> {
        let d = o.derive(c.w.chain_id, &p.logic)?;
        Ok(Paid { buyer_key: buyer_key.clone(), bumped, instance: d.instance.clone(), case_id: eravon_cli::answer::hex(&d.salt), sig: String::new(), id: String::new(), stop })
    };
    match &gate {
        eravon_cli::buyer::Gate::Revoked(r) => return unsigned(Stop::Revoked(Fault::new(r.name.clone(), r.why.clone()))),
        eravon_cli::buyer::Gate::Stale(r) => return unsigned(Stop::Stale(Fault::new(r.name.clone(), r.why.clone()))),
        eravon_cli::buyer::Gate::Refused(r) => return Err(Fault::new(r.name.clone(), format!("{}:{}", r.gate, r.why))),
        _ => {}
    }
    let mut ahead: Option<(k2::u256::U256, check::Balance)> = None;
    let mut pinned = Pinned::default();
    if fresh.is_some() {
        let d = o.derive(c.w.chain_id, &p.logic)?;
        let (owe, bal) = owed(c, p, &d.instance)?;
        if let Some(g) = check::gap(&owe, &bal.have) {
            return unsigned(Stop::Short { address: me, gap: g.to_dec(), decimals: bal.decimals });
        }
        let opens = p.order.buyer_may_open && !matches!(gate, eravon_cli::buyer::Gate::AwaitStage(..) | eravon_cli::buyer::Gate::DepositShort(..));
        if !owe.is_zero() || opens {
            use eravon_cli::send::Leg;
            let transfer = (!owe.is_zero()).then(|| a1::call::erc20_transfer(&p.token, &d.instance, &owe.to_be())).transpose()?;
            let bare = opens && eravon_chain::read::code(&c.w.t, &c.w.table, &d.instance, eravon_chain::seam::TAG_LATEST)?.0.is_empty();
            let deploy_call = bare.then(|| a1::call::deploy_instance(&d.salt, &p.logic)).transpose()?;
            let init = a1::call::Call { to: d.instance.clone(), data: a1::sol::INIT.selector().to_vec() };
            let mut legs: Vec<Leg<'_>> = transfer.iter().map(Leg::Call).collect();
            legs.extend(deploy_call.iter().map(Leg::Call));
            if opens {
                legs.push(Leg::Capped(&init, eravon_literals::constants::OPEN_GAS));
            }
            let plan = eravon_cli::send::plan(&c.w, &me, &legs, &eravon_cli::send::Opts::default()).map_err(Fault::from)?;
            pinned = Pinned::of(&plan, transfer.is_some(), deploy_call.is_some(), opens);
            if let Err(f) = fees_afford(c, &plan) {
                let f: Fault = f.into();
                if eravon_cli::send::fee_gap(&f.detail).is_none() {
                    return Err(f);
                }
                return unsigned(Stop::FeeShort(f));
            }
        }
        ahead = Some((owe, bal));
    }
    let sd = match (again, &fresh) {
        (Some(t), _) => t.signed.clone(),
        (None, Some(pick)) => {
            let mut key = eravon_cli::buyer::signing_key(i.s, &me, pick)?;
            let seq = eravon_cli::buyer::pool_seq_on(&c.w, p, n as u64)?;
            let signed = eravon_cli::buyer::sign_order(&eravon_cli::buyer::SignIn {
                key: &key,
                buyer: &buyer_key,
                payout: i.payout,
                link: i.link,
                listing: i.listing,
                p,
                candidate: n as u64,
                seq,
                open_by,
                prev: &prev,
                attachments: i.attachments,
            });
            for b in key.iter_mut() {
                *b = 0;
            }
            let _ = std::hint::black_box(&key);
            let sd = signed?;
            let decimals = a1::chain::erc20_decimals(&c.w.t, &c.w.table, &p.token);
            let store = eravon_vault::store::open_write(i.s.data(), i.writer, c.now)?;
            eravon_cli::buyer::keep_order(&store, &me, &sd.case_id[2..18], &sd, decimals, c.now)?;
            drop(store);
            sd
        }
        (None, None) => return Err(Fault::new(UNCONFIRMED, "付款页没有可续做的订单")),
    };
    (i.at)(1);
    let id = sd.case_id[2..18].to_string();
    *took = Some(Taken {
        candidate: n,
        payout: i.payout.to_ascii_lowercase(),
        buyer_key: buyer_key.clone(),
        bumped,
        open_by,
        prev: prev.clone(),
        signed: sd.clone(),
        sent: again.map(|t| t.sent.clone()).unwrap_or_default(),
    });
    let paid = |stop: Stop| Paid {
        buyer_key: buyer_key.clone(),
        bumped,
        instance: sd.instance.clone(),
        case_id: sd.case_id.clone(),
        sig: sd.sig.clone(),
        id: id.clone(),
        stop,
    };
    let case = eravon_cli::buyer::case_at(&sw, &sd.instance)?;
    if let eravon_cli::buyer::Case::Live(_) = case {
        return Ok(paid(Stop::Opened { pay_tx: String::new(), open_tx: String::new() }));
    }
    if let Some(f) = eravon_cli::buyer::paid_already(&case) {
        return Err(f.into());
    }
    let waits = match gate {
        eravon_cli::buyer::Gate::DepositShort(r, _) => return Ok(paid(Stop::DepositShort(Fault::new(r.name, r.why)))),
        eravon_cli::buyer::Gate::AwaitStage(..) => true,
        _ => false,
    };
    let (owe, bal) = match ahead {
        Some(x) => x,
        None => owed(c, p, &sd.instance)?,
    };
    let sent = took.as_ref().map(|t| t.sent.clone()).unwrap_or_default();
    if !owe.is_zero() && !sent.is_empty() {
        match eravon_chain::sending::receipt(&c.w.t, &c.w.table, &sent) {
            Ok(None) => return Ok(paid(Stop::Unsure(Fault::new(UNCONFIRMED, format!("{sent} 还在路上,等它落定;不发第二笔"))))),
            Ok(Some(_)) => {}
            Err(f) => return Ok(paid(Stop::Unsure(f.into()))),
        }
    }
    if let Some(g) = check::gap(&owe, &bal.have) {
        return Ok(paid(Stop::Short { address: me, gap: g.to_dec(), decimals: bal.decimals }));
    }
    if (i.stop)() {
        return Ok(paid(Stop::Locked { pay_tx: String::new(), funded: owe.is_zero() }));
    }
    let pay_note = |tx: &str| if tx.is_empty() { "已足额转入".to_string() } else { tx.to_string() };
    (i.at)(2);
    let pay_tx = if owe.is_zero() {
        String::new()
    } else {
        let transfer = a1::call::erc20_transfer(&p.token, &sd.instance, &owe.to_be())?;
        let head = c.w.table.list.iter().filter_map(|n| eravon_chain::action::head_of(n)).max();
        let r = send(i, &me, &transfer, &eravon_wallet::tx::Tag::moving(eravon_wallet::tx::Kind::Pay, &sd.instance, &p.token, &owe.to_dec()), &pinned.transfer);
        if let Some(t) = took.as_mut() {
            t.sent = match &r {
                Err(f) if f.token == UNCONFIRMED => sent_hash(&f.detail),
                _ => String::new(),
            };
        }
        match r {
            Ok(tx) => tx,
            Err(f) if eravon_cli::send::fee_gap(&f.detail).is_some() => return Ok(paid(Stop::FeeShort(f))),
            Err(f) => match landed_after(c, p, &sd.instance, &f, head) {
                Landed::Yes => String::new(),
                Landed::No => return Err(f),
                Landed::Maybe => return Ok(paid(Stop::Unsure(f))),
            },
        }
    };
    if waits {
        return Ok(paid(Stop::AwaitStage { pay_tx, prev }));
    }
    if !p.order.buyer_may_open {
        return Ok(paid(Stop::AwaitSeller { pay_tx }));
    }
    if (i.stop)() {
        return Ok(paid(Stop::Locked { pay_tx, funded: true }));
    }
    (i.at)(3);
    let open_tx = match deploy(i, &buyer_key, &sd.sig, open_by, &prev, &pinned) {
        Ok(tx) => tx,
        Err(f) if f.token == eravon_cli::seller::E_OPEN_OPENED => String::new(),
        Err(f) => {
            let fault = Fault::new(f.token, format!("已转账到 {}({}),开案那一笔没发:{}", sd.instance, pay_note(&pay_tx), f.detail));
            return Ok(paid(Stop::OpenMissed { pay_tx, fault }));
        }
    };
    Ok(paid(Stop::Opened { pay_tx, open_tx }))
}

const UNCONFIRMED: &str = "E_V_UNCONFIRMED";

pub const E_CANDIDATE: &str = "E_P3_QUOTE";

pub fn taken_of(pk: &k3::pack::Pack, bytes: &[u8]) -> R<Taken> {
    let rc = &pk.receipt;
    let candidate = usize::try_from(rc.candidate).map_err(|_| Fault::new(E_CANDIDATE, "订单档的候选号读不成"))?;
    let sig = eravon_watch::poll::sig_bytes(&rc.sig).map_err(|(n, d)| Fault::new(&n, d))?;
    let signed = eravon_cli::buyer::Signed { instance: pk.instance.clone(), case_id: pk.case_id.clone(), order_digest: String::new(), sig: eravon_cli::answer::hex(&sig), receipt: rc.bytes.clone(), pack: bytes.to_vec() };
    Ok(Taken { candidate, payout: rc.buyer_payout.to_ascii_lowercase(), buyer_key: rc.buyer_key.to_ascii_lowercase(), bumped: false, open_by: rc.open_by, prev: rc.prev.clone(), signed, sent: String::new() })
}

struct Offer<'a> {
    terms: &'a str,
    chain: u64,
    seller: &'a str,
    buyer: &'a str,
}

fn same_hex(a: &str, b: &str) -> bool {
    a.trim_start_matches("0x").eq_ignore_ascii_case(b.trim_start_matches("0x"))
}

fn still_mine(have: &Offer, want: &Offer, open_by: u64, now: u64) -> bool {
    same_hex(have.terms, want.terms) && have.chain == want.chain && same_hex(have.seller, want.seller) && same_hex(have.buyer, want.buyer) && open_by > now
}

pub fn held(c: &Chain, p: &k3::listing::Listing) -> R<Option<Taken>> {
    let s = eravon_vault::store::open_read(&c.data)?;
    let want = Offer { terms: &p.terms_hash, chain: p.chain_id, seller: &p.order.seller_key, buyer: &c.buyer };
    let mut found: Vec<Taken> = Vec::new();
    for owner in eravon_vault::store::archive_of(&c.data, &c.buyer)? {
        let rows = match s.list(&owner, eravon_store::seam::Box_::Packs) {
            Ok(r) => r,
            Err(eravon_store::fault::Fault::Missing(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        for r in rows.into_iter().filter(|r| r.kind == eravon_store::record::Kind::OrderFile) {
            let unread = |name: &str, detail: String| Fault::new(name, format!("{} · {detail}", r.id));
            let b = s.part(&owner, eravon_store::seam::Box_::Packs, &r.id, "pack.json").map_err(|e| unread(e.name(), e.detail()))?;
            let pk = k3::pack::pack(&b).map_err(|e| unread(e.token.name(), format!("{e:?}")))?;
            let t = taken_of(&pk, &b).map_err(|e| unread(e.name(), e.detail()))?;
            let have = Offer { terms: &pk.receipt.terms_hash, chain: pk.listing.chain_id, seller: &pk.listing.order.seller_key, buyer: &t.buyer_key };
            if t.signed.sig.len() > 2 && still_mine(&have, &want, t.open_by, c.now) {
                found.push(t);
            }
        }
    }
    found.sort_by(|a, b| b.open_by.cmp(&a.open_by));
    let sw = eravon_watch::Wire { t: &c.w.t, table: &c.w.table, chain_id: c.w.chain_id, logic: &c.w.logic, registries: &c.w.registries };
    for t in found {
        if !matches!(eravon_cli::buyer::case_at(&sw, &t.signed.instance)?, eravon_cli::buyer::Case::Unopened) {
            continue;
        }
        let at = k2::u256::U256::from_be(&a1::chain::erc20_balance(&c.w.t, &c.w.table, &p.token, &t.signed.instance)?.value);
        if at.cmp_u(&p.order.amount) == std::cmp::Ordering::Less {
            return Ok(Some(t));
        }
    }
    Ok(None)
}

fn owed(c: &Chain, p: &k3::listing::Listing, instance: &str) -> R<(k2::u256::U256, check::Balance)> {
    let at_instance = k2::u256::U256::from_be(&a1::chain::erc20_balance(&c.w.t, &c.w.table, &p.token, instance)?.value);
    let owe = if at_instance.cmp_u(&p.order.amount) == std::cmp::Ordering::Less { p.order.amount.overflowing_sub(&at_instance).0 } else { k2::u256::U256::ZERO };
    Ok((owe, check::balance(c, &p.token)?))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Pinned {
    transfer: eravon_cli::send::Opts,
    deploy: eravon_cli::send::Opts,
    init: eravon_cli::send::Opts,
}

impl Pinned {
    fn of(plan: &eravon_cli::send::Plan, transfer: bool, deploy: bool, opens: bool) -> Pinned {
        let mut at = 0;
        let mut next = |on: bool| {
            if !on {
                return eravon_cli::send::Opts::default();
            }
            at += 1;
            plan.leg(at - 1)
        };
        let transfer = next(transfer);
        let deploy = next(deploy && opens);
        let init = next(opens);
        Pinned { transfer, deploy, init }
    }
}

fn fees_afford(c: &Chain, plan: &eravon_cli::send::Plan) -> Result<(), eravon_cli::fault::Fault> {
    plan.afford(c.w.chain_id)
}


fn again_of<'a>(taken: Option<&'a Taken>, candidate: usize, payout: &str) -> Option<&'a Taken> {
    taken.filter(|t| t.candidate == candidate && t.payout.eq_ignore_ascii_case(payout))
}


fn sent_hash(detail: &str) -> String {
    detail.get(..66).filter(|h| h.starts_with("0x") && h[2..].bytes().all(|b| b.is_ascii_hexdigit())).map(str::to_string).unwrap_or_default()
}

#[derive(Debug, PartialEq, Eq)]
enum Landed {
    Yes,
    No,
    Maybe,
}

fn landed_after(c: &Chain, p: &k3::listing::Listing, instance: &str, f: &Fault, head: Option<u64>) -> Landed {
    let read = eravon_chain::action::within(Some(eravon_chain::action::fresh(None)), || {
        let unknown = f.token == UNCONFIRMED || f.detail.starts_with(eravon_chain::fault::Fault::Echo(String::new()).name());
        if let Some(h) = head.filter(|_| unknown) {
            c.w.table.list.iter().for_each(|n| eravon_chain::action::landed(n, h.saturating_add(1)));
        }
        a1::chain::erc20_balance(&c.w.t, &c.w.table, &p.token, instance)
    })
    .map(|b| k2::u256::U256::from_be(&b.value));
    landed_of(read.as_ref().ok(), &p.order.amount, &f.token)
}


fn landed_of(at: Option<&k2::u256::U256>, amount: &k2::u256::U256, token: &str) -> Landed {
    match at {
        Some(b) if b.cmp_u(amount) != std::cmp::Ordering::Less => Landed::Yes,
        Some(_) if token == UNCONFIRMED => Landed::Maybe,
        Some(_) => Landed::No,
        None => Landed::Maybe,
    }
}

#[cfg(test)]
mod held_tests {
    use super::{still_mine, Offer};

    #[test]
    fn an_order_on_disk_is_this_links_unpaid_one_only_for_the_same_terms_chain_seller_and_key_inside_its_window() {
        let want = Offer { terms: "0xAA", chain: 1, seller: "0xbb", buyer: "0xcc" };
        let have = |terms, chain, seller, buyer| Offer { terms, chain, seller, buyer };
        assert!(still_mine(&have("0xaa", 1, "0xBB", "0xCC"), &want, 11, 10), "victim: a buyer back on the link to pay the order already signed");
        assert!(!still_mine(&have("0xab", 1, "0xbb", "0xcc"), &want, 11, 10), "another version of the terms is another offer");
        assert!(!still_mine(&have("0xaa", 2, "0xbb", "0xcc"), &want, 11, 10), "another chain is another order");
        assert!(!still_mine(&have("0xaa", 1, "0xbd", "0xcc"), &want, 11, 10), "another seller is another order");
        assert!(!still_mine(&have("0xaa", 1, "0xbb", "0xcd"), &want, 11, 10), "victim: a buyer on another key offered an order this key cannot sign for");
        assert!(!still_mine(&have("0xaa", 1, "0xbb", "0xcc"), &want, 10, 10), "victim: a buyer offered an order whose opening window has closed");
    }
}

#[cfg(test)]
mod landed_tests {
    use super::{landed_of, Landed, UNCONFIRMED};
    use eravon_terms::u256::U256;

    #[test]
    fn after_a_transfer_that_answered_wrong_the_budget_address_says_where_the_money_is() {
        let price = U256::from_u64(100);
        assert_eq!(landed_of(Some(&U256::from_u64(100)), &price, "E_P7_KEEP"), Landed::Yes, "mined, the local record not kept: the money is there");
        assert_eq!(landed_of(Some(&U256::from_u64(150)), &price, UNCONFIRMED), Landed::Yes, "unconfirmed but already there");
        assert_eq!(landed_of(Some(&U256::from_u64(99)), &price, UNCONFIRMED), Landed::Maybe, "sent, not there yet, can still land");
        assert_eq!(landed_of(Some(&U256::ZERO), &price, "E_V_REVERTED"), Landed::No, "rolled back and not there: nothing moved");
        assert_eq!(landed_of(None, &price, "E_V_REVERTED"), Landed::Maybe, "the address unread: it may be there");
    }
}

fn deploy(i: &PayIn<'_>, buyer_key: &str, sig_buyer: &str, open_by: u64, prev: &str, pinned: &Pinned) -> R<String> {
    let (c, p, n) = (i.c, i.p, i.candidate);
    let o = eravon_cli::shared::order_of(p.terms_text.as_bytes(), n as u64, buyer_key, i.payout, open_by, prev)?;
    let sig_seller = a1::order::bytes_of("要约签名", p.candidate_sig(n)).unwrap_or_default();
    let sig_buyer = a1::order::bytes_of("买家签名", sig_buyer)?;
    let guild = n.checked_sub(p.judges.len()).and_then(|g| p.guilds.get(g)).map(|g| g.address.to_ascii_lowercase());
    let seq = eravon_cli::buyer::pool_seq_on(&c.w, p, n as u64)?;
    let opened = eravon_cli::seller::open_calls(&eravon_cli::seller::OpenIn {
        w: &c.w,
        o: &o,
        sig_seller: &sig_seller,
        sig_buyer: &sig_buyer,
        from: buyer_key,
        guild: guild.as_deref().map(|g| (g, seq.unwrap_or(0))),
        now: c.now,
    })
    .map_err(|f| match &f {
        eravon_cli::fault::Fault::Down { token, why, .. } if token == eravon_cli::seller::E_OPEN_OPENED => Fault::new(token.clone(), why.clone()),
        _ => Fault::from(f),
    })?;
    if let Some(dep) = &opened.deploy {
        send(i, &c.buyer, dep, &eravon_wallet::tx::Tag::of(eravon_wallet::tx::Kind::Open, &opened.instance), &pinned.deploy)?;
    }
    let tag = eravon_wallet::tx::Tag::of(eravon_wallet::tx::Kind::Open, &opened.instance);
    send(i, &c.buyer, &opened.init, &tag, &pinned.init)
}


fn send(i: &PayIn<'_>, who: &str, call: &a1::call::Call, tag: &eravon_wallet::tx::Tag, o: &eravon_cli::send::Opts) -> R<String> {
    let s = i.s;
    let k = eravon_wallet::tx::Keep { data: s.data(), writer: i.writer, owner: &i.c.buyer };
    let key = || s.own_key(&i.c.buyer, who).map_err(|e| eravon_cli::fault::Fault::Arg(format!("{}:{}", e.name(), e.detail())));
    eravon_wallet::tx::post(&k, &i.c.w, who, &key, o, call, "0", tag).map_err(|f| Fault::new(f.token, f.detail))
}

#[cfg(test)]
mod again_tests {
    use super::{again_of, sent_hash, Taken};

    fn taken() -> Taken {
        let signed = eravon_cli::buyer::Signed { instance: "0x00000000000000000000000000000000000000b1".into(), case_id: format!("0x{}", "ab".repeat(32)), order_digest: String::new(), sig: String::new(), receipt: Vec::new(), pack: Vec::new() };
        Taken { candidate: 1, payout: "0x00000000000000000000000000000000000000aa".into(), buyer_key: String::new(), bumped: false, open_by: 10, prev: String::new(), signed, sent: String::new() }
    }

    #[test]
    fn a_second_press_on_the_same_page_carries_on_the_order_signed_there_unless_the_pick_or_refund_address_changed() {
        let t = taken();
        assert!(again_of(Some(&t), 1, "0x00000000000000000000000000000000000000AA").is_some(), "victim: a buyer who presses Pay again on a slow network and is left with two orders");
        assert!(again_of(Some(&t), 0, "0x00000000000000000000000000000000000000aa").is_none(), "another candidate is another order");
        assert!(again_of(Some(&t), 1, "0x00000000000000000000000000000000000000bb").is_none(), "another refund address is another order");
        assert!(again_of(None, 1, "0x00000000000000000000000000000000000000aa").is_none(), "nothing signed on this page yet");
    }

    #[test]
    fn the_transfer_that_went_out_unconfirmed_is_named_by_its_hash() {
        let h = format!("0x{}", "1f".repeat(32));
        assert_eq!(sent_hash(&format!("{h} 发出去了而说不出成败:超时;别再发这一笔,先在链上核实")), h);
        assert_eq!(sent_hash("节点不通"), "", "no hash said: nothing to check before paying again");
    }
}
