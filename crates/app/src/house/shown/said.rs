use crate::house::seller::{Said, Tone};

pub fn said_line(name: &str, detail: &str) -> String {
    if detail.is_empty() { name } else { detail }.to_string()
}

pub fn raw_of(name: &str, detail: &str) -> String {
    if detail.is_empty() { name.to_string() } else { format!("{name} · {detail}") }
}

pub fn said_first(lang: crate::lang::Lang, name: &str, detail: &str) -> String {
    said_line(name, &crate::house::refusal::line(lang, name, detail))
}

pub fn split_raw(s: &str) -> (String, Vec<String>) {
    let mut raw = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    for part in s.split(" · ") {
        let mut words: Vec<String> = Vec::new();
        for w in part.split_whitespace() {
            let bare = w.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | ':' | '\u{ff08}' | '\u{ff09}' | '\u{ff0c}' | '\u{ff1a}' | '\u{300c}' | '\u{300d}'));
            let hex = bare.strip_prefix("0x").is_some_and(|h| h.len() >= 20 && h.chars().all(|c| c.is_ascii_hexdigit()));
            let path = bare.starts_with('/') && bare.len() > 1;
            if hex {
                raw.push(bare.to_string());
                words.push(w.replacen(bare, &eravon_orders::table::short(bare), 1));
            } else if path {
                raw.push(bare.to_string());
            } else {
                words.push(w.to_string());
            }
        }
        if !words.is_empty() {
            kept.push(words.join(" "));
        }
    }
    (kept.join(" · "), raw)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaidFace {
    pub head: String,
    pub next: String,
    pub detail: String,
    pub raw: Vec<String>,
    pub bad: bool,
}

pub fn face(lang: crate::lang::Lang, s: &Said, next: &str) -> SaidFace {
    let text = crate::house::refusal::line(lang, &s.name, &s.detail);
    let (head, raw) = split_raw(&text);
    let shown = if head.is_empty() { text.clone() } else { head };
    if s.tone == Tone::Bad {
        let mut detail = if text != s.detail && !s.detail.is_empty() { format!("{} · {}", s.name, s.detail) } else { s.name.clone() };
        for r in &raw {
            detail.push_str(" · ");
            detail.push_str(r);
        }
        let next = if next.is_empty() { crate::house::i18n::t(crate::house::i18n::Key::SaidNext) } else { next.to_string() };
        return SaidFace { head: shown, next, detail, raw: Vec::new(), bad: true };
    }
    SaidFace { head: shown, next: String::new(), detail: String::new(), raw, bad: false }
}

pub fn write_why(lang: crate::lang::Lang, cause: &'static str) -> String {
    crate::house::i18n::get_named(lang, cause).0
}

pub fn strip(lang: crate::lang::Lang, s: &Said) -> (String, &'static str) {
    match s.tone {
        Tone::Bad => (crate::house::refusal::line(lang, &s.name, &s.detail), "bad"),
        Tone::Note => (s.detail.clone(), "wait"),
        _ => (s.detail.clone(), "ok"),
    }
}

pub fn sheet_line(lang: crate::lang::Lang, said: Option<&Said>) -> Option<(String, String)> {
    let x = said.filter(|x| x.tone == Tone::Bad)?;
    Some((crate::house::refusal::line(lang, &x.name, &x.detail), raw_of(&x.name, &x.detail)))
}

#[cfg(test)]
mod split_raw_tests {
    #[test]
    fn hashes_stay_short_in_the_line_and_whole_in_the_raw_while_paths_leave() {
        let tx = "0x8c42ed5cb5009606594223c1e123785923ca64a4d238f9201e65c44b4636c966";
        let (h, r) = super::split_raw(&format!("{tx} · 21480377"));
        assert_eq!(h, format!("{} · 21480377", eravon_orders::table::short(tx)), "victim: a buyer told a direct send landed, seeing only a block number and not which transaction");
        assert_eq!(r, vec![tx.to_string()]);
        let (h, _) = super::split_raw(&format!("到期戳 · {tx}"));
        assert_eq!(h, format!("到期戳 · {}", eravon_orders::table::short(tx)));
        let (h, r) = super::split_raw("已导出提案 · /tmp/x/Downloads/p.json");
        assert_eq!((h.as_str(), r[0].as_str()), ("已导出提案", "/tmp/x/Downloads/p.json"));
        assert_eq!(super::split_raw("已保存").0, "已保存");
    }

    #[test]
    fn a_said_box_is_a_head_the_next_step_and_its_raw_words_folded() {
        use crate::house::seller::{Said, Tone};
        let lang = crate::lang::Lang::Zh;
        let bad = Said { tone: Tone::Bad, name: "E_V_DOWN".into(), detail: "下层拒了 /tmp/x/a.json".into() };
        let f = super::face(lang, &bad, "");
        assert!(f.bad && f.raw.is_empty());
        assert_eq!(f.next, crate::house::i18n::t(crate::house::i18n::Key::SaidNext), "no next given: the general one");
        assert!(f.detail.starts_with("E_V_DOWN"), "{}", f.detail);
        assert_eq!(super::face(lang, &bad, "再试").next, "再试");
        let ok = Said { tone: Tone::Ok, name: String::new(), detail: "已导出 · /tmp/x/p.json".into() };
        let f = super::face(lang, &ok, "");
        assert!(!f.bad && f.next.is_empty() && f.detail.is_empty());
        assert_eq!(f.raw, vec!["/tmp/x/p.json".to_string()]);
        assert_eq!(super::sheet_line(lang, Some(&ok)), None, "only a refusal is boxed in a sheet");
        assert_eq!(super::sheet_line(lang, Some(&bad)).map(|(_, raw)| raw), Some("E_V_DOWN · 下层拒了 /tmp/x/a.json".to_string()));
    }

    #[test]
    fn a_settings_result_is_said_in_words_with_its_tone() {
        use crate::house::seller::{Said, Tone};
        for lang in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
            let bad = Said { tone: Tone::Bad, name: "E_V_ROTATE_HELD".into(), detail: "卖家钥 0x01 上还有代币".into() };
            let (text, tone) = super::strip(lang, &bad);
            assert_eq!(tone, "bad");
            assert_eq!(text, crate::house::refusal::line(lang, &bad.name, &bad.detail), "the same words the desktop sheet says");
            assert!(!text.contains("E_V_") && !text.contains("0x01"), "victim: a phone user refused and shown an inner sentence: {text}");
            assert_eq!(super::strip(lang, &Said { tone: Tone::Ok, name: String::new(), detail: "已保存".into() }), ("已保存".to_string(), "ok"));
            assert_eq!(super::strip(lang, &Said { tone: Tone::Note, name: String::new(), detail: "进行中".into() }).1, "wait");
        }
    }
}
