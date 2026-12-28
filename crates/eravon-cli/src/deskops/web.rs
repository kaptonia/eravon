use crate::deskops::back;
use crate::fault::{Fault, R};
use crate::shared::Flags;
use eravon_literals::json::Out;
use eravon_literals::literals as lit;
use eravon_store::vault::Seat;

pub const E_PROVE_LINK_FORM: &str = "E_PROVE_LINK_FORM";
pub const E_PROVE_EXPIRED: &str = "E_PROVE_EXPIRED";
pub const E_PROVE_NOT_HELD: &str = "E_PROVE_NOT_HELD";
pub const E_LINK_IS_PROVE: &str = "E_LINK_IS_PROVE";
pub const E_LOGIN_LINK_FORM: &str = "E_LOGIN_LINK_FORM";
pub const E_LOGIN_EXPIRED: &str = "E_LOGIN_EXPIRED";
pub const E_LOGIN_NOT_HELD: &str = "E_LOGIN_NOT_HELD";
pub const E_LOGIN_NO_IDENTITY: &str = "E_LOGIN_NO_IDENTITY";
pub const E_LINK_IS_LOGIN: &str = "E_LINK_IS_LOGIN";
pub const E_LINK_IS_CONSENT: &str = "E_LINK_IS_CONSENT";
pub const E_RECEIPT_LINK_FORM: &str = "E_RECEIPT_LINK_FORM";
pub const E_LINK_IS_RECEIPT: &str = "E_LINK_IS_RECEIPT";

pub const WHY_FORM: &str = "form";
pub const WHY_PORT: &str = "port";

pub const LINK_MAX: usize = 4096;
pub const AHEAD_MOST: u64 = 3600;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub nonce: String,
    pub expires: u64,
    pub back: String,
    pub site: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProveLink {
    pub address: String,
    pub account: String,
    pub ask: Ask,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginLink {
    pub address: Option<String>,
    pub ask: Ask,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsentLink {
    pub chain: u64,
    pub address: String,
    pub replaces: String,
    pub by: String,
    pub back: String,
    pub site: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceiptLink {
    pub text: String,
    pub receipts: Vec<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    Open,
    Late,
    Far,
}

impl Ask {
    pub fn due(&self, now: u64) -> Due {
        match (now >= self.expires, self.expires > now.saturating_add(AHEAD_MOST)) {
            (true, _) => Due::Late,
            (_, true) => Due::Far,
            _ => Due::Open,
        }
    }

    fn tail(&self) -> String {
        let d = eravon::hexfmt::encode(&eravon::cryptox::sha256(self.back.as_bytes()));
        format!("nonce:{}\nexpires:{}\nback:{}", self.nonce, self.expires, d.trim_start_matches("0x"))
    }
}

struct Parts<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Parts<'a> {
    fn of(text: &'a str, rest: &'a str) -> Result<Parts<'a>, &'static str> {
        if !text.is_ascii() || text.len() > LINK_MAX {
            return Err(WHY_FORM);
        }
        Ok(Parts(rest.split('&').map(|p| p.split_once('=').unwrap_or((p, ""))).collect()))
    }

    fn at_most_one(&self, k: &str) -> Result<Option<&'a str>, &'static str> {
        let mut found = self.0.iter().filter(|(x, _)| *x == k).map(|(_, v)| *v);
        match (found.next(), found.next()) {
            (one, None) => Ok(one),
            _ => Err(WHY_FORM),
        }
    }

    fn one(&self, k: &str) -> Result<&'a str, &'static str> {
        self.at_most_one(k)?.ok_or(WHY_FORM)
    }

    fn address(v: &str) -> Result<String, &'static str> {
        let fits = v.len() == 42 && v.starts_with("0x") && v[2..].bytes().all(|b| b.is_ascii_hexdigit());
        fits.then(|| v.to_ascii_lowercase()).ok_or(WHY_FORM)
    }

    fn ask(&self) -> Result<Ask, &'static str> {
        let nonce = self.one("n")?;
        if !(16..=64).contains(&nonce.len()) || !nonce.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(WHY_FORM);
        }
        let expires = Parts::whole(self.one("x")?)?;
        let (back, site) = self.back()?;
        Ok(Ask { nonce: nonce.to_string(), expires, back, site })
    }

    fn whole(v: &str) -> Result<u64, &'static str> {
        let fits = (1..=12).contains(&v.len()) && !v.starts_with('0') && v.bytes().all(|b| b.is_ascii_digit());
        fits.then(|| v.parse().ok()).flatten().ok_or(WHY_FORM)
    }

    fn id(v: &str) -> Result<String, &'static str> {
        let fits = v.len() == 66 && v.starts_with("0x") && v[2..].bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        fits.then(|| v.to_string()).ok_or(WHY_FORM)
    }

    fn back(&self) -> Result<(String, String), &'static str> {
        let back = String::from_utf8(eravon_terms::form::b64url_decode(self.one("back")?).ok_or(WHY_FORM)?).map_err(|_| WHY_FORM)?;
        let site = site_of(&back)?;
        Ok((back, site))
    }
}

fn site_of(url: &str) -> Result<String, &'static str> {
    let site = back::back_ok(url)?;
    let (scheme, rest) = url.split_once(':').ok_or(back::E_BACK_SCHEME)?;
    if !scheme.eq_ignore_ascii_case("https") {
        return Err(back::E_BACK_SCHEME);
    }
    let authority = rest.trim_start_matches('/').split(['/', '?', '#']).next().unwrap_or_default();
    match authority.contains(':') {
        true => Err(WHY_PORT),
        false => Ok(site),
    }
}

pub fn prove_of(text: &str) -> Option<Result<ProveLink, &'static str>> {
    let rest = text.strip_prefix(lit::PREFIX_PROVE)?;
    Some(Parts::of(text, rest).and_then(|p| {
        let address = Parts::address(p.one("a")?)?;
        let account = p.one("u")?;
        if !(1..=64).contains(&account.len()) || !account.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-@".contains(&b)) {
            return Err(WHY_FORM);
        }
        Ok(ProveLink { address, account: account.to_string(), ask: p.ask()? })
    }))
}

pub fn login_of(text: &str) -> Option<Result<LoginLink, &'static str>> {
    let rest = text.strip_prefix(lit::PREFIX_LOGIN)?;
    Some(Parts::of(text, rest).and_then(|p| Ok(LoginLink { address: p.at_most_one("a")?.map(Parts::address).transpose()?, ask: p.ask()? })))
}

pub fn consent_of(text: &str) -> Option<Result<ConsentLink, &'static str>> {
    let rest = text.strip_prefix(lit::PREFIX_CONSENT)?;
    Some(Parts::of(text, rest).and_then(|p| {
        let (chain, address) = (Parts::whole(p.one("c")?)?, Parts::address(p.one("a")?)?);
        let (replaces, by) = (Parts::id(p.one("r")?)?, Parts::id(p.one("b")?)?);
        if replaces == by {
            return Err(WHY_FORM);
        }
        let (back, site) = p.back()?;
        Ok(ConsentLink { chain, address, replaces, by, back, site })
    }))
}

fn receipts_in(text: &str) -> Option<Vec<Vec<u8>>> {
    let all = match crate::deskops::batch::is_batch(text) {
        true => crate::deskops::batch::decode(text).ok()?,
        false => vec![eravon_link::transport::decode_receipt(text.as_bytes()).ok()?.0],
    };
    let mut out: Vec<Vec<u8>> = Vec::new();
    for b in all {
        eravon_watch::paste::terms_hash_of(&b).ok()?;
        if !out.contains(&b) {
            out.push(b);
        }
    }
    Some(out)
}

pub fn receipt_of(text: &str) -> Option<Result<ReceiptLink, &'static str>> {
    let rest = text.strip_prefix(lit::PREFIX_RECEIPT_LINK)?;
    Some(Parts::of(text, rest).and_then(|p| {
        let carried = p.one("r")?;
        let receipts = receipts_in(carried).ok_or(WHY_FORM)?;
        Ok(ReceiptLink { text: carried.to_string(), receipts })
    }))
}

pub fn pasted(text: &str) -> R<String> {
    match receipt_of(text.trim()) {
        None => Ok(text.to_string()),
        Some(Ok(l)) => Ok(l.text),
        Some(Err(why)) => Err(Fault::Named { name: E_RECEIPT_LINK_FORM, why: why.to_string() }),
    }
}

pub fn prove_text(l: &ProveLink) -> String {
    format!("{}\nsite:{}\naccount:{}\naddress:{}\n{}", lit::TEXT_ADDRESS, l.ask.site, l.account, l.address, l.ask.tail())
}

pub fn login_text(l: &LoginLink, address: &str) -> String {
    format!("{}\nsite:{}\naddress:{}\n{}", lit::TEXT_LOGIN, l.ask.site, address.to_ascii_lowercase(), l.ask.tail())
}

pub fn prove_back(l: &ProveLink, sig: &str) -> String {
    back::with_query(&l.ask.back, &[(lit::BACK_STATUS, lit::BACK_PROVED.to_string()), (lit::BACK_ADDRESS, l.address.clone()), (lit::BACK_PROOF, sig.to_string())])
}

pub fn login_back(l: &LoginLink, address: &str, seat: Seat, sig: &str) -> String {
    back::with_query(&l.ask.back, &[(lit::BACK_STATUS, lit::BACK_LOGIN.to_string()), (lit::BACK_ADDRESS, address.to_ascii_lowercase()), (lit::BACK_SEAT, seat.word().to_string()), (lit::BACK_PROOF, sig.to_string())])
}

pub fn consent_back(l: &ConsentLink, tx: &str) -> String {
    back::with_query(&l.back, &[(lit::BACK_STATUS, lit::BACK_CONSENT_SENT.to_string()), (lit::BACK_TX, tx.to_ascii_lowercase())])
}

pub fn consent_dropped(l: &ConsentLink) -> String {
    back::with_query(&l.back, &[(lit::BACK_STATUS, lit::BACK_CONSENT_CANCELLED.to_string())])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub address: String,
    pub owner: String,
    pub seat: Seat,
    pub label: String,
    pub old: bool,
}

pub fn held(s: &eravon_vault::session::Session) -> Vec<Held> {
    let Ok(v) = s.vault() else { return Vec::new() };
    let mut out: Vec<Held> = Vec::new();
    for i in &v.identities {
        for (n, k) in eravon_vault::store::keys_of(s.data(), &i.address).unwrap_or_else(|_| vec![i.address.clone()]).into_iter().enumerate() {
            if out.iter().any(|h| h.address.eq_ignore_ascii_case(&k)) || !has_key(s, &k) {
                continue;
            }
            out.push(Held { address: k.to_ascii_lowercase(), owner: i.address.to_ascii_lowercase(), seat: i.seat, label: i.label.clone(), old: n > 0 });
        }
    }
    out
}

fn has_key(s: &eravon_vault::session::Session, address: &str) -> bool {
    s.key_for(address).map(|mut k| k.iter_mut().for_each(|b| *b = 0)).is_ok()
}

pub fn signed(s: &eravon_vault::session::Session, address: &str, text: &str) -> R<String> {
    let sig = s.sign_text_for(address, text).map(|b| eravon::hexfmt::encode(&b)).map_err(crate::home::down)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let _ = eravon_vault::store::change_identity(s.data(), address, |t| t.note_signed_out(address, now));
    Ok(sig)
}

pub const IS_PROVE_SAYS: (&str, &str) = ("这是地址证明链接,请直接点开或用 address-prove", "This is an address proof link; open it, or use address-prove");
pub const IS_LOGIN_SAYS: (&str, &str) = ("这是登录链接,请直接点开或用 login-sign", "This is a sign-in link; open it, or use login-sign");
pub const IS_CONSENT_SAYS: (&str, &str) = ("这是同意链接,请直接点开或用 consent-send", "This is a consent link; open it, or use consent-send");
pub const IS_RECEIPT_SAYS: (&str, &str) = ("这是开案链接,请直接点开或用 seller-receipt-paste", "This is a case-opening link; open it, or use seller-receipt-paste");

pub fn not_web(text: &str) -> R<()> {
    let t = text.trim();
    let named = |name: &'static str, w: (&'static str, &'static str)| Err(Fault::Named { name, why: crate::out::Said::Words(w.0, w.1).text().to_string() });
    let kinds = [(lit::PREFIX_PROVE, E_LINK_IS_PROVE, IS_PROVE_SAYS), (lit::PREFIX_LOGIN, E_LINK_IS_LOGIN, IS_LOGIN_SAYS), (lit::PREFIX_CONSENT, E_LINK_IS_CONSENT, IS_CONSENT_SAYS), (lit::PREFIX_RECEIPT_LINK, E_LINK_IS_RECEIPT, IS_RECEIPT_SAYS)];
    kinds.into_iter().find(|(p, ..)| t.starts_with(p)).map_or(Ok(()), |(_, name, says)| named(name, says))
}

pub const BY_HAND_SAYS: (&str, &str) = ("这一步要由人确认:请在 Eravon 桌面打开这条链接,或带 --passcode 在命令行里签", "A person confirms this step: open the link in the Eravon desktop, or sign on the command line with --passcode");

pub fn by_hand_says() -> &'static str {
    crate::out::Said::Words(BY_HAND_SAYS.0, BY_HAND_SAYS.1).text()
}

pub const VERBS: [&str; 2] = ["address-prove", "login-sign"];

pub fn by_hand(verb: &str) -> bool {
    VERBS.contains(&verb)
}

pub fn signs_alone(verb: &str, data: &str) -> bool {
    verb == "login-sign" && crate::home::machine_of(data).is_ok_and(|m| crate::desk::writes_alone(&m))
}

pub(super) fn link_of<L>(f: &Flags, read: impl Fn(&str) -> Option<Result<L, &'static str>>, name: &'static str) -> R<L> {
    let text = f.opt("--link").ok_or_else(|| Fault::Arg("要 --link".into()))?;
    match read(text.trim()) {
        Some(Ok(l)) => Ok(l),
        Some(Err(why)) => Err(Fault::Named { name, why: why.to_string() }),
        None => Err(Fault::Named { name, why: WHY_FORM.to_string() }),
    }
}

fn in_time(ask: &Ask, now: u64, form: &'static str, late: &'static str) -> R<()> {
    match ask.due(now) {
        Due::Open => Ok(()),
        Due::Late => Err(Fault::Named { name: late, why: ask.expires.to_string() }),
        Due::Far => Err(Fault::Named { name: form, why: ask.expires.to_string() }),
    }
}

fn answer(ask: &Ask, address: &str, account: Option<&str>, text: String, sig: String, back: String) -> Out {
    let mut v = vec![("address", Out::S(address.to_string()))];
    v.extend(account.map(|a| ("account", Out::S(a.to_string()))));
    v.extend([("back", Out::S(back)), ("expires", Out::N(ask.expires)), ("nonce", Out::S(ask.nonce.clone())), ("sig", Out::S(sig)), ("site", Out::S(ask.site.clone())), ("text", Out::S(text))]);
    crate::answer::ok(v)
}

pub fn prove(c: &crate::home::Ctx, f: &Flags) -> R<Out> {
    let l = link_of(f, prove_of, E_PROVE_LINK_FORM)?;
    in_time(&l.ask, c.now, E_PROVE_LINK_FORM, E_PROVE_EXPIRED)?;
    let s = c.session(None)?;
    eravon_vault::session::need_open(&s).map_err(crate::home::down)?;
    if !held(&s).iter().any(|h| h.address == l.address) {
        return Err(Fault::Named { name: E_PROVE_NOT_HELD, why: l.address });
    }
    let text = prove_text(&l);
    let sig = signed(&s, &l.address, &text)?;
    Ok(answer(&l.ask, &l.address, Some(&l.account), text, sig.clone(), prove_back(&l, &sig)))
}

pub fn login(c: &crate::home::Ctx, f: &Flags, seat: Seat) -> R<Out> {
    let l = link_of(f, login_of, E_LOGIN_LINK_FORM)?;
    in_time(&l.ask, c.now, E_LOGIN_LINK_FORM, E_LOGIN_EXPIRED)?;
    let who = c.who(f.one("--address")).map_err(|e| if f.one("--address").is_some() { Fault::Named { name: E_LOGIN_NOT_HELD, why: f.one("--address").unwrap_or_default().to_string() } } else { e })?;
    let s = c.session(None)?;
    eravon_vault::session::need_open(&s).map_err(crate::home::down)?;
    let Some(h) = held(&s).into_iter().find(|h| h.address.eq_ignore_ascii_case(&who) && h.seat == seat) else {
        return Err(Fault::Named { name: E_LOGIN_NOT_HELD, why: who });
    };
    let text = login_text(&l, &h.address);
    let sig = signed(&s, &h.address, &text)?;
    Ok(answer(&l.ask, &h.address, None, text, sig.clone(), login_back(&l, &h.address, h.seat, &sig)))
}
