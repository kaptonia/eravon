#![allow(dead_code)]

use super::common::Page;
use eravon_literals::json::{read, In};
use std::collections::BTreeSet;

const NOTES: [&str; 11] = ["confirm", "disputed", "redraw", "overdue", "pay", "deploy", "expire", "owed", "offer", "ship", "unread"];

pub fn shape() -> In {
    read(include_bytes!("../fixtures/core-shape.json")).expect("the shape reads")
}

pub fn members(v: Option<&In>) -> Vec<(String, In)> {
    match v {
        Some(In::Obj(m)) => m.clone(),
        _ => Vec::new(),
    }
}

fn fits(v: &In, ty: &str, types: &In) -> bool {
    if let Some(t) = ty.strip_suffix('?') {
        return *v == In::Null || fits(v, t, types);
    }
    if let Some(t) = ty.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        return v.as_arr().is_some_and(|a| a.iter().all(|x| fits(x, t, types)));
    }
    if let Some(words) = ty.strip_prefix('=') {
        let notes = ty.contains("confirm|") && ty.contains("owed") && !ty.contains("advance");
        return v.as_str().is_some_and(|s| words.split('|').any(|w| w == s) || (notes && NOTES.contains(&s)) || (ty.contains("box|check") && s == "clock"));
    }
    if let Some(t) = ty.strip_prefix('@') {
        let want = members(types.get(t));
        let In::Obj(have) = v else { return false };
        return !want.is_empty() && have.len() == want.len() && want.iter().all(|(k, t)| v.get(k).is_some_and(|x| fits(x, t.as_str().expect("a type"), types)));
    }
    match ty {
        "int" => matches!(v, In::Int(n) if *n >= 0),
        "secs" => matches!(v, In::Int(n) if *n > 1_000_000_000),
        "amount" => v.as_str().is_some() || v.get("shown").and_then(In::as_str).is_some(),
        "row" => v.as_arr().is_some_and(|a| (2..=4).contains(&a.len()) && a[0].as_str().is_some()),
        "hash" => v.as_str().is_some_and(|s| s.trim_start_matches("0x").len() == 64),
        "object" => matches!(v, In::Obj(_)),
        "{string}" => matches!(v, In::Obj(m) if m.iter().all(|(_, x)| x.as_str().is_some())),
        "bool" => matches!(v, In::Bool(_)),
        "address" => v.as_str().is_some_and(|s| s.is_empty() || ([42, 66].contains(&s.len()) && s.starts_with("0x"))),
        "string" | "secret" => v.as_str().is_some(),
        other => panic!("type {other}"),
    }
}

fn off(v: &In, ty: &str, types: &In, at: &str, out: &mut BTreeSet<String>) {
    if fits(v, ty, types) {
        return;
    }
    let t = ty.trim_end_matches('?');
    if let (Some(t), Some(a)) = (t.strip_prefix('[').and_then(|t| t.strip_suffix(']')), v.as_arr()) {
        return a.iter().for_each(|x| off(x, t, types, &format!("{at}[]"), out));
    }
    if let (Some(t), In::Obj(have)) = (t.strip_prefix('@'), v) {
        let want = members(types.get(t));
        for (k, t) in &want {
            match v.get(k) {
                None => drop(out.insert(format!("{at} lacks {k}: {t:?}"))),
                Some(x) => off(x, t.as_str().expect("a type"), types, &format!("{at}.{k}"), out),
            }
        }
        out.extend(have.iter().filter(|(k, _)| !want.iter().any(|(w, _)| w == k)).map(|(k, _)| format!("{at} says {k}, which the shape does not name")));
        return;
    }
    out.insert(format!("{at}: {v:?} is no {ty}"));
}

pub fn check(p: &Page, seen: &mut BTreeSet<String>) {
    let bad = wrong(p, seen);
    assert!(bad.is_empty(), "victim: a screen that cannot be drawn:\n{}", bad.into_iter().collect::<Vec<_>>().join("\n"));
}

pub fn wrong(p: &Page, seen: &mut BTreeSet<String>) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    let s = shape();
    let (types, pages) = (s.get("types").expect("types"), s.get("pages").expect("pages"));
    for (name, def) in members(Some(pages)) {
        let Some(page) = p.page(&name) else { continue };
        let state = page.get("state").and_then(In::as_str);
        match state {
            None => assert!(["shell", "vault"].contains(&name.as_str()), "{name}"),
            Some(s) => {
                let sub = if s == name { "" } else { s.strip_prefix(&format!("{name}.")).expect("a state of its own") };
                if !def.get("states").and_then(In::as_arr).expect("states").iter().any(|x| x.as_str() == Some(sub)) {
                    all.insert(format!("{name} has no state {sub:?}"));
                }
                seen.insert(s.to_string());
            }
        }
        let fields = members(def.get("fields"));
        let mut bad = BTreeSet::new();
        for (k, ty) in &fields {
            match page.get(k) {
                None => drop(bad.insert(format!("lacks {k}"))),
                Some(v) => off(v, ty.as_str().expect("a type"), types, k, &mut bad),
            }
        }
        bad.extend(members(Some(&page)).iter().filter(|(k, _)| k != "state" && !fields.iter().any(|(f, _)| f == k)).map(|(k, _)| format!("says {k}, which the shape does not name")));
        all.extend(bad.into_iter().map(|b| format!("{} {b}", state.unwrap_or(&name))));
    }
    all
}

pub fn answered(p: &Page, r: &eravon_web_core::Reply) {
    use eravon_literals::json::{write, Out};
    let s = shape();
    let want = members(s.get("answer"));
    let said = read(&write(&Out::O(r.out(p.web.lang())))).expect("reads");
    for (k, v) in members(Some(&said)) {
        let ty = want.iter().find(|(n, _)| *n == k).unwrap_or_else(|| panic!("an answer has no {k}")).1.as_str().expect("a type").trim_end_matches('?').to_string();
        assert!(if ty == "object" { matches!(v, In::Obj(_)) } else { fits(&v, &ty, s.get("types").expect("types")) }, "{k}: {v:?} is no {ty}");
    }
    if let Some(to) = said.get("goto").and_then(In::as_str) {
        let (screen, sub) = to.split_once('.').unwrap_or((to, ""));
        let states = s.get("pages").and_then(|p| p.get(screen)).and_then(|p| p.get("states")).and_then(In::as_arr).unwrap_or_else(|| panic!("no screen {screen}"));
        assert!(states.iter().any(|x| x.as_str() == Some(sub)) || (screen == "home" && sub.is_empty()), "{to}");
    }
}
