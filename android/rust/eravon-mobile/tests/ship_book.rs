mod common;

use common::*;
use eravon_literals::json::In;
use std::collections::HashMap;
use std::sync::Arc;

fn json(m: &HashMap<String, String>) -> String {
    let row = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    format!("{{{}}}", m.iter().map(|(k, v)| format!("{}:{}", row(k), row(v))).collect::<Vec<_>>().join(","))
}

fn book(e: &eravon_mobile::Engine) -> In {
    settle(e);
    snap(e, "addrbook").get("shown").and_then(|s| s.get("ship")).cloned().expect("the shipping addresses")
}

fn rows(b: &In) -> Vec<In> {
    match b.get("rows") {
        Some(In::Arr(a)) => a.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_address_is_filled_in_by_its_country_kept_changed_and_removed_on_the_phone() {
    let r = root("ship-book");
    let heard = Arc::new(Heard::default());
    let e = start(&r, &heard);
    set_up(&e);
    settle(&e);
    assert!(ok(&act(&e, "page", r#"{"to":"addrbook"}"#)));
    let b = book(&e);
    assert!(rows(&b).is_empty() && matches!(b.get("auto"), Some(In::Bool(false))), "nothing kept, the switch off: {b:?}");

    let form = eravon_mobile::ship_form("zh".into(), "CN".into()).expect("a form");
    let region = form.iter().find(|f| f.field == "region").expect("a province");
    assert!(region.required && region.regions.len() == 31, "{:?}", region.regions);
    assert_eq!(eravon_mobile::ship_countries("zh".into(), "日本".into()).expect("found").first().map(|c| (c.code.clone(), c.dial.clone())), Some(("JP".to_string(), "81".to_string())));
    let mut f = eravon_mobile::ship_moved(HashMap::new(), "CN".into());
    assert_eq!(f.get("dial").map(String::as_str), Some("86"));
    let bad = eravon_mobile::ship_trouble("zh".into(), f.clone()).expect("told");
    assert_eq!(bad.get("name").map(String::as_str), Some("请填写"), "victim: a buyer whose key does nothing and says nothing: {bad:?}");
    for (k, v) in [("label", "家"), ("name", "林小满"), ("phone", "138 0013 8000"), ("region", "广东省 Guangdong"), ("city", "深圳市"), ("district", "南山区"), ("line1", "科苑南路 88 号"), ("postcode", "518057")] {
        f.insert(k.into(), v.into());
    }
    assert!(eravon_mobile::ship_trouble("zh".into(), f.clone()).expect("told").is_empty());
    let got = act(&e, "shipto-add", &json(&eravon_mobile::ship_args(f.clone(), None, true)));
    assert!(ok(&got), "{got:?}");
    let kept = rows(&book(&e));
    let one = kept.first().expect("one kept");
    assert_eq!((text(one, "label"), text(one, "name"), text(one, "town")), ("家", "林小满", "深圳市南山区 · 中国"), "{one:?}");
    let back: HashMap<String, String> = match one.get("fields") {
        Some(In::Obj(m)) => m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect(),
        other => panic!("{other:?}"),
    };
    assert_eq!((back.get("phone"), back.get("line1"), back.get("dial")), (f.get("phone"), f.get("line1"), f.get("dial")), "the form opens again on what was kept");

    let mut g = eravon_mobile::ship_moved(back, "DE".into());
    assert_eq!((g.get("name").map(String::as_str), g.get("postcode").map(String::as_str), g.get("dial").map(String::as_str)), (Some("林小满"), Some(""), Some("49")));
    for (k, v) in [("phone", "30 1234 5678"), ("city", "Berlin"), ("postcode", "10999")] {
        g.insert(k.into(), v.into());
    }
    let got = act(&e, "shipto-edit", &json(&eravon_mobile::ship_args(g, Some("家".into()), true)));
    assert!(ok(&got), "{got:?}");
    let kept = rows(&book(&e));
    assert_eq!((kept.len(), text(&kept[0], "town")), (1, "Berlin · 德国"), "{kept:?}");

    assert!(ok(&act(&e, "shipto-auto", r#"{"on":"true"}"#)));
    assert!(matches!(book(&e).get("auto"), Some(In::Bool(true))), "victim: a buyer who turns the switch and sees it stay where it was");
    let none = act(&e, "shipto-open", r#"{"instance":"0x00000000000000000000000000000000000000ac"}"#);
    assert!(!ok(&none), "no sheet for an order this seat does not hold: {none:?}");
    assert!(ok(&act(&e, "shipto-remove", r#"{"label":"家"}"#)));
    assert!(rows(&book(&e)).is_empty());
    let _ = std::fs::remove_dir_all(&r);
}
