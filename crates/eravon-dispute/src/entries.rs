use eravon_galeed as k1;
use eravon_scan as a3;
use eravon_standard as a1;
use eravon_watch::order::{self, Order};

use crate::{Why, Wire, a1w, case_of, small, status, why};

#[derive(Clone, Debug)]
pub struct EntryView {
    pub word: String,
    pub kind: String,
    pub signer: String,
    pub text: String,
    pub red: Option<String>,
    pub undecided: Option<String>,
    pub block: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seated {
    pub judge: String,
    pub root: String,
    pub basis: k1::Value,
}

#[derive(Clone, Debug, Default)]
pub struct Entries {
    pub rows: Vec<EntryView>,
    pub broken: bool,
    pub undecided: Option<String>,
    pub unadded: Vec<u64>,
    pub unread: Vec<u64>,
    pub seated: Vec<Seated>,
}

fn lineage(ledgers: &[(String, a3::ledger::Ledger)]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, l) in ledgers {
        for a in &l.lineage {
            if !out.iter().any(|x| x.eq_ignore_ascii_case(a)) {
                out.push(a.clone());
            }
        }
    }
    out
}


struct Read {
    ledger: a3::ledger::Ledger,
    undecided: Option<String>,
    seated: Option<Seated>,
}

fn says(u: &a3::fast::Undecided) -> String {
    match u {
        a3::fast::Undecided::Unproved(h) => format!("{} 条锚取不到证据", h.len()),
        a3::fast::Undecided::Stopped(h) => format!("结构核要补证的 {} 条锚补不完", h.len()),
    }
}

fn judge_basis(w: &Wire<'_>, seated: &str, head: u64) -> Option<(Seated, a3::fast::Fast)> {
    let regs = eravon_cands::wire::registries(w.registries).ok()?;
    let logs = eravon_cands::registry::logs_over(w.t, w.table, &regs, &[seated.to_string()]).ok()?;
    let (root, basis) = eravon_cands::judge::doc_of(&logs, seated).ok()?;
    let ev = a3::evidence::OnChain { t: w.t, table: w.table };
    let f = a3::fast::read(w.t, w.table, &ev, head, &root, &basis, &|_| false).ok()?;
    Some((Seated { judge: seated.to_ascii_lowercase(), root, basis }, f))
}

fn ledger_of(w: &Wire<'_>, seated: &str, instance: &str, logic: &str, head: u64) -> Result<Read, Why> {
    let ev = a3::evidence::OnChain { t: w.t, table: w.table };
    let class = a1::order::hex_of(&eravon_terms::derive::proxy_code_hash(logic));
    let book = a3::succession::lines(w.t, w.table, &[seated.to_string()]).map_err(|e| why(&e.name(), e.detail()))?;
    let keys = eravon_galeed::book::record_keys(&book, seated);
    let judged = judge_basis(w, seated, head);
    let root = match &judged {
        Some((s, _)) => s.root.to_ascii_lowercase(),
        None => keys.first().cloned().unwrap_or_else(|| seated.to_string()).to_ascii_lowercase(),
    };
    let mut undecided = judged.as_ref().and_then(|(_, f)| f.undecided().map(says));
    let mut senders: Vec<String> = vec![root.clone()];
    let known = judged.as_ref().map(|(_, f)| f.ledger().lineage.iter().cloned().collect::<Vec<_>>()).unwrap_or_default();
    for k in keys.into_iter().chain(known) {
        if !senders.iter().any(|s| s.eq_ignore_ascii_case(&k)) {
            senders.push(k.to_ascii_lowercase());
        }
    }
    let mine = |u: &a3::ledger::Untested| u.emitter.eq_ignore_ascii_case(instance);
    loop {
        let ws = [a3::ledger::Window::to_head(w.chain_id, w.table.facts.floor, head, vec![a3::ledger::Emitter::Class(class.clone())], senders.clone())];
        let f = a3::fast::read(w.t, w.table, &ev, head, &root, &a3::ledger::basis_of(&ws), &mine).map_err(|e| why(&e.name(), e.detail()))?;
        let here = f.ledger().clone();
        let l = match &judged {
            Some((_, j)) => a3::ledger::joined(j.ledger(), &here),
            None => here,
        };
        let more: Vec<String> = l.lineage.iter().filter(|k| !senders.iter().any(|s| s.eq_ignore_ascii_case(k))).cloned().collect();
        if more.is_empty() {
            if undecided.is_none() {
                undecided = f.undecided().map(says);
            }
            return Ok(Read { ledger: l, undecided, seated: judged.map(|(s, _)| s) });
        }
        senders.extend(more);
        senders.sort();
    }
}

fn broken_of(reads: &[(String, Read)]) -> bool {
    reads.iter().any(|(_, r)| r.undecided.is_none() && r.ledger.broken())
}


fn in_lineage(signer: &str, set: &[String]) -> bool {
    set.iter().any(|j| j.eq_ignore_ascii_case(signer))
}

fn keep(v: EntryView) -> Option<EntryView> {
    Some(v)
}


fn judges(w: &Wire<'_>, o: &Order) -> Result<Vec<String>, Why> {
    let st = status(w, &o.instance)?;
    let seats = small(&st, eravon_standard::chain::status_col::SEATS)?;
    let case = case_of(o)?;
    let mut out: Vec<String> = Vec::new();
    a1::chain::ahead_seats(w.t, w.table, &(0..seats).map(|i| (o.instance.clone(), case, i)).collect::<Vec<_>>());
    for i in 0..seats {
        let s = a1::chain::seat_of(w.t, w.table, &o.instance, &case, i)
            .map_err(a1w)?
            .value;
        let j = a1::order::hex_of(
            &s.first()
                .ok_or_else(|| why("E_DISPUTE_READ", "seatOf 没有答 judge"))?
                .addr()
                .map_err(a1w)?,
        );
        if !out.iter().any(|x| x.eq_ignore_ascii_case(&j)) {
            out.push(j);
        }
    }
    Ok(out)
}

#[cfg(feature = "net")]
#[allow(clippy::too_many_arguments)]
pub fn read(
    data: &str,
    writer: &str,
    now: u64,
    me: &str,
    w: &Wire<'_>,
    o: &Order,
    from: u64,
) -> Result<Entries, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let js = judges(w, o)?;
    let (head, _) = eravon_chain::read::height(w.t, w.table).map_err(|e| why(&e.name(), e.detail()))?;
    let mut reads: Vec<(String, Read)> = Vec::new();
    let held = std::sync::Arc::new(w.held());
    let instance = o.instance.clone();
    let logic = a1::chain::made_at(w.table.on, w.logic, &instance, &case_of(o)?).map_or_else(|| w.logic.to_string(), |(_, l)| l);
    for (j, l) in js.iter().zip(eravon_chain::read::side_by_side(js.clone(), move |j| ledger_of(&held.wire(), &j, &instance, &logic, head))) {
        reads.push((j.clone(), l?));
    }
    let ledgers: Vec<(String, a3::ledger::Ledger)> = reads.iter().map(|(j, r)| (j.clone(), r.ledger.clone())).collect();
    let blind = reads.iter().any(|(_, r)| r.undecided.is_some() || !r.ledger.unadded.is_empty() || !r.ledger.unread.is_empty());
    let mut out = Vec::new();
    let mut parts = Vec::new();
    for (v, entry) in rows_of(&ledgers, &o.instance, from, &js, blind) {
        if let Some(v) = keep(v) {
            if !v.word.is_empty() {
                let short = v.word.trim_start_matches("0x").chars().take(16).collect::<String>();
                parts.push((format!("entry-{short}.bin"), entry));
            }
            out.push(v);
        }
    }
    let mut o2 = order::load(data, me, &o.id)?;
    o2.set_extra("entries", &out.len().to_string());
    order::save(data, writer, now, me, &o2, &parts)?;
    let each = |of: fn(&a3::ledger::Ledger) -> &[u64]| {
        let mut out: Vec<u64> = Vec::new();
        for c in reads.iter().flat_map(|(_, r)| of(&r.ledger).iter()) {
            if !out.contains(c) {
                out.push(*c);
            }
        }
        out
    };
    let (unadded, unread) = (each(|l| &l.unadded), each(|l| &l.unread));
    Ok(Entries {
        rows: out,
        broken: broken_of(&reads),
        undecided: reads.iter().find_map(|(_, r)| r.undecided.clone()),
        unadded,
        unread,
        seated: reads.into_iter().filter_map(|(_, r)| r.seated).collect(),
    })
}

pub fn rows_of(ledgers: &[(String, a3::ledger::Ledger)], instance: &str, from: u64, js: &[String], blind: bool) -> Vec<(EntryView, Vec<u8>)> {
    let set = lineage(ledgers);
    let mine = |l: &a3::ledger::Ledger, tx: &str| l.emitter_of(tx).is_some_and(|e| e.eq_ignore_ascii_case(instance));
    let mut rows: Vec<(u64, String, Vec<u8>, Option<String>, Option<String>)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (_, l) in ledgers {
        for r in l.records.iter().filter(|r| mine(l, &r.tx) && r.block_number >= from) {
            if seen.iter().any(|x| x.eq_ignore_ascii_case(&r.tx)) {
                continue;
            }
            seen.push(r.tx.clone());
            let red = match &r.entry {
                None => Some("携带形读不出条目字节(框、补零或 sha256 三样之一对不上)".to_string()),
                Some(b) if k1::entry::accept(b).is_err() => Some("条目过不了 galeed/1 §4.3 的信封测试".to_string()),
                Some(_) if l.discarded_entry(&r.hash).is_some() => Some(a3::ledger::DISCARDED_SAYS.to_string()),
                Some(_) if r.verdict != k1::audit::Verdict::Counted => Some(format!("这一条锚没算数({})", r.verdict.as_str())),
                Some(_) => None,
            };
            rows.push((r.block_number, r.hash.clone(), r.entry.clone().unwrap_or_default(), red, None));
        }
        for n in l.unchecked.iter().filter(|n| n.emitter.eq_ignore_ascii_case(instance) && n.block >= from) {
            if seen.iter().any(|x| x.eq_ignore_ascii_case(&n.tx)) {
                continue;
            }
            seen.push(n.tx.clone());
            rows.push((n.block, String::new(), Vec::new(), None, Some(format!("这一条锚{}", n.reason))));
        }
    }
    rows.sort_by_key(|r| r.0);
    let mut out = Vec::new();
    for (block, word, entry, red, undecided) in rows {
        let mut v = EntryView { word, kind: String::new(), signer: String::new(), text: String::from_utf8_lossy(&entry).to_string(), red, undecided, block };
        if v.red.is_none() && v.undecided.is_none() {
            match k1::entry::accept(&entry) {
                Ok(en) => {
                    v.kind = en.value.get("entryType").and_then(k1::Value::as_str).unwrap_or_default().to_string();
                    v.signer = en.value.get("judge").and_then(k1::Value::as_str).unwrap_or_default().to_string();
                    if !in_lineage(&v.signer, &set) {
                        let said = format!("签名者 {} 不在判官世系(席上判官 {} 的世系:{})", v.signer, js.join("、"), set.join("、"));
                        if blind { v.undecided = Some(said) } else { v.red = Some(said) }
                    }
                }
                Err(t) => v.red = Some(format!("记录格式无效:{}", t.name())),
            }
        }
        out.push((v, entry));
    }
    out
}

pub fn ruled_unfound(e: &Entries) -> bool {
    !e.rows.iter().any(|r| r.red.is_none() && r.undecided.is_none() && r.kind == k1::body::JUDGMENT)
}

pub const UNFOUND: &str = "找不到这一案的裁决条";

pub fn unfound_why(e: &Entries) -> String {
    match (e.unadded.is_empty(), e.unread.is_empty()) {
        (false, _) => eravon_cands::judge::Undecided::Unadded(e.unadded.clone()).says(),
        (true, false) => eravon_cands::judge::Undecided::Unread(e.unread.clone()).says(),
        (true, true) => UNFOUND.to_string(),
    }
}

#[cfg(test)]
mod unfound_tests {
    use super::{unfound_why, Entries, UNFOUND};
    use eravon_cands::judge::Undecided;

    #[test]
    fn a_ruled_case_without_its_ruling_says_which_chain_was_not_read_before_saying_it_is_not_found() {
        let e = |unadded: Vec<u64>, unread: Vec<u64>| Entries { unadded, unread, ..Entries::default() };
        assert_eq!(Undecided::of_said(&unfound_why(&e(vec![10, 777], vec![42]))), Some(Undecided::Unadded(vec![10, 777])), "victim: a party whose judge's basis holds a chain this home never added is told so, not that the ruling is missing");
        assert_eq!(Undecided::of_said(&unfound_why(&e(Vec::new(), vec![42]))), Some(Undecided::Unread(vec![42])), "a chain added and not read now");
        assert_eq!(unfound_why(&e(Vec::new(), Vec::new())), UNFOUND, "every chain read: the ruling is not there");
    }
}
