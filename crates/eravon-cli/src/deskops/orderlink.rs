pub const E_ORDER_LINK_FORM: &str = "E_ORDER_LINK_FORM";
pub const E_ORDER_LINK_CHAIN: &str = "E_ORDER_LINK_CHAIN";
pub const E_LINK_IS_ORDER: &str = "E_LINK_IS_ORDER";
pub const ORDER_LINK_MAX: usize = 256;
pub const ORDER_TABS: [&str; 6] = ["overview", "delivery", "dispute", "record", "fee", "messages"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderLink {
    pub instance: String,
    pub chain: u64,
    pub seat: Option<eravon_store::vault::Seat>,
    pub tab: Option<String>,
}

pub const IS_ORDER_SAYS: &str = "这是订单链接,请用 buyer-show --instance 或 seller-order-show 查看这一单";

pub fn not_order(text: &str) -> Result<(), crate::fault::Fault> {
    match text.trim().starts_with(eravon_literals::literals::PREFIX_ORDER) {
        true => Err(crate::fault::Fault::Named { name: E_LINK_IS_ORDER, why: IS_ORDER_SAYS.into() }),
        false => Ok(()),
    }
}

pub const ORDER_LINK_VERB: &str = "order-link-read";

pub fn run(_a: &crate::args::Args) -> crate::out::Answer {
    let argv: Vec<String> = std::env::args_os().skip(1).map(|x| x.to_string_lossy().into_owned()).collect();
    let f = crate::shared::Flags::read(argv.get(1..).unwrap_or_default()).unwrap_or_else(|m| crate::verbwire::misused(m, &argv));
    crate::verbwire::answer_of(&crate::answer::answer(order_link_read(&f), |x| x))
}

pub fn order_link_read(f: &crate::shared::Flags) -> Result<eravon_literals::json::Out, crate::fault::Fault> {
    use eravon_literals::json::Out;
    let text = f.opt("--link").ok_or_else(|| crate::fault::Fault::Arg("要 --link".into()))?;
    let l = match order_of(text.trim()) {
        Some(Ok(l)) => l,
        _ => return Err(crate::fault::Fault::Named { name: E_ORDER_LINK_FORM, why: format!("不是可读的订单链接:{}", text.trim()) }),
    };
    let seat = l.seat.map_or(Out::Null, |s| Out::S(s.word().to_string()));
    Ok(crate::answer::ok(vec![("chain", Out::N(l.chain)), ("instance", Out::S(l.instance)), ("seat", seat), ("tab", l.tab.map_or(Out::Null, Out::S))]))
}

pub fn order_of(text: &str) -> Option<Result<OrderLink, &'static str>> {
    let rest = text.strip_prefix(eravon_literals::literals::PREFIX_ORDER)?;
    Some(order_read(text, rest))
}

fn order_read(text: &str, rest: &str) -> Result<OrderLink, &'static str> {
    if !text.is_ascii() || text.len() > ORDER_LINK_MAX {
        return Err(E_ORDER_LINK_FORM);
    }
    let parts: Vec<(&str, &str)> = rest.split('&').map(|p| p.split_once('=').unwrap_or((p, ""))).collect();
    let one = |k: &str| -> Result<Option<&str>, ()> {
        match parts.iter().filter(|(x, _)| *x == k).map(|(_, v)| *v).collect::<Vec<_>>().as_slice() {
            [] => Ok(None),
            [v] => Ok(Some(*v)),
            _ => Err(()),
        }
    };
    let instance = one("i").ok().flatten().filter(|i| i.len() == 42 && i.starts_with("0x") && i[2..].bytes().all(|b| b.is_ascii_hexdigit())).ok_or(E_ORDER_LINK_FORM)?;
    let chain = one("c").ok().flatten().filter(|c| !c.is_empty() && c.len() <= 20 && c.bytes().all(|b| b.is_ascii_digit()) && !c.starts_with('0')).and_then(|c| c.parse::<u64>().ok()).ok_or(E_ORDER_LINK_FORM)?;
    let seat = match one("seat").map_err(|_| E_ORDER_LINK_FORM)? {
        None => None,
        Some("buyer") => Some(eravon_store::vault::Seat::Buyer),
        Some("seller") => Some(eravon_store::vault::Seat::Seller),
        Some(_) => return Err(E_ORDER_LINK_FORM),
    };
    let tab = one("tab").ok().flatten().filter(|t| ORDER_TABS.contains(t)).map(str::to_string);
    Ok(OrderLink { instance: instance.to_ascii_lowercase(), chain, seat, tab })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_link_reads_its_four_parts_and_any_form_it_cannot_read_is_named() {
        let a = "0x00000000000000000000000000000000000000ab";
        let ok = |t: &str| order_of(t).expect("an order link").expect("read");
        let l = ok(&format!("eravon://order?i={a}&c=10&seat=seller&tab=messages"));
        assert_eq!(l, OrderLink { instance: a.into(), chain: 10, seat: Some(eravon_store::vault::Seat::Seller), tab: Some("messages".into()) });
        assert_eq!(ok(&format!("eravon://order?i={}&c=10", a.to_ascii_uppercase().replacen("0X", "0x", 1))).instance, a, "an address in capitals reads as the same lower-case address");
        for t in [format!("eravon://order?c=10&tab=fee&i={a}&seat=buyer"), format!("eravon://order?seat=buyer&tab=fee&c=10&i={a}"), format!("eravon://order?tab=fee&i={a}&seat=buyer&c=10")] {
            assert_eq!(ok(&t), OrderLink { instance: a.into(), chain: 10, seat: Some(eravon_store::vault::Seat::Buyer), tab: Some("fee".into()) }, "any order of its parts: {t}");
        }
        assert_eq!(ok(&format!("eravon://order?i={a}&c=10&later=1")).chain, 10, "a part it does not know is passed over");
        let long = format!("eravon://order?i={a}&c=10&x={}", "y".repeat(256 - format!("eravon://order?i={a}&c=10&x=").len()));
        assert_eq!(long.len(), 256);
        assert!(order_of(&long).is_some_and(|r| r.is_ok()), "256 bytes read");
        let bad = [
            "eravon://order?c=10".to_string(),
            format!("eravon://order?i={a}"),
            format!("eravon://order?i={}&c=10", &a[..41]),
            format!("eravon://order?i={}&c=10", &a[2..]),
            format!("eravon://order?i={a}&c=0"),
            format!("eravon://order?i={a}&c=010"),
            format!("eravon://order?i={a}&c=ten"),
            format!("eravon://order?i={a}&c=123456789012345678901"),
            format!("eravon://order?i={a}&i={a}&c=10"),
            format!("eravon://order?i={a}&c=10&seat=judge"),
            format!("eravon://order?i={a}&c=10&seat=buyer&seat=buyer"),
            format!("eravon://order?i={a}&c=10&x=订单"),
            format!("{long}y"),
        ];
        for t in bad {
            assert_eq!(order_of(&t), Some(Err(E_ORDER_LINK_FORM)), "victim: an app that hands over a link Eravon opens as some other order: {t}");
        }
        assert_eq!(ok(&format!("eravon://order?i={a}&c=10&tab=chat")).tab, None, "a tab it does not know opens the overview");
        assert_eq!(ok(&format!("eravon://order?i={a}&c=10&tab=fee&tab=fee")).tab, None, "a tab given twice opens the overview");
        for other in ["eravon://open?e=AAAA", "eravon://launch?e=AAAA", "eravon-receipt:AAAA", "eravon://", "eravon://orderx?i=1"] {
            assert_eq!(order_of(other), None, "{other}");
        }
    }
}
