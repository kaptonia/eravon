use eravon_chain::endpoints::Table;
use eravon_chain::transport::Transport;
use eravon_standard as a1;
use eravon_terms::u256::U256;

pub type Why = (String, String);

fn a1w(f: a1::fault::Fault) -> Why {
    (f.name(), f.detail())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub fund: String,
    pub bound: bool,
    pub balance: U256,
    pub allowance: U256,
    pub available: U256,
    pub agreement: &'static str,
}

impl State {
    pub fn orders(&self, d: &U256) -> Option<U256> {
        if d.is_zero() { None } else { Some(floor_div(&self.available, d)) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cover {
    Short { deposit: U256, token: String, decimals: Option<u64>, fund: String, allowance: U256, balance: U256, lacks: Lacks },
    Unread(Why),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lacks {
    pub vault: bool,
    pub registration: bool,
    pub balance: Option<U256>,
    pub allowance: Option<U256>,
    pub moved: bool,
}

impl Lacks {
    pub fn of(need: &U256, s: &State) -> Lacks {
        let gap = |have: &U256| (have.cmp_u(need) == std::cmp::Ordering::Less).then(|| need.overflowing_sub(have).0);
        Lacks { vault: false, registration: !s.bound, balance: gap(&s.balance), allowance: gap(&s.allowance), moved: false }
    }

    pub fn nothing(&self) -> bool {
        *self == Lacks::default()
    }

    pub fn money(&self) -> bool {
        self.vault || self.balance.is_some() || self.allowance.is_some()
    }

    pub fn words(&self) -> Vec<&'static str> {
        [(self.vault, "vault"), (self.registration, "registration"), (self.balance.is_some(), "balance"), (self.allowance.is_some(), "allowance"), (self.moved, "standard")].into_iter().filter(|(on, _)| *on).map(|(_, w)| w).collect()
    }
}

pub fn least(fees: &[crate::resolve::Fee]) -> Option<(U256, String, Option<u64>)> {
    fees.iter().filter_map(|f| f.priced.as_ref().ok().map(|q| (q.deposit, f.token.clone(), f.decimals))).min_by(|a, b| a.0.cmp_u(&b.0))
}

pub fn judged(need: U256, token: String, decimals: Option<u64>, read: Result<Option<State>, Why>, former: impl FnOnce(&State) -> bool) -> Option<Cover> {
    let (lacks, fund, allowance, balance) = match read {
        Err(w) => return Some(Cover::Unread(w)),
        Ok(_) if need.is_zero() => return None,
        Ok(None) => (Lacks { vault: true, ..Lacks::default() }, String::new(), U256::ZERO, U256::ZERO),
        Ok(Some(s)) => {
            let lacks = Lacks::of(&need, &s);
            let moved = (lacks.registration || lacks.allowance.is_some()) && former(&s);
            (Lacks { moved, ..lacks }, s.fund, s.allowance, s.balance)
        }
    };
    (!lacks.nothing()).then_some(Cover::Short { deposit: need, token, decimals, fund, allowance, balance, lacks })
}

pub fn cover(c: &crate::goods::Ctx<'_>, sv: &crate::goods::Saved) -> Option<Cover> {
    if sv.company_refused.is_some() {
        return None;
    }
    let (need, token, decimals) = least(&sv.resolved.fees)?;
    let fund = eravon_payways::ways::read(c.data, c.me).map(|w| w.fund).unwrap_or_default();
    let read = if fund.trim().is_empty() {
        Ok(None)
    } else {
        c.route.as_ref().map_err(Clone::clone).and_then(|(t, table)| state(t, table, eravon_literals::constants::STANDARD_TABLE.logic, c.me, &fund, &token).map(Some))
    };
    judged(need, token.clone(), decimals, read, |s| c.route.as_ref().is_ok_and(|(t, table)| on_former(s, &formers(t, table, c.me, &s.fund, &token))))
}

pub fn need_all(svs: &[&crate::goods::Saved]) -> Option<(U256, String, Option<u64>)> {
    let mut sum = U256::ZERO;
    let mut coin: Option<(String, Option<u64>)> = None;
    for sv in svs.iter().filter(|s| s.company_refused.is_none()) {
        let Some((d, token, decimals)) = least(&sv.resolved.fees) else { continue };
        if coin.as_ref().is_some_and(|(t, _)| !t.eq_ignore_ascii_case(&token)) {
            return None;
        }
        coin.get_or_insert((token, decimals));
        sum = sum.overflowing_add(&d).0;
    }
    coin.map(|(t, d)| (sum, t, d))
}

pub fn cover_all(c: &crate::goods::Ctx<'_>, svs: &[&crate::goods::Saved]) -> Option<Cover> {
    let (need, token, decimals) = need_all(svs)?;
    let fund = eravon_payways::ways::read(c.data, c.me).map(|w| w.fund).unwrap_or_default();
    let read = if fund.trim().is_empty() {
        Ok(None)
    } else {
        c.route.as_ref().map_err(Clone::clone).and_then(|(t, table)| state(t, table, eravon_literals::constants::STANDARD_TABLE.logic, c.me, &fund, &token).map(Some))
    };
    judged(need, token.clone(), decimals, read, |s| c.route.as_ref().is_ok_and(|(t, table)| on_former(s, &formers(t, table, c.me, &s.fund, &token))))
}

pub fn stands(available: &U256, ds: &[U256]) -> usize {
    let mut left = *available;
    for (i, d) in ds.iter().enumerate() {
        if left.cmp_u(d) == std::cmp::Ordering::Less {
            return i;
        }
        left = left.overflowing_sub(d).0;
    }
    ds.len()
}

fn floor_div(n: &U256, d: &U256) -> U256 {
    let one = U256::from_u64(1);
    let (mut q, mut r) = (U256::from_u64(0), U256::from_u64(0));
    for i in (0..256).rev() {
        let (mut r2, over) = r.overflowing_add(&r);
        if n.bit(i) {
            r2 = r2.overflowing_add(&one).0;
        }
        q = q.overflowing_add(&q).0;
        if over || r2.cmp_u(d) != std::cmp::Ordering::Less {
            r2 = r2.overflowing_sub(d).0;
            q = q.overflowing_add(&one).0;
        }
        r = r2;
    }
    q
}

pub fn state<T: Transport>(t: &T, table: &Table, logic: &str, seller: &str, fund: &str, token: &str) -> Result<State, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let fund = fund.to_ascii_lowercase();
    a1::chain::ahead_fund(t, table, logic, seller, &fund, token);
    let (bound, a0) = if fund.eq_ignore_ascii_case(seller) {
        (true, "agreed")
    } else {
        let r = a1::chain::funds(t, table, logic, seller, &fund).map_err(a1w)?;
        (r.value, r.agreement)
    };
    let b = a1::chain::erc20_balance(t, table, token, &fund).map_err(a1w)?;
    let a = a1::chain::erc20_allowance(t, table, token, &fund, logic).map_err(a1w)?;
    let (balance, allowance) = (U256::from_be(&b.value), U256::from_be(&a.value));
    let available = if balance.cmp_u(&allowance) == std::cmp::Ordering::Less { balance } else { allowance };
    let agreement = if [a0, b.agreement, a.agreement].contains(&"single") { "single" } else { "agreed" };
    Ok(State { fund, bound, balance, allowance, available, agreement })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Former {
    pub logic: String,
    pub bound: Option<bool>,
    pub allowance: Option<U256>,
}

impl Former {
    pub fn given(&self) -> bool {
        self.allowance.is_none_or(|a| !a.is_zero())
    }
}

pub fn former<T: Transport>(t: &T, table: &Table, logic: &str, seller: &str, fund: &str, token: &str) -> Former {
    let bound = if fund.eq_ignore_ascii_case(seller) { Some(false) } else { registered(t, table, logic, seller, fund) };
    let allowance = a1::chain::erc20_allowance(t, table, token, fund, logic).ok().map(|r| U256::from_be(&r.value));
    Former { logic: logic.to_ascii_lowercase(), bound, allowance }
}

pub fn formers<T: Transport>(t: &T, table: &Table, seller: &str, fund: &str, token: &str) -> Vec<Former> {
    let rows = eravon_literals::constants::past_rows(table.on).iter().filter(|r| r.shape.reads_as_current());
    rows.map(|r| former(t, table, r.logic, seller, fund, token)).filter(|f| f.bound != Some(false) || f.given()).collect()
}

pub fn on_former(s: &State, formers: &[Former]) -> bool {
    formers.iter().any(|f| f.bound == Some(true) && !s.bound || s.allowance.is_zero() && f.allowance.is_some_and(|a| !a.is_zero()))
}

pub fn elsewhere(data: &str, seller: &str) -> Option<String> {
    let ways = eravon_payways::ways::read(data, seller).ok()?;
    let fund = ways.fund.to_ascii_lowercase();
    (!ways.own && !fund.is_empty() && !fund.eq_ignore_ascii_case(seller)).then_some(fund)
}

pub fn registered<T: Transport>(t: &T, table: &Table, logic: &str, seller: &str, fund: &str) -> Option<bool> {
    a1::chain::funds(t, table, logic, seller, fund).ok().map(|r| r.value)
}

pub const E_FORMER_OWED: &str = "E_P7_FORMER_OWED";
pub const E_GOODS_FUND_SELLER: &str = "E_GOODS_FUND_SELLER";

pub fn setup(logic: &str, token: &str, seller: &str, fund: &str, amount: &U256, allowance: &U256, bound: bool, from: &str) -> Result<Vec<a1::call::Call>, Why> {
    if !from.eq_ignore_ascii_case(fund) {
        return Err(("E_GOODS_FUND_FROM".into(), format!("金库那两笔由金库 {fund} 自己发,不是 {from}")));
    }
    let mut out = Vec::new();
    if allowance != amount {
        if !allowance.is_zero() && !amount.is_zero() {
            out.push(a1::call::erc20_approve(token, logic, &[0u8; 32]).map_err(a1w)?);
        }
        out.push(a1::call::erc20_approve(token, logic, &amount.to_be()).map_err(a1w)?);
    }
    if !bound && !fund.eq_ignore_ascii_case(seller) {
        out.push(a1::call::accept_funding(logic, seller).map_err(a1w)?);
    }
    Ok(out)
}

pub fn binding_from(logic: &str, seller_keys: &[String], from: &str, seller: &str) -> Result<a1::call::Call, Why> {
    if seller_keys.iter().any(|k| k.eq_ignore_ascii_case(from)) {
        return Err((E_GOODS_FUND_SELLER.into(), "卖家钥不发 acceptFunding:它会把卖家钥所持的押金绑给别人的案子;由金库发".into()));
    }
    a1::call::accept_funding(logic, seller).map_err(a1w)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    LargeDeposit { deposit: U256, amount: U256 },
    NewStandard { logic: String },
}

impl Hint {
    pub fn word(&self) -> &'static str {
        match self {
            Hint::LargeDeposit { .. } => "largeDeposit",
            Hint::NewStandard { .. } => "newStandard",
        }
    }
    pub fn say(&self) -> String {
        match self {
            Hint::LargeDeposit { deposit, amount } => format!("每单押金 {} 不小于货款 {}:开着「允许买家自付 Gas 开案」,任一买家开案都从金库拉这笔押金", deposit.to_dec(), amount.to_dec()),
            Hint::NewStandard { logic } => format!("标准已换代(现行逻辑合约 {logic}):金库要对新合约重新授权、重新登记"),
        }
    }
}

pub fn large_deposit(deposit: &U256, amount: &U256, buyer_may_open: bool) -> Option<Hint> {
    (buyer_may_open && deposit.cmp_u(amount) != std::cmp::Ordering::Less).then(|| Hint::LargeDeposit { deposit: *deposit, amount: *amount })
}

pub fn new_standard(doc_logic: &str) -> Option<Hint> {
    (!doc_logic.eq_ignore_ascii_case(eravon_literals::constants::STANDARD_TABLE.logic)).then(moved)
}

pub fn moved() -> Hint {
    Hint::NewStandard { logic: eravon_literals::constants::STANDARD_TABLE.logic.to_ascii_lowercase() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOGIC: &str = "0x00000000000000000000000000000000000000c1";
    const TOKEN: &str = "0x00000000000000000000000000000000000000c2";
    const SELLER: &str = "0x00000000000000000000000000000000000000c3";
    const FUND: &str = "0x00000000000000000000000000000000000000c4";

    fn held(balance: u64, allowance: u64) -> State {
        let (b, a) = (U256::from_u64(balance), U256::from_u64(allowance));
        State { fund: FUND.into(), bound: true, balance: b, allowance: a, available: if b.cmp_u(&a) == std::cmp::Ordering::Less { b } else { a }, agreement: "agreed" }
    }

    fn short(deposit: u64, balance: u64, allowance: u64, fund: &str) -> Option<Cover> {
        let gap = |have: u64| (have < deposit && !fund.is_empty()).then(|| U256::from_u64(deposit - have));
        let lacks = Lacks { vault: fund.is_empty(), registration: false, balance: gap(balance), allowance: gap(allowance), moved: false };
        Some(Cover::Short { deposit: U256::from_u64(deposit), token: TOKEN.into(), decimals: Some(6), fund: fund.into(), allowance: U256::from_u64(allowance), balance: U256::from_u64(balance), lacks })
    }

    #[test]
    fn the_deposit_read_names_what_is_short_and_never_answers_enough_when_it_could_not_read() {
        let need = U256::from_u64(300);
        let judge = |read| judged(need, TOKEN.into(), Some(6), read, |_| false);
        assert_eq!(judge(Ok(Some(held(500, 500)))), None, "enough: nothing is said");
        assert_eq!(judge(Ok(Some(held(300, 300)))), None, "exactly the least deposit is enough");
        assert_eq!(judge(Ok(Some(held(500, 299)))), short(300, 500, 299, FUND), "victim: a seller whose vault approved too little, told only when a buyer's link is refused");
        assert_eq!(judge(Ok(Some(held(299, 500)))), short(300, 299, 500, FUND), "the balance short is named the same way");
        assert_eq!(judge(Ok(None)), short(300, 0, 0, ""), "no deposit vault set: nothing is there");
        assert_eq!(judged(U256::ZERO, TOKEN.into(), Some(6), Ok(None), |_| false), None, "no deposit needed");
        assert_eq!(judge(Err(("E_CHAIN_TRANSPORT".into(), "节点不答".into()))), Some(Cover::Unread(("E_CHAIN_TRANSPORT".into(), "节点不答".into()))), "victim: a seller told nothing when the vault could not be read, as if it were enough");
    }

    #[test]
    fn what_is_missing_is_named_and_counted_from_what_is_there() {
        let need = U256::from_u64(300);
        let lacks = |s: State| match judged(need, TOKEN.into(), Some(6), Ok(Some(s)), |_| false) {
            Some(Cover::Short { lacks, .. }) => lacks,
            _ => Lacks::default(),
        };
        let only_allowance = lacks(held(2_500, 0));
        assert_eq!((only_allowance.words(), only_allowance.allowance), (vec!["allowance"], Some(need)), "victim: a seller with USDC and no allowance, who sends in more USDC and still cannot publish");
        assert_eq!(lacks(held(200, 500)).balance, Some(U256::from_u64(100)), "victim: a seller told the whole deposit is missing when a third of it is");
        assert_eq!(lacks(held(0, 0)).words(), vec!["balance", "allowance"]);
        assert_eq!(lacks(State { bound: false, ..held(500, 500) }).words(), vec!["registration"], "victim: a seller whose vault holds enough and whose cases cannot open");
    }

    #[test]
    fn a_vault_approved_for_the_last_contract_alone_is_told_the_standard_moved() {
        let former = |bound: bool, n: u64| Former { logic: LOGIC.into(), bound: Some(bound), allowance: Some(U256::from_u64(n)) };
        let need = U256::from_u64(300);
        let told = |s: State, f: Vec<Former>| match judged(need, TOKEN.into(), Some(6), Ok(Some(s)), |s| on_former(s, &f)) {
            Some(Cover::Short { lacks, .. }) => lacks.words(),
            _ => Vec::new(),
        };
        assert_eq!(told(held(500, 0), vec![former(false, 500)]), vec!["allowance", "standard"], "victim: a seller whose vault was approved long ago, told only that an allowance is missing");
        assert_eq!(told(State { bound: false, ..held(500, 500) }, vec![former(true, 0)]), vec!["registration", "standard"]);
        assert_eq!(told(held(500, 0), Vec::new()), vec!["allowance"], "a vault never approved is not told of a contract it never used");
        assert_eq!(told(held(100, 500), vec![former(true, 500)]), vec!["balance"], "approved again already: only the balance is short");
    }

    #[test]
    fn each_chain_of_a_product_answers_its_own_deposit() {
        let need = U256::from_u64(300);
        let on_one = judged(need, TOKEN.into(), Some(6), Ok(Some(held(500, 500))), |_| false);
        let on_two = judged(need, TOKEN.into(), Some(6), Ok(Some(held(500, 100))), |_| false);
        assert_eq!((on_one, on_two), (None, short(300, 500, 100, FUND)), "victim: a seller of a two-chain product told the other chain's vault is short, or not told this one's");
    }

    #[test]
    fn the_setup_is_the_vaults_own_two_steps() {
        let n = U256::from_u64(500);
        let sel = |c: &a1::call::Call| c.data[..4].to_vec();
        let approve = a1::sol::ERC20_APPROVE.selector().to_vec();
        let accept = a1::sol::ACCEPT_FUNDING.selector().to_vec();
        let got = setup(LOGIC, TOKEN, SELLER, FUND, &n, &U256::from_u64(0), false, FUND).unwrap();
        assert_eq!(got.iter().map(sel).collect::<Vec<_>>(), vec![approve.clone(), accept.clone()]);
        assert_eq!((got[0].to.as_str(), got[1].to.as_str()), (TOKEN, LOGIC), "直发币与逻辑合约,不经中介");
        let got = setup(LOGIC, TOKEN, SELLER, FUND, &n, &U256::from_u64(7), true, FUND).unwrap();
        assert_eq!(got.iter().map(sel).collect::<Vec<_>>(), vec![approve.clone(), approve.clone()], "先 0 后 n");
        assert!(setup(LOGIC, TOKEN, SELLER, FUND, &n, &n, true, FUND).unwrap().is_empty());
        assert!(setup(LOGIC, TOKEN, SELLER, SELLER, &n, &n, false, SELLER).unwrap().is_empty(), "金库即卖家钥:不登记");
        assert_eq!(setup(LOGIC, TOKEN, SELLER, FUND, &n, &n, false, SELLER).unwrap_err().0, "E_GOODS_FUND_FROM");
        assert_eq!(binding_from(LOGIC, &[SELLER.into()], SELLER, SELLER).unwrap_err().0, E_GOODS_FUND_SELLER);
        assert!(binding_from(LOGIC, &[SELLER.into()], FUND, SELLER).is_ok());
        let s = State { fund: FUND.into(), bound: true, balance: U256::from_u64(1_480), allowance: n, available: n, agreement: "agreed" };
        assert_eq!(s.orders(&U256::from_u64(132)), Some(U256::from_u64(3)));
        assert_eq!(s.orders(&U256::from_u64(0)), None);
        assert_eq!(floor_div(&U256::MAX, &U256::from_u64(1)), U256::MAX);
        assert_eq!(floor_div(&U256::MAX, &U256::MAX), U256::from_u64(1));
        assert_eq!(floor_div(&U256::from_u64(131), &U256::from_u64(132)), U256::from_u64(0));
        assert_eq!(floor_div(&U256::MAX, &U256::from_u64(2)).to_dec(), "57896044618658097711785492504343953926634992332820282019728792003956564819967");
        assert!(large_deposit(&U256::from_u64(10), &U256::from_u64(10), true).is_some());
        assert!(large_deposit(&U256::from_u64(10), &U256::from_u64(10), false).is_none());
        assert!(large_deposit(&U256::from_u64(9), &U256::from_u64(10), true).is_none());
        let u = U256::from_u64;
        assert_eq!(stands(&u(500), &[u(150), u(200), u(150)]), 3);
        assert_eq!(stands(&u(499), &[u(150), u(200), u(150)]), 2);
        assert_eq!(stands(&u(100), &[u(150), u(50)]), 0, "头一单不够就停:开案按次序走,后面的小单不越过它");
        assert_eq!(stands(&u(0), &[]), 0);
    }
}
