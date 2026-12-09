use eravon_literals::json::Out;
use eravon_wallet::balance::Balances;
use eravon_wallet::tx::Tx;

use super::face::{obj, opt, pairs, s, said_opt};
use crate::house::coin::Form;
use crate::house::i18n::{filln, get, Key, Lang};
use crate::house::wallet::Wallet;

fn w(lang: Lang, k: Key) -> String {
    get(lang, k).0
}

pub fn status_word(lang: Lang, status: &str) -> String {
    w(
        lang,
        match status {
            "1" => Key::WlMined,
            "0" => Key::WlReverted,
            _ => Key::OrdersWordAwaitConfirm,
        },
    )
}

pub fn status_shade(status: &str) -> super::Shade {
    match status {
        "1" => super::Shade::Ok,
        "0" => super::Shade::Warn,
        _ => super::Shade::Grey,
    }
}

pub fn tx_amount(wl: &Wallet, x: &Tx, lang: Lang) -> String {
    if x.amount.is_empty() {
        "—".to_string()
    } else if x.token.is_empty() {
        crate::house::coin::native(x.chain, lang, &x.amount, Form::Full)
    } else {
        crate::house::coin::amount(x.chain, lang, &x.amount, wl.decimals_of(x.chain, &x.token), &x.token, Form::Full)
    }
}

pub fn tx_fee(x: &Tx, lang: Lang) -> String {
    if x.fee.is_empty() { w(lang, Key::OrdersWordAwaitConfirm) } else { crate::house::gasusd::fee(x.chain, lang, &x.fee).shown }
}

pub fn tx_title(x: &Tx, lang: Lang) -> String {
    let kind = crate::house::wallet::kind_words(lang, &x.kind);
    if x.order.is_empty() { kind } else { format!("{kind} · {}", eravon_orders::table::short(&x.order)) }
}

pub fn former_held(chain: u64, b: &Balances, lang: Lang) -> (String, String) {
    let unread = |name: String, f: &eravon_wallet::fault::Fault| format!("{name} {}", crate::house::refusal::line(lang, &f.token, &f.detail));
    let mut held: Vec<(String, String)> = b
        .coins
        .iter()
        .filter_map(|c| match &c.have {
            Ok(x) if x == "0" => None,
            Ok(x) => Some(crate::house::coin::pair(chain, lang, x, c.decimals, &c.token)),
            Err(f) => {
                let line = unread(crate::house::coin::name(chain, lang, &c.token), f);
                Some((line.clone(), line))
            }
        })
        .collect();
    match &b.native {
        Ok(x) if x == "0" => {}
        Ok(x) => {
            let a = crate::house::coin::native_tip(chain, lang, x);
            held.push((a.shown, a.whole));
        }
        Err(f) => {
            let line = unread(crate::house::coin::native_name(chain, lang), f);
            held.push((line.clone(), line));
        }
    }
    let join = w(lang, Key::ListJoin);
    (held.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>().join(&join), held.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>().join(&join))
}

pub fn sheet_kept(have: Option<&str>, all: Option<&str>) -> Option<String> {
    let a = eravon_terms::u256::U256::from_dec(have?)?;
    let b = eravon_terms::u256::U256::from_dec(all?)?;
    Some(a.overflowing_sub(&b).0.to_dec())
}

fn chain_said(sh: &crate::shell::Shell, chain: u64) -> String {
    crate::house::coin::chain_name(chain, sh.settings.chain(chain).and_then(|c| c.name.as_deref()))
}

pub fn shown(sh: &crate::shell::Shell) -> Vec<(&'static str, Out)> {
    let lang = crate::lang::lang();
    let me = sh.desk.addr.clone();
    let Some(wl) = sh.desk.sh.wallet.as_ref().filter(|x| x.me.eq_ignore_ascii_case(&me)) else { return vec![("state", s("loading"))] };
    let syncing = sh.house_in_flight(crate::task::Kind::Sync);
    let busy = |step| sh.key_busy(crate::task::Kind::Wallet, step);
    let open: Vec<u64> = sh.chains_open(&wl.chains());
    let can = sh.write_said_each(&sh.chains_to_write(&wl.chains()));
    let mut m: Vec<(&'static str, Out)> = vec![("state", s("ok")), ("write", opt(can))];
    let key_name = sh.identities.as_ref().and_then(|r| r.now().map(|(x, _)| x.label.clone())).filter(|l| !l.trim().is_empty()).unwrap_or_else(|| eravon_orders::table::short(&wl.me));
    let sums = wl.sums();
    let facts: Vec<(String, String)> = sums.top.iter().filter_map(|c| sums.chains.iter().find(|x| x.0 == *c).and_then(|x| x.1.as_ref()).map(|u| (chain_said(sh, *c), crate::house::coin::usd(u)))).collect();
    m.push((
        "balance",
        obj(vec![
            ("facts", pairs(&facts)),
            ("sub", s(format!("{} · {key_name}", w(lang, Key::WlCurrent)))),
            ("title", s(w(lang, Key::PlStepBalance))),
            ("total", s(crate::house::coin::usd(&sums.total))),
            ("totalWord", s(w(lang, Key::WlTokensTotal))),
            ("unpriced", if sums.unpriced > 0 { s(filln(Key::WlUnpricedN, &[&sums.unpriced.to_string()])) } else { Out::Null }),
        ]),
    ));
    if wl.purses.is_empty() {
        m.push(("purses", super::face::section(lang, &wl.balances.as_ref().map(|r| r.as_ref().map(|_| ()).map_err(Clone::clone)), syncing)));
    }
    let idle = !busy(crate::house::action::Action::WlSend);
    let factory = eravon_vault::tokens::factory();
    let chains: Vec<Out> = sums
        .chains
        .iter()
        .filter_map(|(c, ..)| wl.purse(*c))
        .map(|p| {
            let name = chain_said(sh, p.chain);
            match &p.balances {
                Ok(b) => {
                    let coins: Vec<Out> = b
                        .coins
                        .iter()
                        .filter(|c| c.have.as_ref().is_ok_and(|x| x != "0"))
                        .map(|c| {
                            let worth = match c.worth.as_ref().and_then(|x| x.cents()) {
                                Some(cents) => obj(vec![("text", s(crate::house::coin::usd(cents)))]),
                                None => obj(vec![("text", s(w(lang, Key::WlUnpriced))), ("unpriced", Out::B(true))]),
                            };
                            let builtin = factory.iter().any(|f| f.chain == p.chain && f.address.eq_ignore_ascii_case(&c.token));
                            obj(vec![("builtin", Out::B(builtin)), ("have", s(crate::house::coin::figure(lang, c.have.as_deref().unwrap_or("0"), c.decimals, Form::Full))), ("name", s(crate::house::coin::name(p.chain, lang, &c.token))), ("token", s(c.token.clone())), ("worth", worth)])
                        })
                        .collect();
                    let failed: Vec<String> = b.coins.iter().filter(|c| c.have.is_err()).map(|c| if c.symbol.is_empty() { eravon_orders::table::short(&c.token) } else { c.symbol.clone() }).collect();
                    let native = match &b.native {
                        Ok(wei) => obj(vec![("have", s(crate::house::coin::figure(lang, wei, Some(u64::from(eravon_literals::constants::NATIVE_DECIMALS)), Form::Full))), ("sendable", Out::B(idle && open.contains(&p.chain) && wei != "0"))]),
                        Err(e) => obj(vec![("unread", s(crate::house::refusal::line(lang, &e.token, &e.detail)))]),
                    };
                    obj(vec![
                        ("chainId", Out::N(p.chain)),
                        ("coins", Out::A(coins)),
                        ("name", s(name)),
                        ("native", native),
                        ("nativeName", s(crate::house::coin::native_name(p.chain, lang))),
                        ("sendable", Out::B(idle && open.contains(&p.chain))),
                        ("unread", if failed.is_empty() { Out::Null } else { s(format!("{} {}", w(lang, Key::WlUnread), failed.join(&w(lang, Key::ListJoin)))) }),
                    ])
                }
                Err(e) => obj(vec![("chainId", Out::N(p.chain)), ("name", s(name)), ("section", super::face::section(lang, &Some(Err::<(), _>(e.clone())), syncing))]),
            }
        })
        .collect();
    m.push(("chains", Out::A(chains)));
    let many = wl.purses.len() > 1;
    let formers: Vec<Out> = wl
        .purses
        .iter()
        .flat_map(|p| p.formers.iter().map(move |b| (p.chain, b)))
        .map(|(chain, b)| {
            let (held, whole) = former_held(chain, b, lang);
            let head = if many { format!("{} · {}", eravon_orders::table::short(&b.address), chain_said(sh, chain)) } else { eravon_orders::table::short(&b.address) };
            obj(vec![("address", s(b.address.clone())), ("chainId", Out::N(chain)), ("head", s(head)), ("held", s(held)), ("sendable", Out::B(idle && open.contains(&chain))), ("whole", s(whole))])
        })
        .collect();
    m.push(("formers", Out::A(formers)));
    m.push(("formerBusy", Out::B(busy(crate::house::action::Action::WlFormerMove))));
    let txs = match &wl.txs {
        Some(Ok(v)) => Out::A(
            v.iter()
                .map(|x| {
                    let sub = if many { format!("{} · {}", chain_said(sh, x.chain), super::figure::short_at(x.at)) } else { super::figure::short_at(x.at) };
                    let sub = if x.status == "1" { sub } else { format!("{sub} · {}", status_word(lang, &x.status)) };
                    obj(vec![("amount", s(tx_amount(wl, x, lang))), ("hash", s(x.hash.clone())), ("sub", s(sub)), ("title", s(tx_title(x, lang)))])
                })
                .collect(),
        ),
        _ => Out::Null,
    };
    m.push(("txs", txs));
    m.push(("txsSection", super::face::section(lang, &wl.txs.as_ref().map(|r| r.as_ref().map(|_| ()).map_err(Clone::clone)), syncing)));
    if let Some(x) = wl.open_tx.as_ref().and_then(|h| wl.tx(h)) {
        m.push((
            "openTx",
            obj(vec![
                ("at", s(eravon_orders::when::minute(x.at))),
                ("chain", s(chain_said(sh, x.chain))),
                ("hash", s(x.hash.clone())),
                ("mono", pairs(&[(w(lang, Key::WlHash), x.hash.clone()), (w(lang, Key::WlFrom), x.from.clone())])),
                ("rows", pairs(&[(w(lang, Key::OrdersAmount), tx_amount(wl, x, lang)), (w(lang, Key::WlFee), tx_fee(x, lang)), (w(lang, Key::SetZkState), status_word(lang, &x.status))])),
                ("detail", pairs(&crate::house::gasusd::raw_when_folded(x.chain, lang, &x.fee).map(|raw| (w(lang, Key::WlFee), raw)).into_iter().collect::<Vec<_>>())),
                ("shade", s(status_shade(&x.status).word())),
                ("title", s(tx_title(x, lang))),
            ]),
        ));
    }
    if wl.sheet {
        let (on, token) = sh.desk.wl_form.on.clone().unwrap_or_else(|| (wl.chains().first().copied().unwrap_or_default(), None));
        let decimals = match &token {
            None => Some(u64::from(eravon_literals::constants::NATIVE_DECIMALS)),
            Some(t) => wl.decimals_of(on, t),
        };
        let have = match (wl.purse(on).map(|p| &p.balances), &token) {
            (Some(Ok(b)), None) => b.native.as_ref().ok().cloned(),
            (Some(Ok(b)), Some(t)) => b.coin(t).and_then(|c| c.have.as_ref().ok().cloned()),
            _ => None,
        };
        let coin = match &token {
            None => crate::house::coin::native_name(on, lang),
            Some(t) => crate::house::coin::name(on, lang, t),
        };
        let fmt = |raw: &str| match &token {
            None => crate::house::coin::native(on, lang, raw, Form::Full),
            Some(t) => crate::house::coin::amount(on, lang, raw, decimals, t, Form::Full),
        };
        let all = wl.all.as_ref().filter(|(c, t, _)| *c == on && *t == token).map(|(_, _, got)| got.clone());
        let mut rows: Vec<Out> = Vec::new();
        if let Some(h) = &have {
            rows.push(Out::A(vec![s(w(lang, Key::WlHave)), s(fmt(h))]));
        }
        if token.is_none() {
            if let Some(k) = sheet_kept(have.as_deref(), all.as_ref().and_then(|r| r.as_ref().ok()).map(String::as_str)) {
                let mut row = vec![s(w(lang, Key::WlFeeKept)), s(crate::house::gasusd::fee(on, lang, &k).shown)];
                row.extend(crate::house::gasusd::raw_when_folded(on, lang, &k).map(s));
                rows.push(Out::A(row));
            }
        }
        let all_out = match &all {
            Some(Ok(raw)) => obj(vec![("fill", Out::B(sh.desk.wl_all_fill)), ("text", s(decimals.and_then(|d| u8::try_from(d).ok()).map(|d| eravon_literals::units::units_text(raw, d, false)).unwrap_or_default()))]),
            Some(Err(e)) => obj(vec![("said", s(crate::house::refusal::line(lang, &e.name, &e.detail)))]),
            None => Out::Null,
        };
        m.push((
            "sheet",
            obj(vec![
                ("all", all_out),
                ("allBusy", Out::B(busy(crate::house::action::Action::WlAll))),
                ("busy", Out::B(busy(crate::house::action::Action::WlSend))),
                ("chainId", Out::N(on)),
                ("coin", s(coin.clone())),
                ("empty", Out::B(have.as_deref().is_none_or(|h| h == "0"))),
                ("rows", Out::A(rows)),
                ("sub", s(chain_said(sh, on))),
                ("title", s(filln(Key::WlSendCoin, &[&coin]))),
                ("token", s(token.clone().unwrap_or_default())),
            ]),
        ));
    }
    m.push(("receive", obj(vec![("address", s(wl.me.clone())), ("code", s(format!("ethereum:{}", wl.me)))])));
    m.push(("said", said_opt(lang, wl.said.as_ref())));
    m.push(("fillSaid", said_opt(lang, wl.fill_said.as_ref())));
    m.sort_by(|a, b| a.0.cmp(b.0));
    m
}
