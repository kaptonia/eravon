use crate::house::shipto::{self as ui, Form};
use crate::shell::Shell;
use eravon_literals::json::Out;
use eravon_shipto::{places, Address, Field};
use std::collections::HashMap;

pub use eravon_shipto::TEXT_MAX;

pub type Fields = HashMap<String, String>;

pub struct Cell {
    pub field: String,
    pub label: String,
    pub required: bool,
    pub eg: String,
    pub regions: Vec<String>,
}

const DIAL: &str = "dial";
const WHOLE: &str = "whole";

pub fn fields_of(a: &Address) -> Fields {
    Field::ALL.into_iter().map(|f| (f.word().to_string(), a.get(f).to_string())).chain([(DIAL.to_string(), a.dial.clone()), (WHOLE.to_string(), a.whole.to_string())]).collect()
}

fn address_of(f: &Fields) -> Address {
    let mut a = Address { dial: f.get(DIAL).cloned().unwrap_or_default(), whole: f.get(WHOLE).is_some_and(|x| x == "true"), ..Address::default() };
    for x in Field::ALL {
        *a.slot(x) = f.get(x.word()).cloned().unwrap_or_default();
    }
    a
}

fn form_of(f: &Fields, was: Option<String>, default: bool) -> Form {
    Form { was, address: address_of(f), default, held_default: default, tried: true, said: None, for_order: None }
}

pub fn moved(f: &Fields, country: &str) -> Fields {
    let mut a = address_of(f);
    a.move_to(country);
    fields_of(&a)
}

pub fn phoned(f: &Fields, typed: &str) -> Fields {
    let mut a = address_of(f);
    a.typed(typed);
    fields_of(&a)
}

pub fn cells(country: &str) -> Vec<Cell> {
    let form = eravon_shipto::form(country);
    form_of(&moved(&Fields::new(), country), None, false)
        .fields()
        .into_iter()
        .map(|f| Cell { field: f.word().into(), label: ui::label(form.label(f)), required: form.required(f), eg: if f == Field::Postcode { form.zip_eg.into() } else { String::new() }, regions: if f == Field::Region { places::regions(country).iter().map(|r| r.to_string()).collect() } else { Vec::new() } })
        .collect()
}

pub fn trouble(f: &Fields) -> Fields {
    address_of(f).tidy().faults().into_iter().map(|(x, e)| (x.word().to_string(), ui::why(&e))).collect()
}

pub fn args(f: &Fields, was: Option<String>, default: bool) -> Fields {
    form_of(f, was, default).args().into_iter().collect()
}

pub fn countries(q: &str) -> Vec<(String, String, String)> {
    places::listed(ui::tongue(), q).into_iter().map(|c| (c.to_string(), ui::country(c), places::dial(c).unwrap_or_default().to_string())).collect()
}

pub fn book(sh: &Shell) -> Out {
    let s = |x: &str| Out::S(x.to_string());
    match sh.desk.sh.addrbook.as_ref().and_then(|b| b.ship.as_ref()) {
        None => Out::Null,
        Some(Err((n, d))) => Out::O(vec![("refused", Out::S(format!("{n}: {d}"))), ("said", Out::S(crate::house::refusal::line(crate::lang::lang(), n, d)))]),
        Some(Ok(b)) => Out::O(vec![
            ("auto", Out::B(b.auto)),
            (
                "rows",
                Out::A(
                    b.rows
                        .iter()
                        .map(|k| {
                            let fields = Field::ALL.into_iter().map(|f| (f.word(), s(k.address.get(f)))).chain([(DIAL, s(&k.address.dial))]).collect();
                            Out::O(vec![("default", Out::B(k.default)), ("fields", Out::O(fields)), ("label", s(&k.address.label)), ("name", s(&k.address.name)), ("town", Out::S(ui::town(k)))])
                        })
                        .collect(),
                ),
            ),
        ]),
    }
}

pub fn sheet(sh: &Shell) -> Out {
    let Some(x) = sh.desk.ship.sheet.as_ref() else { return Out::Null };
    let s = |x: &str| Out::S(x.to_string());
    let (seller, open, ready) = ui::seller_on(sh, &x.instance);
    Out::O(vec![
        ("instance", s(&x.instance)),
        ("pick", Out::N(x.pick as u64)),
        ("ready", Out::B(ready)),
        ("replaces", x.replaces_at.map_or(Out::Null, |at| Out::S(ui::replaces(at)))),
        ("rows", Out::A(x.rows.iter().map(|r| Out::O(vec![("country", s(&r.country)), ("default", Out::B(r.default)), ("label", s(&r.label)), ("name", s(&r.name)), ("text", s(&r.text)), ("town", s(&r.town))])).collect())),
        ("seller", Out::S(seller)),
        ("sellerOpen", Out::B(open)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_number_typed_on_the_phone_finds_its_country_code_as_on_the_desktop() {
        let cn = moved(&Fields::new(), "CN");
        let put = |f: &Fields, typed: &str| {
            let g = phoned(f, typed);
            (g["dial"].clone(), g["phone"].clone())
        };
        let pair = |d: &str, p: &str| (d.to_string(), p.to_string());
        assert_eq!(put(&cn, "138 0013 8000"), pair("86", "138 0013 8000"));
        assert_eq!(put(&cn, "+86 138 0013 8000"), pair("86", "138 0013 8000"), "victim: a buyer on the phone whose number is written +86 +86");
        assert_eq!(put(&cn, "+447700900123"), pair("44", "7700900123"));
        assert_eq!(put(&cn, "+4"), pair("86", "+4"), "one still being typed is left alone");
        let whole = phoned(&cn, "+44 7700 900123");
        assert_eq!(args(&whole, None, false)["phone"], "+44 7700 900123");
        let gb = phoned(&moved(&Fields::new(), "GB"), "+44 7700 900123");
        for f in [&whole, &gb] {
            assert_eq!(args(&moved(f, "US"), None, false)["phone"], "+44 7700 900123", "victim: a buyer whose British number is sent to the seller as an American one");
        }
        assert_eq!(moved(&phoned(&cn, "138 0013 8000"), "US")["dial"], "1");
    }

    #[test]
    fn the_phone_asks_and_refuses_by_the_same_table_as_the_desktop() {
        crate::house::i18n::set(crate::house::i18n::Lang::Zh);
        let cn = moved(&Fields::new(), "CN");
        assert_eq!((cn["country"].as_str(), cn["dial"].as_str()), ("CN", "86"));
        let fields = |c: &str| cells(c).iter().map(|x| x.field.clone()).collect::<Vec<_>>().join(" ");
        assert_eq!(fields("CN"), "label country name phone region city district line1 line2 postcode customsId note");
        assert_eq!(cells("CN").iter().find(|x| x.field == "region").map(|x| x.regions.len()), Some(31));
        let bad = trouble(&cn);
        assert!(bad.contains_key("name") && bad.contains_key("line1") && !bad.contains_key("line2"), "{bad:?}");
        let mut f = cn.clone();
        for (k, v) in [("label", "家"), ("name", "林小满"), ("phone", "138 0013 8000"), ("region", "广东省 Guangdong"), ("city", "深圳市"), ("district", "南山区"), ("line1", "科苑南路 88 号"), ("postcode", "518057")] {
            f.insert(k.into(), v.into());
        }
        assert!(trouble(&f).is_empty());
        let a = args(&f, Some("旧".into()), true);
        assert_eq!([&a["label"], &a["new-label"], &a["phone"], &a["default"]], ["旧", "家", "+86 138 0013 8000", "true"]);
        assert_eq!(moved(&f, "DE")["postcode"], "", "what the other country writes its own way is left empty");
        assert_eq!(countries("德国").first().map(|c| (c.0.as_str(), c.2.as_str())), Some(("DE", "49")));
    }
}
