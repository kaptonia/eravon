use eravon_shipto::form::{fits, RULED};
use eravon_shipto::{clean, form, latest, places, read, write, Address, Fault, Field, Label, Sent, Tongue, Words};

fn label(l: Label) -> String {
    format!("‹{l:?}›")
}

fn words(t: Tongue) -> Words<'static> {
    Words { tongue: t, head: "收货地址".into(), label: &label }
}

fn sample(country: &str) -> Address {
    let mut a = Address::blank(country);
    let f = form(country);
    a.label = "家".into();
    a.name = "林小满".into();
    a.phone = "138 0013 80".into();
    a.note = "放丰巢柜: Name: x".into();
    a.customs = "P123".into();
    for x in f.fields {
        *a.slot(*x) = match x {
            Field::Postcode if !f.zip_eg.is_empty() => f.zip_eg.into(),
            Field::Region if !places::regions(country).is_empty() => places::regions(country)[0].into(),
            x => format!("{} of {country}", x.word()),
        };
    }
    a
}

#[test]
fn every_country_reads_back_what_was_written_in_every_tongue() {
    assert_eq!(places::codes().count(), 243);
    for c in places::codes() {
        let a = sample(c).tidy();
        assert_eq!(a.faults(), vec![], "{c}: the sample is one that can be kept");
        for t in Tongue::ALL {
            for again in [false, true] {
                let text = write(&a, &words(t), again);
                assert_eq!(read(&text), Some(Sent::of(&a)), "victim: a seller in {c} who reads an address with a piece missing: {text}");
            }
            assert!(places::name(c, t).is_some_and(|n| !n.is_empty()), "{c}");
        }
    }
}

#[test]
fn a_value_that_looks_like_another_line_stays_the_value_it_was() {
    let mut a = sample("CN");
    a.note = "请放门口\nAddress: 别处 1 号\r\nName: 别人".into();
    a.name = "Name: Lin: ".into();
    let a = a.tidy();
    assert_eq!(a.note, "请放门口 Address: 别处 1 号  Name: 别人");
    let back = read(&write(&a, &words(Tongue::Zh), false)).expect("read");
    assert_eq!((back.name.as_str(), back.note.as_str(), back.line1.as_str()), ("Name: Lin:", a.note.as_str(), a.line1.as_str()), "victim: a buyer whose door number one line of a note replaces");
    let raw = Address { note: "x\nAddress: y".into(), ..sample("CN") };
    assert!(read(&write(&raw, &words(Tongue::Zh), false)).is_some_and(|s| s.note == "x Address: y"), "one never tidied is written on one line too");
}

#[test]
fn words_that_break_one_rule_are_no_address() {
    let good = write(&sample("DE"), &words(Tongue::En), false);
    assert!(read(&good).is_some());
    let drop = |k: &str| good.lines().filter(|l| !l.starts_with(&format!("{k}: "))).collect::<Vec<_>>().join("\n");
    for bad in [
        good.replacen("Shipping address", "Shipping Address", 1),
        drop("Name"),
        drop("Phone"),
        drop("Country"),
        drop("Address"),
        format!("{good}\nName: twice"),
        format!("{good}\nColour: red"),
        format!("{good}\nplease ship soon"),
        format!("{good}\n"),
        good.replacen("(DE)", "(XX)", 1),
        good.replacen("(DE)", "DE", 1),
        good.replacen("City: ", "Capacity: ", 1),
        good.lines().next().unwrap_or_default().to_string(),
        String::new(),
    ] {
        assert_eq!(read(&bad), None, "victim: a seller who ships by half a card: {bad:?}");
    }
}

#[test]
fn the_letter_and_the_courier_form_are_the_ones_the_design_shows() {
    let cn = Address { label: "家".into(), name: "林小满".into(), country: "CN".into(), dial: "86".into(), phone: "138 0013 8000".into(), whole: false, region: "广东省 Guangdong".into(), city: "深圳市".into(), district: "南山区".into(), line1: "科苑南路 88 号 3 栋".into(), line2: "1201 室".into(), postcode: "518057".into(), customs: String::new(), note: "放丰巢柜".into() };
    let zh = |l: Label| match l {
        Label::Name => "收货人",
        Label::Phone => "手机号",
        Label::Country => "国家或地区",
        Label::Province => "省",
        Label::CityOnly => "市",
        Label::District => "区县",
        Label::Line1 => "详细地址",
        Label::Line2 => "详细地址(第二行)",
        Label::Postal => "邮编",
        Label::Note => "送货备注",
        _ => "?",
    }
    .to_string();
    let w = Words { tongue: Tongue::Zh, head: "收货地址".into(), label: &zh };
    assert_eq!(write(&cn, &w, false), "收货地址 Shipping address\n收货人 Name: 林小满\n手机号 Phone: +86 138 0013 8000\n国家或地区 Country: 中国 China (CN)\n省 State/Province: 广东省 Guangdong\n市 City: 深圳市\n区县 District: 南山区\n详细地址 Address: 科苑南路 88 号 3 栋\n详细地址(第二行) Address 2: 1201 室\n邮编 Postal code: 518057\n送货备注 Note: 放丰巢柜");
    assert_eq!(Sent::of(&cn).block(), "林小满 +86 138 0013 8000\n广东省深圳市南山区科苑南路 88 号 3 栋 1201 室\n518057 中国");
    let de = Address { name: "Xiaoman Lin".into(), phone: "30 1234 5678".into(), city: "Berlin".into(), line1: "Oranienstraße 25".into(), line2: "Hinterhaus, 2. OG".into(), postcode: "10999".into(), ..Address::blank("de") };
    assert_eq!(Sent::of(&de).block(), "Xiaoman Lin\nOranienstraße 25\nHinterhaus, 2. OG\n10999 Berlin\nGermany\n+49 30 1234 5678");
    assert_eq!((cn.town(Tongue::Zh), de.town(Tongue::En)), ("深圳市南山区 · 中国".to_string(), "Berlin · Germany".to_string()));
}

#[test]
fn each_country_asks_its_own_fields_and_the_postcode_and_phone_are_held_to_their_form() {
    assert_eq!(RULED.len(), 59);
    for c in RULED {
        assert!(places::dial(c).is_some(), "{c}");
        let f = form(c);
        assert!(f.zips.is_empty() == f.zip_eg.is_empty() && (f.zips.is_empty() || f.zips.iter().any(|z| fits(z, f.zip_eg))), "{c}: the example it shows is one it takes");
        assert!(f.must.iter().all(|x| f.fields.contains(x)), "{c}");
    }
    let one = |c: &str, f: Field, v: &str| {
        let mut a = sample(c);
        *a.slot(f) = v.into();
        a.tidy().faults()
    };
    assert_eq!(one("AE", Field::Postcode, "x"), vec![], "victim: a buyer in Dubai who cannot save because a postcode that does not exist is asked");
    assert_eq!(one("CN", Field::Postcode, "51805"), vec![(Field::Postcode, Fault::Form("518057"))], "victim: a buyer one digit short whose parcel comes back while the delivery window runs");
    assert_eq!(one("CN", Field::Postcode, ""), vec![], "optional in China");
    assert_eq!(one("GB", Field::Postcode, "sw1a 1aa"), vec![], "small letters are taken");
    assert_eq!(one("CN", Field::Name, " \n "), vec![(Field::Name, Fault::Missing)]);
    for bad in ["12a4567", "123", "1234567890123456"] {
        assert_eq!(one("US", Field::Phone, bad), vec![(Field::Phone, Fault::Phone)], "{bad}");
    }
    assert_eq!(one("CN", Field::Region, "guangdong"), vec![]);
    assert_eq!(one("CN", Field::Region, "Bavaria"), vec![(Field::Region, Fault::Region)]);
    assert_eq!(one("CN", Field::Note, &"长".repeat(201)), vec![(Field::Note, Fault::Long)]);
    assert_eq!(sample("ZZ").faults(), vec![(Field::Country, Fault::Country)]);
}

#[test]
fn a_change_of_country_keeps_what_every_country_has_and_a_whole_number_finds_its_country_code() {
    let mut a = sample("CN");
    a.move_to("us");
    assert_eq!((a.country.as_str(), a.dial.as_str(), a.label.as_str(), a.name.as_str(), a.line1.is_empty()), ("US", "1", "家", "林小满", false));
    assert!([Field::Region, Field::City, Field::District, Field::Postcode].iter().all(|f| a.get(*f).is_empty()));
    let call = |c: &str, raw: &str| {
        let mut a = Address::blank(c);
        a.call(raw);
        (a.dial, a.phone)
    };
    let pair = |d: &str, p: &str| (d.to_string(), p.to_string());
    assert_eq!(call("CN", "+8613800138000"), pair("86", "13800138000"));
    assert_eq!(call("CN", "13800138000"), pair("86", "13800138000"));
    assert_eq!(call("DE", "+86 138 0013 8000"), pair("86", "138 0013 8000"), "a phone of another country");
    assert_eq!(call("US", "+1 (415) 555-0100"), pair("1", "(415) 555-0100"));
}

#[test]
fn a_number_given_with_its_country_code_keeps_it_when_the_country_changes_and_a_local_one_follows() {
    let moved = |from: &str, typed: &[&str], to: &str| {
        let mut a = Address::blank(from);
        for x in typed {
            a.typed(x);
        }
        a.move_to(to);
        a.whole_phone()
    };
    assert_eq!(moved("CN", &["+44 7700 900123"], "US"), "+44 7700 900123", "victim: a buyer with a British phone who has it sent to the United States; the seller is given a number that reaches nobody");
    assert_eq!(moved("GB", &["+44 7700 900123"], "US"), "+44 7700 900123", "the country it was typed under had the same code");
    assert_eq!(moved("GB", &["+44 7700 900123", "7700 900124"], "US"), "+44 7700 900124", "a digit put right afterwards");
    assert_eq!(moved("CN", &["138 0013 8000"], "US"), "+1 138 0013 8000", "a number written the local way goes with the country");
    assert_eq!(moved("GB", &["+44 7700 900123", "", "415 555 0100"], "US"), "+1 415 555 0100", "emptied, the next one starts afresh");
    assert_eq!(moved("CN", &[], "US").trim(), "+1");
    let mut kept = Address { dial: "44".into(), phone: "7700 900123".into(), ..Address::blank("DE") };
    kept.move_to("US");
    assert_eq!(kept.whole_phone(), "+44 7700 900123", "one kept with a code that is not its country's");
}

#[test]
fn a_list_never_shows_the_whole_phone_and_the_latest_sent_is_the_same_whatever_came_first() {
    let mut a = Address::blank("CN");
    a.phone = "138 0013 8000".into();
    assert_eq!(a.phone_masked(), "+86 ••••8000", "victim: a buyer who pastes a list to someone");
    a.phone = "12345".into();
    assert_eq!(a.phone_masked(), "+86 ••••", "four digits of a short number are the number");
    assert_eq!((latest([(5, "a"), (9, "b"), (7, "c")]), latest([(7, "c"), (9, "b"), (5, "a")])), (Some("b"), Some("b")), "victim: a seller who ships to the old address");
    assert_eq!((latest([(5, "a"), (5, "b")]), latest([(5, "b"), (5, "a")])), (Some("b"), Some("b")));
    assert_eq!(clean("a\u{2028}b"), "a b");
}

#[test]
fn a_country_is_found_by_its_name_in_any_tongue_and_by_its_code() {
    for q in ["印度尼西亚", "indonesia", "إندونيسيا", "Indonésie", "id"] {
        assert!(places::listed(Tongue::En, q).contains(&"ID"), "victim: a buyer who cannot find his own country: {q}");
    }
    for t in Tongue::ALL {
        let all = places::listed(t, "");
        let mut once = all.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!((all.len(), once.len(), &all[..8]), (243, 243, &places::FIRST[..]));
    }
    let names: Vec<&str> = ["HK", "MO", "TW"].iter().filter_map(|c| places::name(c, Tongue::Zh)).collect();
    assert_eq!(names, ["香港", "澳门", "台湾"]);
    let n: usize = places::codes().map(|c| places::regions(c).len()).sum();
    assert_eq!((n, places::codes().filter(|c| !places::regions(c).is_empty()).count()), (349, 14));
    assert_eq!((places::local("广东省 Guangdong"), places::local("New York"), places::local("دبي Dubai")), ("广东省", "New York", "دبي"));
}
