use crate::deskops::back;
use eravon_literals::literals as lit;
use eravon_store::vault::Seat;

pub const E_PROVE_LINK_FORM: &str = "E_PROVE_LINK_FORM";
pub const E_PROVE_EXPIRED: &str = "E_PROVE_EXPIRED";
pub const E_PROVE_NOT_HELD: &str = "E_PROVE_NOT_HELD";
pub const E_LOGIN_LINK_FORM: &str = "E_LOGIN_LINK_FORM";
pub const E_LOGIN_EXPIRED: &str = "E_LOGIN_EXPIRED";
pub const E_LOGIN_NOT_HELD: &str = "E_LOGIN_NOT_HELD";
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

pub struct Parts<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Parts<'a> {
    pub fn of(text: &'a str, rest: &'a str) -> Result<Parts<'a>, &'static str> {
        if !text.is_ascii() || text.len() > LINK_MAX {
            return Err(WHY_FORM);
        }
        Ok(Parts(rest.split('&').map(|p| p.split_once('=').unwrap_or((p, ""))).collect()))
    }

    pub fn at_most_one(&self, k: &str) -> Result<Option<&'a str>, &'static str> {
        let mut found = self.0.iter().filter(|(x, _)| *x == k).map(|(_, v)| *v);
        match (found.next(), found.next()) {
            (one, None) => Ok(one),
            _ => Err(WHY_FORM),
        }
    }

    pub fn one(&self, k: &str) -> Result<&'a str, &'static str> {
        self.at_most_one(k)?.ok_or(WHY_FORM)
    }

    pub fn address(v: &str) -> Result<String, &'static str> {
        let fits = v.len() == 42 && v.starts_with("0x") && v[2..].bytes().all(|b| b.is_ascii_hexdigit());
        fits.then(|| v.to_ascii_lowercase()).ok_or(WHY_FORM)
    }

    pub fn ask(&self) -> Result<Ask, &'static str> {
        let nonce = self.one("n")?;
        if !(16..=64).contains(&nonce.len()) || !nonce.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(WHY_FORM);
        }
        let expires = Parts::whole(self.one("x")?)?;
        let (back, site) = self.back()?;
        Ok(Ask { nonce: nonce.to_string(), expires, back, site })
    }

    pub fn whole(v: &str) -> Result<u64, &'static str> {
        let fits = (1..=12).contains(&v.len()) && !v.starts_with('0') && v.bytes().all(|b| b.is_ascii_digit());
        fits.then(|| v.parse().ok()).flatten().ok_or(WHY_FORM)
    }

    pub fn id(v: &str) -> Result<String, &'static str> {
        let fits = v.len() == 66 && v.starts_with("0x") && v[2..].bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        fits.then(|| v.to_string()).ok_or(WHY_FORM)
    }

    pub fn back(&self) -> Result<(String, String), &'static str> {
        let back = String::from_utf8(eravon_terms::form::b64url_decode(self.one("back")?).ok_or(WHY_FORM)?).map_err(|_| WHY_FORM)?;
        let site = site_of(&back)?;
        Ok((back, site))
    }
}

pub fn site_of(url: &str) -> Result<String, &'static str> {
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
