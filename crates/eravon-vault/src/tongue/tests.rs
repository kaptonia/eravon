use super::*;

const MORE_THAN_ENGLISH: [Tongue; 4] = [Tongue::Es, Tongue::Ar, Tongue::Fr, Tongue::Id];

fn rows(t: Tongue) -> (&'static [(Key, &'static str)], &'static [(&'static str, &'static str)]) {
    match t {
        Tongue::Es => (&es::TABLE, &es::MORE),
        Tongue::Ar => (&ar::TABLE, &ar::MORE),
        Tongue::Fr => (&fr::TABLE, &fr::MORE),
        Tongue::Id => (&id::TABLE, &id::MORE),
        Tongue::Zh | Tongue::En => (&[], &[]),
    }
}

fn holes(s: &str) -> Vec<&str> {
    let mut v: Vec<&str> = s.match_indices('{').filter_map(|(i, _)| s[i..].split_once('}').map(|(h, _)| h)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

fn cites(s: &str) -> Vec<&str> {
    s.match_indices('⟦').filter_map(|(i, _)| s[i..].split_once('⟧').map(|(h, _)| h)).collect()
}

fn han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{3000}'..='\u{303f}' | '\u{ff00}'..='\u{ffef}')
}

#[test]
fn every_word_of_the_table_is_said_in_each_language_the_phone_offers() {
    for t in MORE_THAN_ENGLISH {
        let (said, more) = rows(t);
        let missing: Vec<Key> = Key::ALL.iter().copied().filter(|k| said.iter().filter(|(x, _)| x == k).count() != 1).collect();
        assert!(missing.is_empty(), "victim: a {} buyer who meets an English word: {missing:?}", t.as_str());
        for (en, w) in said.iter().map(|(k, w)| (pair(*k).1, *w)).chain(more.iter().copied()) {
            assert!(!w.trim().is_empty(), "{}: {en}", t.as_str());
            assert_eq!(holes(w), holes(en), "{}: {w}", t.as_str());
            assert_eq!(cites(w), cites(en), "{}: {w}", t.as_str());
            assert_eq!(w.chars().any(han), en.chars().any(han), "victim: a {} buyer who meets Chinese: {w}", t.as_str());
        }
    }
}

#[test]
fn the_months_split_into_twelve_in_each_language() {
    for t in MORE_THAN_ENGLISH {
        assert_eq!(speaking(t, || both(Key::MonthsShort).1).split(' ').count(), 12, "{}", t.as_str());
    }
}

#[test]
fn a_system_language_outside_the_six_is_english() {
    for (tag, want) in [("pt-BR", Tongue::En), ("", Tongue::En), ("es-MX", Tongue::Es), ("ar_EG", Tongue::Ar), ("fr-CA", Tongue::Fr), ("id-ID", Tongue::Id), ("in-ID", Tongue::Id), ("zh-Hant-TW", Tongue::Zh), ("EN", Tongue::En)] {
        assert_eq!(Tongue::of_system(tag), want, "victim: a first-time buyer whose phone is set to {tag}");
    }
}

#[test]
fn a_date_or_an_amount_keeps_its_own_direction_in_arabic_only() {
    let day = || "12-29 01:59".to_string();
    assert_eq!(speaking(Tongue::Ar, || own_way(day())), "\u{2068}12-29 01:59\u{2069}", "victim: a buyer who reads the 29th of December as 29-12 and the 5th of June as the 6th of May");
    assert_eq!(speaking(Tongue::Ar, || own_way(own_way(day()))), "\u{2068}12-29 01:59\u{2069}");
    assert_eq!(speaking(Tongue::Ar, || own_way(String::new())), "");
    for t in [Tongue::Zh, Tongue::En, Tongue::Es, Tongue::Fr, Tongue::Id] {
        assert_eq!(speaking(t, || own_way(day())), day());
    }
}

#[test]
fn a_value_put_into_an_arabic_sentence_keeps_its_own_direction() {
    assert_eq!(apart("حتى {0}", "0x12…ab"), "\u{2068}0x12…ab\u{2069}", "victim: a buyer reading an address backwards");
    assert_eq!(apart("Hasta {0}", "0x12…ab"), "0x12…ab");
    assert_eq!(apart("حتى {0}", ""), "");
    assert_eq!(apart("الدفعة {0}/{1}", "3"), "3", "victim: a buyer who reads the third of four as the fourth of three");
}

#[test]
fn what_leaves_for_others_stays_english() {
    speaking(Tongue::Es, || {
        assert_ne!(both(Key::Nothing).1, pair(Key::Nothing).1);
        plain(|| assert_eq!(both(Key::Nothing).1, pair(Key::Nothing).1, "victim: a judge reading an exported paper in the buyer's language"));
        assert_ne!(both(Key::Nothing).1, pair(Key::Nothing).1, "the language comes back");
    });
}
