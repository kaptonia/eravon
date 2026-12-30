use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::shell::{Seat, Toast};
use crate::shell::Shell;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    let s = a.step;
    if !matches!(
        s,
        Step::PlTab
            | Step::PlOpen
            | Step::PlPick
            | Step::PlFile
            | Step::PlImport
            | Step::PlBump
            | Step::PlHistory
            | Step::PlPayout
            | Step::PlAttach
            | Step::PlPay
            | Step::PlBack
            | Step::PlCount
            | Step::PlStop
            | Step::PlFresh
            | Step::PlGas
            | Step::PlForm
            | Step::PlCompanyOpen
    ) {
        return None;
    }
    if sh.desk.seat() != Seat::Buyer {
        return Some(Err("付款链接页只在买家席".to_string()));
    }
    if s == Step::PlPay && a.opt("link").is_some() {
        return Some(by_link(sh, a));
    }
    if sh.desk.sh.paylink.is_none() {
        return Some(Err("先打开付款链接页".to_string()));
    }
    Some(match s {
        Step::PlOpen => open(sh, a),
        Step::PlPay => pay(sh, a),
        Step::PlGas => gas(sh, a),
        Step::PlBack => back(sh),
        Step::PlCount => {
            let now = sh.desk.now();
            let n = a.arg("v").and_then(|v| v.trim().parse::<u64>().map_err(|_| format!("{}: {v}", eravon_cli::deskops::launch::E_COUNT_FORM)));
            n.and_then(|n| sh.desk.sh.paylink.as_mut().map_or(Err("先打开付款链接页".to_string()), |pl| pl.set_count(n, now).map(|n| n.to_string()).map_err(|e| format!("{e}: {n}"))))
        }
        Step::PlStop => {
            sh.desk.pay_halt.store(true, std::sync::atomic::Ordering::SeqCst);
            if let Some(b) = sh.desk.sh.paylink.as_mut().and_then(|p| p.batch.as_mut()) {
                b.stopping = true;
            }
            Ok("pl-stop".into())
        }
        Step::PlCompanyOpen => company_open(sh, a),
        Step::PlImport => import(sh),
        Step::PlBump => bump(sh, a),
        Step::PlHistory => history(sh, a),
        _ => local(sh, a),
    })
}

fn local(sh: &mut Shell, a: &Act) -> Said {
    let pl = sh.desk.sh.paylink.as_mut().ok_or_else(|| "先打开付款链接页".to_string())?;
    let (say, feature) = match a.step {
        Step::PlTab => {
            let v = a.arg("v")?;
            pl.tab = crate::house::paylink::Tab::of(&v).ok_or_else(|| format!("认不出这一页签:{v}"))?;
            (v, crate::house::mark::FEATURE_P1)
        }
        Step::PlPick => {
            let n: usize = a.arg("n")?.parse().map_err(|_| "n 要是整数".to_string())?;
            let say = match pl.choose(n) {
                Ok(()) => n.to_string(),
                Err(e) => format!("{n} · 不收 · {e}"),
            };
            (say, crate::house::mark::FEATURE_P1)
        }
        Step::PlFile => {
            pl.take_path(&a.arg("path")?);
            let say = match &pl.import.said {
                Some(x) if x.tone == crate::house::seller::Tone::Bad => format!("{} · {}", x.name, x.detail),
                _ => pl.import.file.as_ref().map(|x| x.0.clone()).unwrap_or_default(),
            };
            (say, crate::house::mark::FEATURE_P1)
        }
        Step::PlPayout => {
            let typed = a.arg("a")?;
            pl.set_payout(&typed);
            let say = match &pl.payout_said {
                None => pl.payout.clone(),
                Some(s) => format!("不收 · {} · {}", s.name, s.detail),
            };
            sh.desk.pl_payout = pl.payout_said.is_some().then_some(typed);
            sh.desk.tr.push(Step::PlPayout, eravon_pay::mark::FEATURE, say.clone());
            return Ok(say);
        }
        Step::PlAttach => {
            let path = a.arg("path")?;
            let got = pl.attach(&path);
            let say = match got {
                Ok(seg) => {
                    sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Ok, head: crate::house::i18n::t(crate::house::i18n::Key::PlSegSaid), next: String::new(), detail: None });
                    seg.to_string()
                }
                Err(s) => {
                    let line = format!("{} · {}", s.name, s.detail);
                    sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Bad, head: s.detail.clone(), next: String::new(), detail: Some(s.name.clone()) });
                    line
                }
            };
            sh.desk.tr.push(Step::PlAttach, eravon_pay::mark::FEATURE, say.clone());
            return Ok(say);
        }
        Step::PlFresh => {
            pl.fresh();
            (crate::house::seam::STEP_PL_FRESH.to_string(), eravon_pay::mark::FEATURE)
        }
        Step::PlForm => {
            let v = a.arg("v")?;
            pl.form = Some(eravon_pay::company::Form::of(&v).ok_or_else(|| format!("提案式只有 registered 与 direct,给的是 {v}"))?);
            (v, eravon_pay::mark::FEATURE)
        }
        _ => return Err(format!("{:?} 不是付款链接页的步", a.step)),
    };
    sh.desk.tr.push(a.step, feature, say.clone());
    Ok(say)
}

fn open(sh: &mut Shell, a: &Act) -> Said {
    let given = a.opt("link").map(str::to_string).or_else(|| sh.desk.sh.paylink.as_ref().map(|p| p.link.clone())).unwrap_or_default();
    if crate::house::web::not_a_payment(sh, &given) {
        return Ok("pl-open".into());
    }
    if let (Some(l), Some(pl)) = (a.opt("link"), sh.desk.sh.paylink.as_mut()) {
        pl.link = l.to_string();
    }
    sh.spawn_paylink_open();
    sh.desk.tr.push(Step::PlOpen, crate::house::mark::FEATURE_P1, String::new());
    Ok("pl-open".into())
}

fn pay(sh: &mut Shell, a: &Act) -> Said {
    export_here(sh, a);
    sh.desk.pl_confirm = false;
    let company = sh.desk.sh.paylink.as_ref().is_some_and(|p| p.company_on);
    let site = Site::Sheet(if company { "pl-company" } else { "pl-pay" });
    let why = sh.write_why(if company { crate::house::shell::Write::Local } else { sh.pay_write() }).map(|w| crate::house::seller::Said::bad("E_APP_WRITE", w));
    let asked = sh.desk.sh.paylink.as_ref().map_or(Ok(()), |p| crate::house::asked(p.pay_plan())).and_then(|()| why.map_or(Ok(()), Err));
    if let Err(e) = asked {
        let line = format!("{}: {}", e.name, e.detail);
        sh.pl_said(site, e);
        return Err(line);
    }
    if a.opt("resumed") != Some("true") {
        let (data, me) = (sh.desk.data.clone(), crate::house::shell::current_key(&sh.desk.data, Seat::Buyer).unwrap_or_default());
        if let Some(pl) = sh.desk.sh.paylink.as_mut() {
            pl.ship_at(&data, &me);
        }
    }
    let (registries, now) = (sh.desk.sh.seller.field.registries.clone(), sh.desk.now());
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    sh.desk.pay_cancel = Some(cancel.clone());
    sh.desk.retry_on(crate::task::Kind::PayLink, a.clone());
    let at = a.opt("lock").unwrap_or_default().to_string();
    let step = sh.desk.pay_step.clone();
    step.store(0, std::sync::atomic::Ordering::SeqCst);
    let order = sh.desk.pay_order.clone();
    order.store(0, std::sync::atomic::Ordering::SeqCst);
    let stage = sh.desk.ahead_stage.clone();
    stage.store(crate::house::ahead::STAGE_NONE, std::sync::atomic::Ordering::SeqCst);
    let me = crate::house::shell::current_key(&sh.desk.data, Seat::Buyer).unwrap_or_default();
    let link = sh.desk.sh.paylink.as_ref().map(|p| p.link.trim().to_string()).unwrap_or_default();
    let flow = if company { None } else { crate::house::ahead::owed_for(&sh.desk.data, &me, &link) };
    let halt = sh.desk.pay_halt.clone();
    halt.store(false, std::sync::atomic::Ordering::SeqCst);
    sh.spawn_pl_act(site, move |pl, s, buyer, t| {
        let asked = std::cell::Cell::new(0u32);
        let stop = || {
            asked.set(asked.get() + 1);
            cancel.load(std::sync::atomic::Ordering::SeqCst) || !t.live() || matches!((at.as_str(), asked.get()), ("before", 1) | ("between", 2))
        };
        let began = crate::house::desk::wall_now();
        let still = || t.live() && !cancel.load(std::sync::atomic::Ordering::SeqCst);
        let c = crate::house::ahead::Ctx { s, data: s.data(), me: buyer, still: &still };
        pl.pay_ahead(&c, flow, &stage, now, &mut |pl| {
            let at_now = now.saturating_add(crate::house::desk::wall_now().saturating_sub(began));
            pl.pay_batch(s, buyer, &registries, at_now, &stop, &|n| step.store(n, std::sync::atomic::Ordering::SeqCst), &|k| order.store(k, std::sync::atomic::Ordering::SeqCst), &|| halt.load(std::sync::atomic::Ordering::SeqCst));
        });
        stage.store(crate::house::ahead::STAGE_NONE, std::sync::atomic::Ordering::SeqCst);
    });
    sh.desk.tr.push(Step::PlPay, eravon_pay::mark::FEATURE, String::new());
    Ok(if company { "pl-company" } else { "pl-pay" }.into())
}

fn gas(sh: &mut Shell, a: &Act) -> Said {
    let held = sh.desk.sh.paylink.as_ref().ok_or_else(|| "先打开付款链接页".to_string())?.fuel.clone();
    let on = a.opt("on").map_or(held.as_ref().is_none_or(|f| f.on), |v| v == "true");
    let typed = match a.opt("eth") {
        Some(v) => Some(v.trim().to_string()).filter(|v| !v.is_empty()),
        None => held.filter(|_| a.opt("on").is_some()).and_then(|f| f.typed),
    };
    let (registries, now) = (sh.desk.sh.seller.field.registries.clone(), sh.desk.now());
    let go = sh.spawn_pl_act(Site::Page, move |pl, s, buyer, _| pl.fuel_read(s, buyer, &registries, now, typed.as_deref(), on));
    sh.desk.tr.push(Step::PlGas, eravon_pay::mark::FEATURE, String::new());
    if go { Ok("pl-gas".into()) } else { Err(format!("E_IN_FLIGHT: {}", crate::task::Kind::PayLinkGas.as_str())) }
}

pub(crate) fn resume(sh: &mut Shell) {
    use crate::house::ahead as ah;
    use crate::house::seller::{Leave, Page};
    let me = crate::house::shell::current_key(&sh.desk.data, Seat::Buyer).unwrap_or_default();
    if !sh.unlocked() || sh.desk.seat() != Seat::Buyer || me.is_empty() || sh.house_in_flight(crate::task::Kind::PayLink) {
        return;
    }
    let over = |s: &eravon_wallet::flows::State| *s == eravon_wallet::flows::State::Expired;
    let mut waits = ah::waiting(&sh.desk.data, sh.desk.sh.flows.as_ref(), &me, &[ah::FOR_PAY]);
    waits.retain(|(f, s)| over(s) || !sh.desk.ahead_tried.contains(&f.id));
    waits.sort_by_key(|(_, s)| !over(s));
    let Some((f, state)) = waits.into_iter().next() else { return };
    let lapsed = over(&state);
    let link = ah::link_of(&f);
    if lapsed && sh.desk.ahead_tried.contains(&f.id) {
        let shown = sh.desk.sh.seller.page() == Some(Page::PayLink);
        match sh.desk.sh.paylink.as_mut().filter(|p| shown && p.link.trim() == link && matches!(p.verified(), Some(Ok(_)))) {
            Some(pl) => pl.fail(expired()),
            None => say_expired(sh),
        }
        let _ = eravon_wallet::ahead::done(&sh.desk.data, &me, &f.id);
        return;
    }
    let elsewhere = sh.desk.sh.paylink.as_ref().is_some_and(|p| !p.link.trim().is_empty() && p.link.trim() != link);
    if link.is_empty() || elsewhere || !sh.desk.sh.go(Leave::Page(Some(Page::PayLink))) {
        if lapsed {
            say_expired(sh);
            let _ = eravon_wallet::ahead::done(&sh.desk.data, &me, &f.id);
        }
        return;
    }
    sh.desk.ahead_tried.push(f.id.clone());
    let mut pl = crate::house::paylink::PayLink::open(&sh.desk.sh.seller.field.home, &sh.desk.data, &me);
    pl.link = link;
    pl.wants_open = true;
    pl.resume = Some(f.id);
    pl.lapsed = lapsed;
    sh.desk.sh.paylink = Some(pl);
    sh.desk.goto = Some(Some(Page::PayLink));
    sh.spawn_paylink_open();
}

pub(super) fn say_expired(sh: &mut Shell) {
    let t = crate::house::i18n::t;
    sh.desk.sh.toast(Toast { tone: crate::house::seller::Tone::Bad, head: t(crate::house::i18n::Key::ErrEAHEADEXPIRED), next: t(crate::house::i18n::Key::ErrEAHEADEXPIREDNext), detail: Some(eravon_wallet::ahead::E_AHEAD_EXPIRED.into()) });
}

fn expired() -> crate::house::seller::Said {
    crate::house::seller::Said::bad(eravon_wallet::ahead::E_AHEAD_EXPIRED, String::new())
}

pub(crate) fn resumed(sh: &mut Shell) {
    use crate::house::ahead as ah;
    let now = sh.desk.now();
    let Some(pl) = sh.desk.sh.paylink.as_mut().filter(|p| p.resume.is_some() && p.verified().is_some()) else { return };
    let id = pl.resume.take().unwrap_or_default();
    let me = crate::house::shell::current_key(&sh.desk.data, Seat::Buyer).unwrap_or_default();
    if std::mem::take(&mut pl.lapsed) {
        if matches!(pl.verified(), Some(Ok(_))) {
            pl.fail(expired());
        } else {
            say_expired(sh);
        }
        let _ = eravon_wallet::ahead::done(&sh.desk.data, &me, &id);
        return;
    }
    let Some((f, state)) = ah::waiting(&sh.desk.data, sh.desk.sh.flows.as_ref(), &me, &[ah::FOR_PAY]).into_iter().find(|(f, _)| f.id == id) else { return };
    if matches!(pl.verified(), Some(Err(_))) {
        return;
    }
    let body = eravon_wallet::ahead::errand_of(&f).map(|e| e.body).unwrap_or_default();
    let on = !eravon_wallet::ahead::handed(&f) && eravon_wallet::ahead::fresh(&f, crate::house::desk::wall_now()) && pl.again().is_none() && pl.takes_errand(&body, now);
    if on {
        if let Err(e) = pay(sh, &Act::with(Step::PlPay, &[("resumed", "true")])) {
            sh.desk.tr.push(Step::PlPay, eravon_pay::mark::FEATURE, e);
        }
    } else if state == eravon_wallet::flows::State::Filled || state == eravon_wallet::flows::State::Expired {
        if state == eravon_wallet::flows::State::Expired {
            pl.fail(expired());
        }
        let _ = eravon_wallet::ahead::done(&sh.desk.data, &me, &id);
    }
}

fn by_link(sh: &mut Shell, a: &Act) -> Said {
    use crate::house::flow::Ask;
    use crate::house::paylink::{by_link::ByLink, link_chain, PayLink};
    let link = a.arg("link")?;
    let send = a.opt("send") == Some("true");
    let given: Vec<String> = a.args.iter().filter(|(k, _)| k == "registry").map(|(_, v)| v.clone()).collect();
    let (data, home) = (sh.desk.data.clone(), sh.desk.sh.seller.field.home.clone());
    let buyer = crate::house::shell::current_key(&data, Seat::Buyer).unwrap_or_default();
    let mut pl = PayLink::open(&home, &data, &buyer);
    crate::house::orders::set_export_dir(&mut pl.export_dir, &mut pl.export_why, &home, &data);
    let q = ByLink {
        candidate: a.opt("candidate").map(str::to_string),
        payout: a.opt("payout").map(str::to_string),
        count: a.opt("count").and_then(|n| n.parse().ok()).unwrap_or(1),
        send,
        registries: if given.is_empty() { sh.desk.sh.seller.field.registries.clone() } else { given },
        now: sh.desk.now(),
        held_back: sh.write_why(sh.pay_write_on(link_chain(&link))).map(|w| crate::house::seller::Said::bad("E_APP_WRITE", w)),
        link,
    };
    let fork = sh.desk.session.fork().map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
    let from = Some(pl.clone());
    sh.desk.link_paid = None;
    if send && a.opt("gasless") == Some("true") {
        sh.desk.topup_go = Some(crate::house::topup::Go::Auto);
    }
    let went = sh.house_spawn(crate::task::Kind::PayLink, Site::Page, if send { Ask::Act } else { Ask::Asked }, move |t| {
        let mut s = fork;
        pl.ticket = *t;
        pl.by_link(&q, &s, &buyer, &|| !t.live());
        s.lock();
        crate::house::landed::Landed::PayLink(Box::new(crate::house::merge::Pass::new(from, pl, false)))
    });
    sh.desk.tr.push(Step::PlPay, eravon_pay::mark::FEATURE, String::new());
    went.then(|| "pl-pay".to_string()).ok_or_else(|| format!("E_IN_FLIGHT: {}", crate::task::Kind::PayLinkPay.as_str()))
}

fn back(sh: &mut Shell) -> Said {
    let u = sh.desk.sh.paylink.as_mut().and_then(crate::house::paylink::PayLink::back_again).ok_or_else(|| crate::house::i18n::t(crate::house::i18n::Key::PlNoBack))?;
    sh.desk.sh.back_out = Some(u.clone());
    sh.desk.tr.push(Step::PlBack, eravon_pay::mark::FEATURE, u.clone());
    Ok(u)
}

fn export_here(sh: &mut Shell, a: &Act) {
    let (data, home) = (sh.desk.data.clone(), sh.desk.sh.seller.field.home.clone());
    if let Some(pl) = sh.desk.sh.paylink.as_mut() {
        match a.opt("dir") {
            Some(d) => pl.export_dir = d.to_string(),
            None => crate::house::orders::set_export_dir(&mut pl.export_dir, &mut pl.export_why, &home, &data),
        }
    }
}

fn company_open(sh: &mut Shell, a: &Act) -> Said {
    let site = Site::Sheet("pl-co");
    export_here(sh, a);
    let why = sh.write_why(crate::house::shell::Write::Local).map(|w| crate::house::seller::Said::bad("E_APP_WRITE", w));
    let id = a.opt("id").unwrap_or_default().to_string();
    let exported = if id.is_empty() { sh.desk.sh.paylink.as_ref().map_or(Ok(()), |p| crate::house::asked(p.co_open_plan())) } else { Ok(()) };
    let asked = exported.and_then(|()| why.map_or(Ok(()), Err));
    if let Err(e) = asked {
        let line = format!("{}: {}", e.name, e.detail);
        sh.pl_said(site, e);
        return Err(line);
    }
    let (registries, now) = (sh.desk.sh.seller.field.registries.clone(), sh.desk.now());
    sh.desk.retry_on(crate::task::Kind::PayLink, a.clone());
    sh.spawn_pl_act(site, move |pl, s, buyer, t| {
        if !t.live() {
            pl.co_open = Some(Err(crate::house::stale()));
            return;
        }
        pl.company_open(s, buyer, &registries, now, &id);
    });
    sh.desk.tr.push(Step::PlCompanyOpen, eravon_pay::mark::FEATURE, String::new());
    Ok("pl-co".into())
}

fn import(sh: &mut Shell) -> Said {
    let site = Site::Sheet("pl-import");
    let why = sh.write_why(crate::house::shell::Write::Vault).map(|w| crate::house::seller::Said::bad("E_APP_WRITE", w));
    let asked = sh.desk.sh.paylink.as_ref().map_or(Ok(()), |p| crate::house::asked(p.import_plan())).and_then(|()| why.map_or(Ok(()), Err));
    if let Err(e) = asked {
        let line = format!("{}: {}", e.name, e.detail);
        sh.pl_said(site, e);
        return Err(line);
    }
    let now = sh.desk.now();
    let word = crate::house::i18n::t(crate::house::i18n::Key::PlImported);
    sh.desk.retry_on(crate::task::Kind::PayLink, Act::of(Step::PlImport));
    sh.spawn_pl_act(site, move |pl, s, me, t| {
        if let Err(e) = crate::house::asked(pl.import_plan()) {
            pl.import.said = Some(e);
            return;
        }
        if !t.live() {
            pl.import.said = Some(crate::house::stale());
            return;
        }
        pl.import_file(s, me, now, &word);
    });
    sh.desk.tr.push(Step::PlImport, eravon_import::mark::FEATURE, String::new());
    Ok("pl-import".into())
}

fn history(sh: &mut Shell, a: &Act) -> Said {
    let who = a.arg("a")?;
    if sh.desk.sh.paylink.is_none() {
        return Err("先打开付款链接页".to_string());
    }
    let buyer = crate::house::shell::current_key(&sh.desk.data, Seat::Buyer).unwrap_or_default();
    let said = crate::house::history::ask(sh, crate::house::history::Page::PayLink, &buyer, &who)?;
    if let Some(p) = sh.desk.sh.paylink.as_mut() {
        p.inner = Some(crate::house::paylink::PlInner::History(said.clone()));
    }
    Ok(said)
}

fn bump(sh: &mut Shell, a: &Act) -> Said {
    let n = a.opt("n").map(|v| v.parse::<usize>().map_err(|_| "n 要是整数".to_string())).transpose()?;
    let buyer = crate::house::shell::current_key(&sh.desk.data, Seat::Buyer).unwrap_or_default();
    let now = sh.desk.now();
    let session = &sh.desk.session;
    let pl = sh.desk.sh.paylink.as_mut().ok_or_else(|| "先打开付款链接页".to_string())?;
    pl.bump(session, &buyer, n, now);
    let say = match &pl.key_for {
        Some(Ok(p)) => format!("{} · openBy {} · {}", if p.bumped { "重签" } else { "没撞" }, p.open_by, p.instance),
        Some(Err(s)) => format!("{} · {}", s.name, s.detail),
        None => String::new(),
    };
    sh.desk.tr.push(Step::PlBump, crate::house::mark::FEATURE_P1, say.clone());
    Ok(say)
}
