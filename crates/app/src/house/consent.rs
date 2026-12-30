use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::flow::Ask;
use crate::house::landed::Landed;
use crate::house::seller::{Said, Tone};
use crate::shell::Shell;
use crate::task::Kind;
use eravon_cli::deskops::consent as c;
use eravon_cli::deskops::web::{self as w, ConsentLink, Held};
use eravon_literals::json::Out;

pub const SHEET: &str = "web-consent";

pub(crate) const HELD_BACK: &str = "E_APP_WRITE";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fee {
    pub need: String,
    pub short: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Under {
    pub link: ConsentLink,
    pub fee: Option<Result<Fee, Said>>,
    pub sending: bool,
    pub said: Option<Said>,
}

#[derive(Clone, Debug)]
pub enum Got {
    Fee(ConsentLink, Result<Fee, Said>),
    Sent(ConsentLink, Held, Result<String, Said>),
    Settled(Option<Said>),
}

fn bad(f: eravon_cli::fault::Fault) -> Said {
    let (n, d) = crate::house::post::evidence::named(&f);
    Said::bad(&n, d)
}

pub fn asked(sh: &Shell, verb: &str, args: &[(String, String)]) -> Option<(ConsentLink, Held)> {
    eravon_cli::verbwire::split(verb).filter(|(_, v)| *v == c::VERB)?;
    let text = args.iter().find(|(k, _)| k == "link").map(|(_, v)| v.trim())?;
    let l = w::consent_of(text)?.ok().filter(|l| c::registry(l.chain).is_some())?;
    let h = c::holder(&sh.desk.session, &l).ok()?;
    Some((l, h))
}

fn wanted(sh: &Shell) -> Option<(ConsentLink, Held)> {
    if let Some(card) = sh.desk.web.as_ref().filter(|x| x.done.is_none()) {
        if let crate::house::web::Want::Consent(l) = &card.want {
            return Some((l.clone(), card.ids[card.at].clone()));
        }
    }
    let q = crate::house::approve::awaiting(sh)?;
    asked(sh, &q.verb, &q.args)
}

pub(crate) fn turn(sh: &mut Shell) {
    let Some((link, held)) = wanted(sh) else {
        sh.desk.web_consent = None;
        return;
    };
    if sh.desk.web_consent.as_ref().is_none_or(|u| u.link != link) {
        sh.desk.web_consent = Some(Under { link: link.clone(), fee: None, sending: false, said: None });
    }
    if sh.desk.web_consent.as_ref().is_some_and(|u| u.fee.is_some() || u.sending) || sh.act_in_flight(Kind::Wallet, Step::WebAnswer) {
        return;
    }
    let data = sh.desk.data.clone();
    spawn(sh, Step::WebAnswer, Site::Page, Ask::Asked, move || Got::Fee(link.clone(), fee_of(&data, &link, &held)));
}

fn spawn(sh: &mut Shell, step: Step, site: Site, ask: Ask, f: impl FnOnce() -> Got + Send + 'static) -> bool {
    let (was, quiet) = (sh.desk.acting.replace(step), std::mem::replace(&mut sh.desk.quiet, site == Site::Page));
    let go = sh.house_spawn(Kind::Wallet, site, ask, move |_| Landed::Consent(Box::new(f())));
    (sh.desk.acting, sh.desk.quiet) = (was, quiet);
    go
}

fn wire(data: &str, l: &ConsentLink, h: &Held) -> Result<eravon_cli::shared::Wire, Said> {
    if let Some(x) = c::closed_here(data, h, l.chain).map_err(bad)? {
        return Err(crate::house::paylink::closed_said(l.chain, x));
    }
    crate::house::orders::wire_on(data, &h.owner, l.chain)
}

fn fee_of(data: &str, l: &ConsentLink, h: &Held) -> Result<Fee, Said> {
    let x = wire(data, l, h)?;
    let cost = eravon_cli::send::cost(&x, &h.address, &c::call(l).map_err(bad)?, "0", &eravon_cli::send::Opts::default()).map_err(bad)?;
    let short = (!cost.covered()).then(|| eravon_cli::send::fee_short(l.chain, &cost.balance, &cost.need).detail());
    Ok(Fee { need: cost.need, short })
}

pub(crate) fn may_be_out(l: &ConsentLink, h: &Held) -> bool {
    let Ok(call) = c::call(l) else { return false };
    eravon_cli::deskops::underway::of(std::slice::from_ref(&h.owner)).iter().any(|r| r.chain == l.chain && !r.never && r.to.eq_ignore_ascii_case(&call.to) && r.data == call.data)
}

pub(crate) fn go(sh: &mut Shell, l: ConsentLink, h: Held) -> Result<(), String> {
    if let Some(why) = sh.write_why(crate::house::shell::Write::Local) {
        if let Some(u) = sh.desk.web_consent.as_mut().filter(|u| u.link == l) {
            u.said = Some(Said::bad(HELD_BACK, why.clone()));
        }
        return Err(why);
    }
    let session = sh.desk.session.fork().map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
    let data = sh.desk.data.clone();
    let link = l.clone();
    let started = spawn(sh, Step::WebAnswer, Site::Sheet(SHEET), Ask::Act, move || {
        let mut s = session;
        let got = wire(&data, &l, &h).and_then(|x| post(&s, &data, &x, &l, &h).map(|d| d.tx_hash));
        s.lock();
        Got::Sent(l, h, got)
    });
    sh.started(started)?;
    if let Some(u) = sh.desk.web_consent.as_mut().filter(|u| u.link == link) {
        (u.sending, u.said) = (true, None);
    }
    Ok(())
}

fn post(s: &eravon_vault::session::Session, data: &str, x: &eravon_cli::shared::Wire, l: &ConsentLink, h: &Held) -> Result<eravon_cli::send::Delivered, Said> {
    let key = || s.key_for(&h.address).map_err(eravon_cli::home::down);
    c::send(data, &key, x, l, h, &eravon_cli::send::Opts { wait: Some(0), ..Default::default() }).map_err(bad)
}

fn settle(sh: &mut Shell, l: ConsentLink, h: Held, tx: String) {
    let session = sh.desk.session.fork().ok();
    let data = sh.desk.data.clone();
    spawn(sh, Step::QueueDirectCheck, Site::Page, Ask::Act, move || {
        let end = wire(&data, &l, &h).ok().and_then(|x| settled(&data, &x, &l, &h, &tx, session.as_ref()));
        if let Some(mut s) = session {
            s.lock();
        }
        Got::Settled(end)
    });
}

fn settled(data: &str, x: &eravon_cli::shared::Wire, l: &ConsentLink, h: &Held, tx: &str, s: Option<&eravon_vault::session::Session>) -> Option<Said> {
    let call = c::call(l).ok()?;
    let k = eravon_wallet::tx::Keep { data, writer: crate::house::seam::WRITER, owner: &h.owner };
    let keep = || eravon_wallet::tx::keep(&k, x, &h.address, &call, tx, &eravon_wallet::tx::Tag::of(eravon_wallet::tx::Kind::Consent, ""));
    let _ = keep();
    let r = eravon_cli::send::looked_for(x, tx).ok()?;
    let _ = keep();
    if let Some(key) = s.and_then(|s| s.key_for(&h.address).ok()) {
        if let Ok(d) = eravon_cli::deskops::direct::find(&h.address, &key, tx) {
            let _ = eravon_cli::deskops::direct::check(x, &d, &key, false);
        }
    }
    (r.status != 1).then(|| Said::bad("E_V_REVERTED", tx.to_string()))
}

pub(crate) fn land(sh: &mut Shell, got: Got, stale: bool) {
    match got {
        Got::Fee(l, fee) => {
            if let Some(u) = sh.desk.web_consent.as_mut().filter(|u| u.link == l && !stale) {
                u.fee = Some(fee);
            }
        }
        Got::Settled(None) => {}
        Got::Settled(Some(s)) => sh.desk.sh.toast(crate::house::sync::said_toast(&s)),
        Got::Sent(l, h, got) => {
            if let Some(u) = sh.desk.web_consent.as_mut().filter(|u| u.link == l) {
                u.sending = false;
            }
            let fact = got.as_ref().map_or_else(|s| s.name.clone(), String::clone);
            sh.desk.tr.push(Step::WebAnswer, crate::house::mark::FEATURE, format!("consent · {} · {} → {} · {fact}", l.chain, l.replaces, l.by));
            let mine = sh.desk.web.as_ref().is_some_and(|x| x.done.is_none() && x.want == crate::house::web::Want::Consent(l.clone()));
            match got {
                Ok(tx) => {
                    if mine {
                        crate::house::web::finish(sh, w::consent_back(&l, &tx));
                    }
                    if !stale {
                        settle(sh, l, h, tx);
                    }
                }
                Err(s) if s.name == eravon_cli::stop::E_SEND_STOPPED => {
                    if mine {
                        crate::house::web::drop_consent(sh, &l, &h);
                    }
                }
                Err(s) => match sh.desk.web_consent.as_mut().filter(|u| mine && u.link == l) {
                    Some(u) => u.said = Some(s),
                    None => sh.desk.sh.toast(crate::house::sync::said_toast(&s)),
                },
            }
            sh.desk.flush();
        }
    }
}

pub struct Shown {
    pub fee: String,
    pub trouble: Option<String>,
    pub ready: bool,
    pub sending: bool,
}

pub fn shown(sh: &Shell, l: &ConsentLink) -> Shown {
    let lang = crate::lang::lang();
    let to_up = |d: &str| crate::house::refusal::fee_line_to(lang, &l.address, d);
    let line = |s: &Said| if s.name == HELD_BACK { s.detail.clone() } else { to_up(&s.detail).unwrap_or_else(|| crate::house::refusal::line(lang, &s.name, &s.detail)) };
    let reading = crate::house::i18n::t(crate::house::i18n::Key::MsgEvFeeReading);
    let Some(u) = sh.desk.web_consent.as_ref().filter(|u| u.link == *l) else { return Shown { fee: reading, trouble: None, ready: false, sending: false } };
    let (fee, short) = match &u.fee {
        None => (reading, None),
        Some(Ok(f)) => (crate::house::gasusd::fee(l.chain, lang, &f.need).shown, f.short.as_deref().and_then(to_up)),
        Some(Err(s)) => (crate::house::i18n::t(crate::house::i18n::Key::SetNotRead), Some(line(s))),
    };
    let blocked = matches!(&u.fee, None | Some(Ok(Fee { short: Some(_), .. })));
    Shown { fee, trouble: u.said.as_ref().filter(|s| s.tone == Tone::Bad).map(line).or(short), ready: !blocked && !u.sending, sending: u.sending }
}

pub fn chain_name(sh: &Shell, chain: u64) -> String {
    crate::house::coin::chain_name(chain, sh.settings.chain(chain).and_then(|x| x.name.as_deref()))
}

pub fn out(sh: &Shell, l: &ConsentLink) -> Out {
    let x = shown(sh, l);
    Out::O(vec![
        ("by", Out::S(l.by.clone())),
        ("chain", Out::S(chain_name(sh, l.chain))),
        ("fee", Out::S(x.fee)),
        ("ready", Out::B(x.ready)),
        ("replaces", Out::S(l.replaces.clone())),
        ("sending", Out::B(x.sending)),
        ("trouble", x.trouble.map_or(Out::Null, Out::S)),
    ])
}
