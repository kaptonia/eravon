use crate::settings::Identity;
use crate::vault::Seat;
use eravon_literals::json::In;

pub const MEMBER: &str = "bound";
pub const E_BOUND_ADDRESS: &str = "E_BOUND_ADDRESS";
pub const E_BOUND_CHAIN: &str = "E_BOUND_CHAIN";
pub const E_BOUND_VERB: &str = "E_BOUND_VERB";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    pub seat: Seat,
    pub payout: String,
    pub fund: Option<String>,
    pub chains: Vec<u64>,
    pub owner: String,
    pub at: u64,
    pub wallet: String,
    pub site: String,
}

pub type No = (&'static str, String);

impl Bound {
    pub fn of(t: &Identity) -> Option<Bound> {
        let v = t.extra.iter().find(|(n, _)| n == MEMBER).map(|(_, v)| v)?;
        let s = |k: &str| v.get(k).and_then(In::as_str).map(str::to_string);
        let n = |x: &In| if let In::Int(n) = x { u64::try_from(*n).ok() } else { None };
        Some(Bound {
            seat: [Seat::Buyer, Seat::Seller].into_iter().find(|x| s("seat").as_deref() == Some(x.word()))?,
            payout: s("payout")?,
            fund: s("fund"),
            chains: v.get("chains")?.as_arr()?.iter().map(n).collect::<Option<_>>()?,
            owner: s("owner")?,
            at: n(v.get("at")?)?,
            wallet: s("wallet").unwrap_or_default(),
            site: s("site").unwrap_or_default(),
        })
    }

    pub fn put(&self, t: &mut Identity) {
        let s = |x: &str| In::Str(x.to_string());
        let n = |x: u64| In::Int(i64::try_from(x).unwrap_or(i64::MAX));
        let mut m = vec![("at".to_string(), n(self.at)), ("chains".to_string(), In::Arr(self.chains.iter().map(|c| n(*c)).collect()))];
        m.extend(self.fund.iter().map(|f| ("fund".to_string(), s(f))));
        m.extend([("owner", &self.owner), ("payout", &self.payout)].map(|(k, v)| (k.to_string(), s(v))));
        m.extend([("seat".to_string(), s(self.seat.word())), ("site".to_string(), s(&self.site)), ("wallet".to_string(), s(&self.wallet))]);
        t.extra.retain(|(k, _)| k != MEMBER);
        t.extra.push((MEMBER.to_string(), In::Obj(m)));
        t.payout = self.payout.clone();
    }

    pub fn pays(&self, payout: &str) -> Result<(), No> {
        if payout.eq_ignore_ascii_case(&self.payout) { Ok(()) } else { Err((E_BOUND_ADDRESS, self.payout.clone())) }
    }

    pub fn funds(&self, fund: &str) -> Result<(), No> {
        match &self.fund {
            Some(f) if fund.eq_ignore_ascii_case(f) => Ok(()),
            f => Err((E_BOUND_ADDRESS, f.clone().unwrap_or_default())),
        }
    }

    pub fn on(&self, chain: u64) -> Result<(), No> {
        if self.chains.contains(&chain) { Ok(()) } else { Err((E_BOUND_CHAIN, chain.to_string())) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one() -> Bound {
        Bound { seat: Seat::Seller, payout: format!("0x{}", "a5".repeat(20)), fund: Some(format!("0x{}", "b6".repeat(20))), chains: vec![10, 8453], owner: format!("0x{}", "c7".repeat(20)), at: 1_767_200_000, wallet: "https://eravon.shop.example".into(), site: "eravon.shop.example".into() }
    }

    #[test]
    fn what_was_registered_reads_back_from_the_settings_and_pays_to_it() {
        let mut t = Identity { payout: "0x00".into(), ..Identity::default() };
        one().put(&mut t);
        assert_eq!(Bound::of(&t), Some(one()));
        assert_eq!(t.payout, one().payout);
        let again = Bound { payout: format!("0x{}", "d8".repeat(20)), at: 1_767_200_001, ..one() };
        again.put(&mut t);
        assert_eq!((Bound::of(&t), t.extra.len()), (Some(again), 1), "one, and the later one");
        assert_eq!(Bound::of(&Identity::default()), None);
    }

    #[test]
    fn another_address_or_another_network_is_refused_by_name() {
        let b = one();
        let other = format!("0x{}", "ee".repeat(20));
        assert_eq!(b.pays(&b.payout.to_uppercase().replace("0X", "0x")), Ok(()));
        assert_eq!(b.pays(&other).map_err(|e| e.0), Err(E_BOUND_ADDRESS), "victim: a buyer whose refund is sent where a message in the case told his agent to send it");
        assert_eq!(b.funds(&other).map_err(|e| e.0), Err(E_BOUND_ADDRESS));
        assert_eq!((b.on(10), b.on(1).map_err(|e| e.0)), (Ok(()), Err(E_BOUND_CHAIN)));
    }
}
