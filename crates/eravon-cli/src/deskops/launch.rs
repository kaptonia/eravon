use eravon_literals::literals as lit;
use eravon_terms::u256::U256;

pub const E_BACK_EMPTY: &str = "E_BACK_EMPTY";
pub const E_BACK_B64: &str = "E_BACK_B64";
pub const E_BACK_UTF8: &str = "E_BACK_UTF8";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Split {
    pub link: String,
    pub back: Option<Result<String, &'static str>>,
    pub count: Option<Result<u64, &'static str>>,
    pub max: Option<Result<u64, &'static str>>,
    pub ship: Option<bool>,
    pub gas: Option<U256>,
}

pub const E_COUNT_FORM: &str = "E_COUNT_FORM";

pub fn split(text: &str) -> Split {
    let plain = Split { link: text.to_string(), back: None, count: None, max: None, ship: None, gas: None };
    let Some(rest) = text.strip_prefix(lit::PREFIX_LAUNCH) else { return plain };
    let mut parts = rest.split('&');
    let e = parts.next().unwrap_or_default();
    let key = lit::LAUNCH_BACK.trim_start_matches('&');
    let rest: Vec<&str> = parts.collect();
    let backs: Vec<&str> = rest.iter().filter_map(|p| p.strip_prefix(key)).collect();
    let back = match backs.as_slice() {
        [] => None,
        [b] => Some(back_of(b)),
        _ => return plain,
    };
    let number = |key: &str| {
        let given: Vec<&str> = rest.iter().filter_map(|p| p.strip_prefix(key.trim_start_matches('&'))).collect();
        match given.as_slice() {
            [] => None,
            [n] => Some(count_of(n)),
            _ => Some(Err(E_COUNT_FORM)),
        }
    };
    let max = number(lit::LAUNCH_MAX);
    let count = match (number(lit::LAUNCH_COUNT), max) {
        (Some(Ok(n)), Some(Ok(m))) if n > m => Some(Err(E_COUNT_FORM)),
        (n, _) => n,
    };
    let ship = match rest.iter().filter_map(|p| p.strip_prefix(lit::LAUNCH_SHIP.trim_start_matches('&'))).collect::<Vec<_>>().as_slice() {
        ["1"] => Some(true),
        ["0"] => Some(false),
        _ => None,
    };
    let gas = match rest.iter().filter_map(|p| p.strip_prefix(lit::LAUNCH_GAS.trim_start_matches('&'))).collect::<Vec<_>>().as_slice() {
        [wei] => gas_of(wei),
        _ => None,
    };
    Split { link: format!("{}{e}", lit::PREFIX_LINK_SCHEME), back, count, max, ship, gas }
}


fn gas_of(wei: &str) -> Option<U256> {
    let plain = !wei.is_empty() && wei.bytes().all(|b| b.is_ascii_digit()) && (wei == "0" || !wei.starts_with('0'));
    U256::from_dec(wei).filter(|_| plain)
}


pub fn count_of(n: &str) -> Result<u64, &'static str> {
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) || n.starts_with('0') || n.len() > 2 {
        return Err(E_COUNT_FORM);
    }
    n.parse::<u64>().ok().filter(|x| (1..=eravon_literals::literals::COUNT_MAX).contains(x)).ok_or(E_COUNT_FORM)
}

fn back_of(b: &str) -> Result<String, &'static str> {
    if b.is_empty() {
        return Err(E_BACK_EMPTY);
    }
    let bytes = eravon_terms::form::b64url_decode(b).ok_or(E_BACK_B64)?;
    String::from_utf8(bytes).map_err(|_| E_BACK_UTF8)
}

#[cfg(test)]
mod tests {
    use super::*;

fn launch_of(link: &str, back: Option<&str>) -> Option<String> {
    let e = link.strip_prefix(lit::PREFIX_LINK_SCHEME)?;
    Some(match back {
        Some(b) => format!("{}{e}{}{}", lit::PREFIX_LAUNCH, lit::LAUNCH_BACK, eravon_terms::form::b64url_encode(b.as_bytes())),
        None => format!("{}{e}", lit::PREFIX_LAUNCH),
    })
}

    fn texts() -> Vec<(String, String)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/link-corpus/texts");
        let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
            .expect("the link corpus texts")
            .flatten()
            .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).expect("a text")))
            .collect();
        out.sort();
        assert!(out.len() >= 30, "{}", out.len());
        out
    }

    #[test]
    fn every_link_of_the_corpus_wrapped_in_the_call_form_comes_back_byte_for_byte() {
        let back = "https://shop.example/paid?o=7";
        let mut wrapped = 0;
        for (name, text) in texts() {
            let Some(call) = launch_of(&text, Some(back)) else { continue };
            let s = split(&call);
            assert_eq!(s.link, text, "{name}");
            assert_eq!(s.back, Some(Ok(back.to_string())), "{name}");
            let bare = split(&launch_of(&text, None).expect("same prefix"));
            assert_eq!((bare.link.as_str(), bare.back), (text.as_str(), None), "a call form without back is the plain link: {name}");
            wrapped += 1;
        }
        assert!(wrapped >= 10, "{wrapped}");
    }

    #[test]
    fn a_text_not_in_the_call_form_is_left_as_it_is() {
        for (name, text) in texts() {
            assert_eq!(split(&text), Split { link: text.clone(), back: None, count: None, max: None, ship: None, gas: None }, "{name}");
        }
        for other in ["", "eravon://open?e=", "ERAVON://launch?e=AAAA&back=aHR0cHM6Ly9h", "eravon://launchx?e=AAAA", " eravon://launch?e=AAAA&back=aHR0cHM6Ly9h", "eravon://nope?x=1 "] {
            assert_eq!(split(other), Split { link: other.to_string(), back: None, count: None, max: None, ship: None, gas: None }, "{other:?}");
        }
    }

    #[test]
    fn a_bad_return_address_is_named_and_the_link_still_comes_out() {
        let call = |b: &str| format!("{}AAAA{}{b}", lit::PREFIX_LAUNCH, lit::LAUNCH_BACK);
        let link = format!("{}AAAA", lit::PREFIX_LINK_SCHEME);
        assert_eq!(split(&call("")), Split { link: link.clone(), back: Some(Err(E_BACK_EMPTY)), count: None, max: None, ship: None, gas: None });
        assert_eq!(split(&call("a+b/")), Split { link: link.clone(), back: Some(Err(E_BACK_B64)), count: None, max: None, ship: None, gas: None });
        assert_eq!(split(&call("A")), Split { link: link.clone(), back: Some(Err(E_BACK_B64)), count: None, max: None, ship: None, gas: None });
        assert_eq!(split(&call(&eravon_terms::form::b64url_encode(&[0xff, 0xfe]))), Split { link: link.clone(), back: Some(Err(E_BACK_UTF8)), count: None, max: None, ship: None, gas: None });
        let other = format!("{}AAAA&x=1{}{}&y=2", lit::PREFIX_LAUNCH, lit::LAUNCH_BACK, eravon_terms::form::b64url_encode(b"com.example.shop://paid"));
        assert_eq!(split(&other), Split { link: link.clone(), back: Some(Ok("com.example.shop://paid".into())), count: None, max: None, ship: None, gas: None }, "unknown parameters are passed over");
        let none = lit::PREFIX_LAUNCH.to_string();
        assert_eq!(split(&none), Split { link: lit::PREFIX_LINK_SCHEME.to_string(), back: None, count: None, max: None, ship: None, gas: None }, "an empty e reads as a link that is no link");
    }

    #[test]
    fn a_count_rides_on_the_call_form_only_and_any_unreadable_one_is_said_as_such() {
        let link = format!("{}AAAA", lit::PREFIX_LINK_SCHEME);
        let call = |tail: &str| split(&format!("{}AAAA{tail}", lit::PREFIX_LAUNCH));
        assert_eq!(call("").count, None, "no n is one order, as 0.1.5");
        assert_eq!(call("&n=3").count, Some(Ok(3)));
        assert_eq!(call("&n=10").count, Some(Ok(10)));
        let b = eravon_terms::form::b64url_encode(b"https://shop.example/");
        assert_eq!(call(&format!("{}{b}&n=2", lit::LAUNCH_BACK)), Split { link: link.clone(), back: Some(Ok("https://shop.example/".into())), count: Some(Ok(2)), max: None, ship: None, gas: None }, "n after back");
        assert_eq!(call(&format!("&n=2{}{b}", lit::LAUNCH_BACK)).count, Some(Ok(2)), "n before back");
        for bad in ["&n=", "&n=0", "&n=11", "&n=03", "&n=-1", "&n=+3", "&n=abc", "&n=2&n=2"] {
            assert_eq!(call(bad), Split { link: link.clone(), back: None, count: Some(Err(E_COUNT_FORM)), max: None, ship: None, gas: None }, "victim: a buyer whose page refuses a whole link for a bad quantity: {bad:?}");
        }
        assert_eq!(split(&format!("{}AAAA&n=3", lit::PREFIX_LINK_SCHEME)).count, None, "a plain payment link carries no quantity");
    }

    #[test]
    fn a_limit_rides_beside_the_quantity_and_bounds_it() {
        let link = format!("{}AAAA", lit::PREFIX_LINK_SCHEME);
        let call = |tail: &str| split(&format!("{}AAAA{tail}", lit::PREFIX_LAUNCH));
        assert_eq!(call("&n=3").max, None);
        assert_eq!(call("&max=1"), Split { link: link.clone(), back: None, count: None, max: Some(Ok(1)), ship: None, gas: None });
        assert_eq!((call("&max=10&n=10").count, call("&n=2&max=2").count), (Some(Ok(10)), Some(Ok(2))));
        assert_eq!((call("&n=3&max=2").count, call("&n=3&max=2").max), (Some(Err(E_COUNT_FORM)), Some(Ok(2))), "victim: a buyer whose page starts past what the seller takes");
        for bad in ["&max=", "&max=0", "&max=11", "&max=01", "&max=x", "&max=1&max=1"] {
            assert_eq!(call(bad), Split { link: link.clone(), back: None, count: None, max: Some(Err(E_COUNT_FORM)), ship: None, gas: None }, "{bad:?}");
        }
        assert_eq!(split(&format!("{}AAAA&max=1", lit::PREFIX_LINK_SCHEME)).max, None, "a plain payment link carries none");
        for (max, want) in [(None, link.clone()), (Some(10), link.clone()), (Some(1), format!("{}AAAA&max=1", lit::PREFIX_LAUNCH))] {
            let given = eravon_goods::link::given(&link, max);
            assert_eq!(given, want, "victim: a seller who set nothing and whose link reads otherwise than before");
            assert_eq!((split(&given).link, split(&given).max), (link.clone(), max.filter(|n| *n < 10).map(Ok)));
        }
    }

    #[test]
    fn whether_the_goods_ship_rides_beside_and_anything_else_says_nothing() {
        let (_, link) = texts().into_iter().find(|(_, t)| t.starts_with(lit::PREFIX_LINK_SCHEME)).expect("a link");
        let e = link.strip_prefix(lit::PREFIX_LINK_SCHEME).expect("the plain form");
        let ship = |more: &str| {
            let s = split(&format!("{}{e}{more}", lit::PREFIX_LAUNCH));
            assert_eq!(s.link, link, "{more:?}");
            s.ship
        };
        assert_eq!((ship("&ship=1"), ship("&ship=0"), ship("&n=2&ship=1")), (Some(true), Some(false), Some(true)));
        for other in ["", "&ship=", "&ship=2", "&ship=true", "&ship=1&ship=0", "&ship=1&ship=1", "&shipping=1"] {
            assert_eq!(ship(other), None, "victim: a buyer of digital goods asked for a home address over a word nobody can read: {other:?}");
        }
    }

    #[test]
    fn what_to_keep_for_later_fees_rides_beside_and_anything_unreadable_says_nothing() {
        let gas = |more: &str| {
            let s = split(&format!("{}AAAA{more}", lit::PREFIX_LAUNCH));
            assert_eq!(s.link, format!("{}AAAA", lit::PREFIX_LINK_SCHEME), "{more:?}");
            s.gas.map(|g| g.to_dec())
        };
        let most = "115792089237316195423570985008687907853269984665640564039457584007913129639935";
        for (more, want) in [("", None), ("&gas=0", Some("0")), ("&gas=1", Some("1")), ("&n=2&gas=34000000000000&ship=1", Some("34000000000000")), (&format!("&gas={most}"), Some(most))] {
            assert_eq!(gas(more).as_deref(), want, "{more:?}");
        }
        let past = format!("&gas={}", most.replace("9935", "9936"));
        for bad in ["&gas=", "&gas=00", "&gas=01", "&gas=-1", "&gas=+1", "&gas=1.5", "&gas=0x10", "&gas=1e18", "&gas= 1", "&gas=%31", "&gas=1&gas=1", "&gas=0&gas=5", "&gas=\u{661}", "&gass=1", &past] {
            assert_eq!(gas(bad), None, "victim: a buyer stopped at the payment by a number nobody can read: {bad:?}");
        }
        assert_eq!(split(&format!("{}AAAA&gas=5", lit::PREFIX_LINK_SCHEME)).gas, None, "a plain payment link carries none");
    }

    #[test]
    fn a_return_address_given_twice_makes_the_text_no_call_form() {
        let b = eravon_terms::form::b64url_encode(b"https://shop.example/");
        let twice = format!("{}AAAA{}{b}{}{b}", lit::PREFIX_LAUNCH, lit::LAUNCH_BACK, lit::LAUNCH_BACK);
        assert_eq!(split(&twice), Split { link: twice.clone(), back: None, count: None, max: None, ship: None, gas: None });
    }
}
