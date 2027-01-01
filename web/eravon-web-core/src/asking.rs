use crate::fmt::due;
use crate::say::{maybe, obj, str_of, text};
use crate::site::Site;
use crate::web::{Args, Go, How, Reply, Standing, Trouble, Web};
use eravon_buyer::deskops::ask::{self, Due, LoginLink, ProveLink};
use eravon_dispute::complaint::personal_digest;
use eravon_literals::json::{Out, Raw};
use eravon_literals::literals as lit;
use eravon_store::vault::Seat;

pub const PAGES: [&str; 2] = ["ask-login", "ask-prove"];
pub const E_BACK_NOT_LISTED: &str = "E_WEB_BACK_NOT_LISTED";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Login(LoginLink),
    Prove(ProveLink),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Sought {
    #[default]
    Nothing,
    Bad(&'static str, String),
    Is(Kind),
}

impl Kind {
    fn ask(&self) -> &ask::Ask {
        match self {
            Kind::Login(l) => &l.ask,
            Kind::Prove(l) => &l.ask,
        }
    }

    fn address(&self) -> Option<&str> {
        match self {
            Kind::Login(l) => l.address.as_deref(),
            Kind::Prove(l) => Some(&l.address),
        }
    }

    fn names(&self) -> (&'static str, &'static str, &'static str) {
        match self {
            Kind::Login(_) => (ask::E_LOGIN_LINK_FORM, ask::E_LOGIN_EXPIRED, ask::E_LOGIN_NOT_HELD),
            Kind::Prove(_) => (ask::E_PROVE_LINK_FORM, ask::E_PROVE_EXPIRED, ask::E_PROVE_NOT_HELD),
        }
    }

    pub fn words(&self, me: &str) -> String {
        match self {
            Kind::Login(l) => ask::login_text(l, me),
            Kind::Prove(l) => ask::prove_text(l),
        }
    }

    pub fn back(&self, me: &str, sig: &str) -> String {
        match self {
            Kind::Login(l) => ask::login_back(l, me, Seat::Buyer, sig),
            Kind::Prove(l) => ask::prove_back(l, sig),
        }
    }
}

impl Sought {
    pub fn read(entry: Option<&Raw>) -> Sought {
        let Some(q) = entry.and_then(|e| str_of(e, "query")) else { return Sought::Nothing };
        let parts: Vec<&str> = q.trim_start_matches('?').split('&').collect();
        let kinds: Vec<&str> = parts.iter().filter_map(|p| p.strip_prefix("ask=")).collect();
        let rest = parts.iter().filter(|p| !p.starts_with("ask=")).copied().collect::<Vec<_>>().join("&");
        let bad = |name| move |why: &str| Sought::Bad(name, why.to_string());
        match kinds.as_slice() {
            [] => Sought::Nothing,
            ["login"] => match ask::login_of(&format!("{}{rest}", lit::PREFIX_LOGIN)) {
                Some(Ok(l)) => Sought::Is(Kind::Login(l)),
                other => bad(ask::E_LOGIN_LINK_FORM)(other.and_then(Result::err).unwrap_or(ask::WHY_FORM)),
            },
            ["prove"] => match ask::prove_of(&format!("{}{rest}", lit::PREFIX_PROVE)) {
                Some(Ok(l)) => Sought::Is(Kind::Prove(l)),
                other => bad(ask::E_PROVE_LINK_FORM)(other.and_then(Result::err).unwrap_or(ask::WHY_FORM)),
            },
            _ => bad(ask::E_LOGIN_LINK_FORM)(ask::WHY_FORM),
        }
    }
}

impl Web {
    pub(crate) fn ask_page(&self) -> Option<&'static str> {
        match &self.sought {
            Sought::Nothing => None,
            Sought::Bad(ask::E_PROVE_LINK_FORM, _) | Sought::Is(Kind::Prove(_)) => Some(PAGES[1]),
            _ => Some(PAGES[0]),
        }
    }

    pub(crate) fn ask_waits(&self) -> Option<(&'static str, String)> {
        let Sought::Is(k) = &self.sought else { return None };
        Some((if matches!(k, Kind::Login(_)) { "login" } else { "prove" }, k.ask().site.clone()))
    }

    fn sign_stop(&self) -> Option<(&'static str, &'static str, String)> {
        let k = match &self.sought {
            Sought::Nothing => return Some(("bad", ask::E_LOGIN_LINK_FORM, ask::WHY_FORM.into())),
            Sought::Bad(name, why) => return Some(("bad", name, why.clone())),
            Sought::Is(k) => k,
        };
        let (form, late, held) = k.names();
        match k.ask().due(self.secs()) {
            Due::Late => return Some(("expired", late, k.ask().expires.to_string())),
            Due::Far => return Some(("bad", form, k.ask().expires.to_string())),
            Due::Open => {}
        }
        if !self.site.as_ref().is_some_and(|s: &Site| s.goes_back_to(&k.ask().back)) {
            return Some(("stranger", E_BACK_NOT_LISTED, k.ask().site.clone()));
        }
        let told = self.standing() == Standing::Open || !self.has_market();
        if self.standing() != Standing::Absent && told && k.address().zip(self.address()).is_some_and(|(a, me)| !a.eq_ignore_ascii_case(&me)) {
            if k.address().is_some_and(|a| self.is_ours(a)) {
                return Some(("grok-key", held, k.address().unwrap_or_default().to_string()));
            }
            return Some(("not-held", held, k.address().unwrap_or_default().to_string()));
        }
        None
    }

    pub(crate) fn sign_sub(&self) -> &'static str {
        if self.signed_back.is_some() {
            return "back";
        }
        if let Some((sub, ..)) = self.sign_stop() {
            return sub;
        }
        match self.standing() {
            Standing::Absent => "no-wallet",
            Standing::Open => "",
            _ => "locked",
        }
    }

    pub(crate) fn signs_in(&mut self, here: &str, name: &str, args: &Raw) -> Option<Go> {
        let page = self.ask_page().filter(|p| *p == here)?;
        match name {
            "web-answer" if str_of(args, "v").as_deref() == Some("go") && self.signed_back.is_none() => {
                let sub = self.sign_sub();
                if let Some((_, code, why)) = self.sign_stop() {
                    return Some(Go::Done(self.go(page, sub, How::Replace, Args::default()).trouble(Trouble::new(code, why))));
                }
                let Sought::Is(k) = self.sought.clone() else { return None };
                let Some((me, key)) = self.address().zip(self.buyer_key()).filter(|_| sub.is_empty()) else {
                    return Some(Go::Done(self.go(page, sub, How::Replace, Args::default()).failed()));
                };
                let me = me.to_ascii_lowercase();
                match eravon_terms::sig::sign_secp256k1(&key.bytes(), &personal_digest(k.words(&me).as_bytes())) {
                    Some((sig, by)) if by.eq_ignore_ascii_case(&me) => {
                        self.signed_back = Some(k.back(&me, &sig));
                        Some(Go::Done(self.go(page, "back", How::Replace, Args::default())))
                    }
                    _ => Some(Go::Done(Reply::stay().trouble(Trouble::new(k.names().2, me)))),
                }
            }
            "ask-return" => {
                let url = self.signed_back.take()?;
                self.sought = Sought::Nothing;
                Some(Go::Done(Reply { leave: Some(url), ..Reply::stay() }))
            }
            "web-back-site" => {
                let home = self.site.as_ref().and_then(|s| s.home.clone());
                (self.sought, self.signed_back) = (Sought::Nothing, None);
                Some(Go::Done(Reply { leave: home, ..Reply::stay() }))
            }
            _ => None,
        }
    }

    pub(crate) fn sign_fields(&self) -> Vec<(&'static str, Out)> {
        let Sought::Is(k) = &self.sought else { return vec![("ask", Out::Null)] };
        let addr = k.address().map(str::to_string).or_else(|| self.address()).map(|a| a.to_ascii_lowercase());
        let account = if let Kind::Prove(l) = k { Some(l.account.clone()) } else { None };
        vec![("ask", obj(vec![("account", maybe(account, text)), ("addr", maybe(addr, text)), ("grok", Out::B(self.grok_held())), ("site", text(k.ask().site.clone())), ("until", due(k.ask().expires, self.secs()))]))]
    }
}
