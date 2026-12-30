use super::ops;
use crate::house::act::Act;
use crate::shell::Shell;
use eravon_casepost::letter::{self, Type};
use eravon_casepost::transcript::{Paper, Params, Person};
use eravon_literals::json::Out;

pub const SHEET: &str = "chat-evidence";

fn words(line: &eravon_casepost::letter::Line, title: &str) -> Vec<(String, String)> {
    use crate::house::i18n::{t, Key};
    let line_name = if *line == eravon_casepost::letter::Line::Group { t(Key::MsgLineAll) } else { t(Key::PlCands) };
    vec![
        ("title".into(), format!("{} · {title}", t(Key::MsgPaperTitle))),
        ("line".into(), crate::fill!(Key::MsgPaperLine; line_name)),
        ("made".into(), t(Key::MsgPaperMade)),
        ("bytes".into(), t(Key::MsgPaperBytes)),
        ("sha256".into(), "SHA-256".into()),
        ("foot".into(), t(Key::MsgPaperFoot)),
    ]
}

pub const SEND_FLAGS: [&str; 4] = ["gas-limit", "max-fee", "priority-fee", "wait"];

pub struct Asked {
    pub instance: String,
    pub ids: Vec<String>,
    pub send: bool,
    pub out: Option<String>,
    pub opts: Vec<(String, String)>,
}

pub fn asked(a: &Act) -> Result<Asked, String> {
    let instance = a.arg("instance")?;
    let mut ids: Vec<String> = Vec::new();
    for id in a.opt("messages").unwrap_or_default().split(',').map(|x| x.trim().to_ascii_lowercase()).filter(|x| !x.is_empty()) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return Err("E_ARGS: --messages".into());
    }
    let opts = SEND_FLAGS.iter().filter_map(|k| a.opt(k).filter(|v| !v.trim().is_empty()).map(|v| (k.to_string(), v.to_string()))).collect();
    Ok(Asked { instance, ids, send: a.opt("send") == Some("true"), out: a.opt("out").filter(|v| !v.trim().is_empty()).map(str::to_string), opts })
}

pub struct Built {
    pub files: Vec<(String, Vec<u8>)>,
}

pub fn paper(x: &super::page::Ask, ids: &[String], c: &super::ops::CaseRef) -> Result<Built, String> {
    let (data, me) = (x.data.as_str(), x.me.as_str());
    let book = ops::book_of(data, me, c)?;
    let picked: Vec<&super::keep::Stored> = ids.iter().map(|i| book.entries.iter().find(|e| e.letter.id_hex() == *i).ok_or_else(|| ops::no(ops::E_NO_MESSAGE, i))).collect::<Result<_, _>>()?;
    if picked.iter().any(|e| e.line != picked[0].line) {
        return Err(ops::no(ops::E_PICK_LINE, "the messages are on different lines"));
    }
    let pairs = super::hidden::pairs(data, me, &book);
    if let Some(e) = picked.iter().find(|e| pairs.stand(&e.letter.id_hex()).is_some()) {
        return Err(ops::no(ops::E_NOT_FILE, format!("{} only stands in for a message hidden from the judge", e.letter.id_hex())));
    }
    let mk = ops::me_of(&x.s, me)?;
    let m = ops::members_of(data, me, &c.case, x.one_act).map_err(ops::said)?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut letters = Vec::new();
    let mut keys_of = Vec::new();
    for e in &picked {
        let l = letter::read(&e.letter).ok_or_else(|| ops::no(ops::E_NO_MESSAGE, e.letter.id_hex()))?;
        if !matches!(l.kind, Type::Note | Type::File) {
            return Err(ops::no(ops::E_NOT_FILE, format!("{} is not a message or a file", e.letter.id_hex())));
        }
        if let (Some(b), Some(k)) = (l.blobs.first(), e.keys.first()) {
            let plain = eravon_casepost::book::get_file(b, k, &[], &mk.comm, x.now).map_err(|r| {
                let e = ops::refused(r);
                let (n, d) = e.split_once(": ").unwrap_or((e.as_str(), ""));
                format!("{n}: {} · {d}", b.name)
            })?;
            files.push((b.name.clone(), plain));
        }
        letters.push(e.letter.clone());
        keys_of.push(e.letter.pubkey);
    }
    let made = picked.iter().map(|e| e.letter.created_at).max().unwrap_or(0);
    let (bindings, answered) = eravon_casepost::post::bindings_asked(&keys_of, made);
    let (people, words) = crate::lang::plain(|| (people_of(&m, crate::house::i18n::current()), words(&picked[0].line, &c.title)));
    let zone_minutes = i32::try_from(eravon_orders::when::offset_at(made) / 60).unwrap_or(0);
    let sheet = Paper { params: Params { zone_minutes, made, line: picked[0].line.word(), by: me.to_string(), people, words }, letters, bindings };
    let html = eravon_casepost::transcript::render(&sheet).map_err(ops::refused)?;
    judge_reads(&html, answered)?;
    let mut out = vec![(super::rows::TRANSCRIPT.to_string(), html.into_bytes())];
    for (i, (n, b)) in files.into_iter().enumerate() {
        let mut name = packed_name(i, &n);
        if out.iter().any(|(x, _)| *x == name) {
            name = packed_name(i, "");
        }
        out.push((name, b));
    }
    Ok(Built { files: out })
}

fn judge_reads(html: &str, answered: bool) -> Result<(), String> {
    match eravon_casepost::transcript::verify(html, None) {
        Ok(_) => Ok(()),
        Err(r) if !answered && r.name == eravon_casepost::refuse::TRANSCRIPT_UNBOUND => Err(ops::no(eravon_casepost::refuse::RELAY_DOWN, r.detail)),
        Err(r) => Err(ops::refused(r)),
    }
}

pub fn people_of(m: &eravon_casepost::member::Members, lang: crate::house::i18n::Lang) -> Vec<Person> {
    m.parties.iter().chain(m.judges.iter()).map(|p| Person { address: p.address.clone(), role: super::words::seat_word_in(lang, &ops::role_word(m, &p.address)), label: String::new() }).collect()
}

pub use eravon_dispute::evidence::packed_name;

fn said_of(s: crate::house::seller::Said) -> String {
    format!("{}: {}", s.name, s.detail)
}

fn why_of((n, d): (String, String)) -> String {
    format!("{n}: {d}")
}

pub fn named(f: &eravon_cli::fault::Fault) -> (String, String) {
    match f {
        eravon_cli::fault::Fault::Down { token, why, .. } => (token.clone(), why.clone()),
        other => (other.name().to_string(), other.detail()),
    }
}

pub fn fault_of(f: eravon_cli::fault::Fault) -> String {
    let (n, d) = named(&f);
    format!("{n}: {d}")
}

fn file_rows(files: &[(String, Vec<u8>)]) -> Out {
    Out::A(
        files
            .iter()
            .map(|(n, b)| {
                Out::O(vec![("bytes", Out::N(b.len() as u64)), ("name", Out::S(n.clone())), ("sha256", Out::S(eravon_casepost::hexs::prefixed(&eravon_casepost::file::sha256(b))))])
            })
            .collect(),
    )
}

fn fee_of(w: &eravon_cli::shared::Wire, me: &str, call: &eravon_standard::call::Call, chain: u64) -> Out {
    match eravon_cli::send::plan(w, me, &[eravon_cli::send::Leg::Call(call)], &eravon_cli::send::Opts::default()) {
        Ok(p) => {
            let c = p.cost;
            let lang = crate::lang::lang();
            let short = (!c.covered()).then(|| crate::house::refusal::fee_line(lang, &eravon_cli::send::fee_short(chain, &c.balance, &c.need).detail()).unwrap_or_default());
            Out::O(vec![("fee", Out::S(crate::house::gasusd::fee(chain, lang, &c.need).shown)), ("short", short.map_or(Out::Null, Out::S))])
        }
        Err(f) => Out::O(vec![("unread", Out::S(fault_of(f)))]),
    }
}

fn copied_out(out: &str, name: &str, files: &[(String, Vec<u8>)]) -> Result<String, String> {
    let dir = ops::land_dir(out, name)?;
    for (n, b) in files {
        ops::land(&dir, n, &eravon_casepost::file::sha256(b), b)?;
    }
    Ok(dir)
}

pub fn buyer_sender<'a>(k: &'a eravon_wallet::tx::Keep<'a>, w: &'a eravon_cli::shared::Wire, me: &'a str, key: &'a dyn Fn() -> eravon_cli::fault::R<[u8; 32]>, opts: &'a eravon_cli::send::Opts, tag: &'a eravon_wallet::tx::Tag, still: &'a dyn Fn() -> bool) -> impl FnMut(&eravon_standard::call::Call) -> Result<String, (String, String)> + 'a {
    move |call| {
        if !still() {
            return Err(("E_P6_STALE".into(), crate::house::i18n::t(crate::house::i18n::Key::ErrESTORESTALE)));
        }
        eravon_wallet::tx::post(k, w, me, key, opts, call, "0", tag).map_err(|f| (f.token, f.detail))
    }
}

pub fn ctx_of(s: &eravon_vault::session::Session, data: &str, now: u64, seat: eravon_store::vault::Seat, me: &str, chain: u64) -> Result<eravon_cli::home::Ctx, String> {
    let session = s.fork().map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
    let mut ctx = eravon_cli::home::session_ctx(data.to_string(), now, crate::house::seam::WRITER.to_string(), seat, session);
    ctx.settle_chain(Some(chain), false, Some(me));
    Ok(ctx)
}

pub fn flags_of(instance: &str, case_id: &str, chain: u64, me: &str, send: bool, opts: &[(String, String)]) -> Result<eravon_cli::shared::Flags, String> {
    let chain = chain.to_string();
    let mut pairs: Vec<(&str, &str)> = vec![("instance", instance), ("case", case_id), ("chain", &chain), ("address", me)];
    if send {
        pairs.push(("send", "true"));
    }
    pairs.extend(opts.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    Ok(eravon_cli::shared::Flags::named(&pairs))
}

#[derive(Clone, Copy)]
struct At<'a> {
    w: &'a eravon_cli::shared::Wire,
    party: &'a str,
    instance: &'a str,
    case_hex: &'a str,
    case_id: [u8; 32],
}

struct Package {
    ev: eravon_dispute::evidence::Evidence,
    held: eravon_dispute::seal::Held,
    files: Vec<(String, Vec<u8>)>,
}

enum From {
    Sealed(eravon_dispute::papers::Paper),
    Folder(String),
}

struct Kept {
    mark: String,
    from: From,
    html: String,
    by: String,
}

enum Group {
    Lodged(Package, String),
    Made(Package),
    New,
}

fn whole(ev: eravon_dispute::evidence::Evidence, held: eravon_dispute::seal::Held) -> Package {
    let mut files: Vec<(String, Vec<u8>)> = held.files().iter().map(|(n, _, b)| (n.clone(), b.clone())).collect();
    files.sort_by_key(|(n, _)| n != super::rows::TRANSCRIPT);
    Package { ev, held, files }
}

fn package_at(folder: &str, at: &At<'_>) -> Result<Package, (String, String)> {
    let (items, origins) = eravon_dispute::evidence::items("", None, None, Some(folder))?;
    let ev = eravon_dispute::evidence::sheet_for(items, origins, at.party, at.instance, at.case_hex, at.w.chain_id, &at.w.logic, None)?;
    let held = eravon_dispute::seal::held(&ev.origins, &ev.bytes)?;
    Ok(whole(ev, held))
}

fn package_of(files: Vec<(String, Vec<u8>)>, at: &At<'_>) -> Result<Package, (String, String)> {
    let (items, origins) = eravon_dispute::evidence::listed(&files)?;
    let ev = eravon_dispute::evidence::sheet_for(items, origins, at.party, at.instance, at.case_hex, at.w.chain_id, &at.w.logic, None)?;
    let held = eravon_dispute::papers::held(&ev.bytes, files)?;
    Ok(whole(ev, held))
}

fn group_of(x: &super::page::Ask, ids: &[String], chain: u64, at: &At<'_>) -> Result<Group, String> {
    let mine = eravon_vault::store::keys_of(&x.data, &x.me).unwrap_or_else(|_| vec![x.me.to_ascii_lowercase()]);
    let same = |p: &Paper| mine.iter().any(|k| k.eq_ignore_ascii_case(&p.params.by)) && p.letters.iter().all(|l| ids.contains(&l.id_hex())) && ids.iter().all(|i| p.letters.iter().any(|l| l.id_hex() == *i));
    let mut kept: Vec<Kept> = Vec::new();
    let mut read = |mark: String, from: From, html: Option<Vec<u8>>| {
        let Some(html) = html.and_then(|b| String::from_utf8(b).ok()) else { return };
        if let Some(p) = eravon_casepost::transcript::read(&html).ok().filter(same) {
            kept.push(Kept { mark, from, html, by: p.params.by.to_ascii_lowercase() });
        }
    };
    let owners = super::facts::lineage(&x.data, &x.me);
    for p in eravon_dispute::papers::all(&x.data, &owners, chain, at.instance).map_err(why_of)? {
        let html = eravon_dispute::papers::file(&x.data, &p, super::rows::TRANSCRIPT);
        read(crate::house::seam::evidence_mark(&p.manifest), From::Sealed(p), html);
    }
    for (mark, folder) in crate::house::seam::evidence_dirs(&x.data, chain, at.instance).map_err(|e| ops::no("E_APP_IO", e))? {
        let html = std::fs::read(std::path::Path::new(&folder).join(super::rows::TRANSCRIPT)).ok();
        read(mark, From::Folder(folder), html);
    }
    if kept.is_empty() {
        return Ok(Group::New);
    }
    let made_as = |manifest: &str| kept.iter().find(|k| k.mark == crate::house::seam::evidence_mark(manifest));
    let open = |k: &Kept| {
        let by_then = if x.seat == eravon_store::vault::Seat::Seller { At { party: &k.by, ..*at } } else { *at };
        match &k.from {
            From::Folder(d) => package_at(d, &by_then),
            From::Sealed(p) => package_of(eravon_dispute::papers::files(&x.data, p).ok_or_else(|| (eravon_dispute::seal::E_SEAL_CHANGED.to_string(), p.manifest.clone()))?, &by_then),
        }
    };
    let dw = eravon_dispute::Wire { t: &at.w.t, table: &at.w.table, chain_id: at.w.chain_id, logic: &at.w.logic, registries: &at.w.registries };
    let on_chain = eravon_dispute::view::commits_by(&dw, at.instance, &mine).map_err(why_of)?.into_iter().find(|(m, _)| made_as(m).is_some());
    let done = match on_chain {
        Some(d) => Some(d),
        None => {
            let mut key = x.s.own_key(&x.me, &x.me).map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
            let got = eravon_cli::shared::commit_in_flight(at.w, &x.me, &key, at.instance, &at.case_id, &|m| made_as(m).is_some());
            key.iter_mut().for_each(|b| *b = 0);
            got.map_err(fault_of)?
        }
    };
    if let Some((k, manifest, tx)) = done.and_then(|(m, tx)| Some((made_as(&m)?, m, tx))) {
        let place = match &k.from {
            From::Folder(d) => d.clone(),
            From::Sealed(p) => p.manifest.clone(),
        };
        let changed = |why: String| ops::no(eravon_dispute::seal::E_SEAL_CHANGED, format!("{place}: {why} · {tx}"));
        let p = open(k).map_err(|e| changed(why_of(e)))?;
        if !eravon_standard::order::hex_of(&p.ev.manifest).eq_ignore_ascii_case(&manifest) {
            return Err(changed(manifest));
        }
        return Ok(Group::Lodged(p, tx));
    }
    let sound = |k: &Kept| {
        eravon_casepost::transcript::verify(&k.html, None).ok().filter(|_| k.by.eq_ignore_ascii_case(&x.me))?;
        open(k).ok().filter(|p| k.mark == crate::house::seam::evidence_mark(&eravon_standard::order::hex_of(&p.ev.manifest)))
    };
    Ok(kept.iter().find_map(sound).map_or(Group::New, Group::Made))
}

pub fn run(x: super::page::Ask, q: &Asked) -> Result<Out, String> {
    let c = super::case_ref(&x.data, &x.me, x.seat, &q.instance)?;
    let instance = c.case.venue.to_ascii_lowercase();
    let case_hex = c.case.case_id.to_ascii_lowercase();
    let w = crate::house::orders::wire_on(&x.data, &x.me, c.case.chain).map_err(said_of)?;
    let party = match x.seat {
        eravon_store::vault::Seat::Buyer => {
            let dw = eravon_dispute::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
            eravon_dispute::settle::opened(&dw, &instance).map_err(why_of)?.2.to_ascii_lowercase()
        }
        eravon_store::vault::Seat::Seller => x.me.to_ascii_lowercase(),
    };
    let case_id = eravon_standard::order::b32_of("案号", &case_hex).map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
    let at = At { w: &w, party: &party, instance: &instance, case_hex: &case_hex, case_id };
    let group = group_of(&x, &q.ids, c.case.chain, &at)?;
    let messages = q.ids.len() as u64;
    if !q.send {
        let (files, manifest, tx) = match group {
            Group::Lodged(p, tx) => (p.files, p.ev.manifest, Some(tx)),
            Group::Made(p) => (p.files, p.ev.manifest, None),
            Group::New => {
                let built = paper(&x, &q.ids, &c)?;
                let ev = listed_at(&built.files, &at)?;
                (built.files, ev.manifest, None)
            }
        };
        let call = eravon_standard::call::Action::Commit { case_id, manifest }.call(&instance).map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
        let mut m = vec![
            ("fee", fee_of(&w, &x.me, &call, c.case.chain)),
            ("files", file_rows(&files)),
            ("instance", Out::S(instance.clone())),
            ("manifest", Out::S(eravon_standard::order::hex_of(&manifest))),
            ("messages", Out::N(messages)),
            ("ok", Out::B(true)),
            ("quote", Out::B(true)),
        ];
        if let Some(tx) = tx {
            m.push(("already", Out::B(true)));
            let id = eravon_dispute::outbox::record_id(&instance, &eravon_standard::order::hex_of(&manifest));
            if eravon_dispute::outbox::list(&x.data, &x.me).is_ok_and(|all| all.iter().all(|s| s.id != id)) {
                m.push(("owed", Out::B(true)));
            }
            m.push(("txHash", Out::S(tx)));
        }
        m.extend(eravon_cli::shared::tx_rows(&call, "0"));
        m.sort_by(|a, b| a.0.cmp(b.0));
        return Ok(Out::O(m));
    }
    let (p, tx) = match group {
        Group::Lodged(p, tx) => (p, Some(tx)),
        Group::Made(p) => (p, None),
        Group::New => {
            let built = paper(&x, &q.ids, &c)?;
            let manifest = eravon_standard::order::hex_of(&listed_at(&built.files, &at)?.manifest);
            eravon_dispute::papers::keep(&x.data, crate::house::seam::WRITER, x.now, &x.me, c.case.chain, &instance, &manifest, &built.files).map_err(why_of)?;
            let p = package_of(built.files, &at).map_err(why_of)?;
            (p, None)
        }
    };
    let manifest = eravon_standard::order::hex_of(&p.ev.manifest);
    let copy = match &q.out {
        Some(o) => Some(copied_out(o, &format!("{}-{}", crate::house::post::title_of(&c.case), crate::house::seam::evidence_mark(&manifest)), &p.files)?),
        None => None,
    };
    let ctx = ctx_of(&x.s, &x.data, x.now, x.seat, &x.me, c.case.chain)?;
    let flags = flags_of(&instance, &case_hex, c.case.chain, &x.me, true, &q.opts)?;
    let lodge = eravon_cli::shared::Lodge { who: &x.me, instance: &instance, case_id, ev: &p.ev, messages, held: Some(&p.held) };
    let got = match tx {
        Some(tx) => eravon_cli::shared::evidence_already(&ctx, &flags, &w, &lodge, tx, &Ok(p.held.clone())),
        None => {
            ops::card_out(&ops::laid(Some(&x.s), &x.data, x.now, true), &x.me);
            lodged(&x, &ctx, &flags, &w, &lodge)?
        }
    };
    let Out::O(mut m) = got else { return Err(ops::no("E_APP_IO", "the commit answered no object")) };
    m.retain(|(k, _)| !matches!(*k, "files" | "ok"));
    m.push(("files", file_rows(&p.files)));
    m.push(("messages", Out::N(messages)));
    m.push(("out", copy.map_or(Out::Null, Out::S)));
    m.push(("send", Out::B(true)));
    m.retain(|(k, _)| !matches!(*k, "detail" | "downToken" | "layer" | "token"));
    Ok(eravon_cli::shared::staged_answer("desk", m))
}

fn listed_at(files: &[(String, Vec<u8>)], at: &At<'_>) -> Result<eravon_dispute::evidence::Evidence, String> {
    let (items, _) = eravon_dispute::evidence::listed(files).map_err(why_of)?;
    eravon_dispute::evidence::sheet_for(items, Default::default(), at.party, at.instance, at.case_hex, at.w.chain_id, &at.w.logic, None).map_err(why_of)
}

fn lodged(x: &super::page::Ask, ctx: &eravon_cli::home::Ctx, flags: &eravon_cli::shared::Flags, w: &eravon_cli::shared::Wire, lodge: &eravon_cli::shared::Lodge<'_>) -> Result<Out, String> {
    let opts = eravon_cli::send::Opts::of(flags).map_err(fault_of)?;
    let k = eravon_wallet::tx::Keep { data: &x.data, writer: crate::house::seam::WRITER, owner: &x.me };
    let key = || x.s.own_key(&x.me, &x.me).map_err(|e| eravon_cli::fault::Fault::Arg(format!("{}:{}", e.name(), e.detail())));
    let tag = eravon_wallet::tx::Tag::of(eravon_wallet::tx::Kind::Commit, lodge.instance);
    let still = || true;
    let mut send = buyer_sender(&k, w, &x.me, &key, &opts, &tag, &still);
    eravon_cli::shared::evidence_commit(ctx, flags, w, lodge, eravon_cli::shared::Via::Given(&mut send)).map_err(fault_of)
}


pub fn landed(sh: &mut Shell, out: &Out) {
    use super::rows::{flag, text};
    if flag(out, "quote") {
        sh.desk.post.quote = Some(Ok(out.clone()));
        return;
    }
    sh.desk.post.quote = None;
    sh.desk.post.pick_none();
    if !flag(out, "send") {
        return;
    }
    let instance = text(out, "instance");
    sh.desk.post.evidence_sent = Some(instance.clone());
    if !sh.desk.post.instance.eq_ignore_ascii_case(&instance) {
        sh.desk.post.stand_on(&instance, "judge");
    } else if !sh.desk.one_act {
        let _ = crate::house::exec::run(sh, &Act::with(crate::house::action::Action::MsgLine, &[("instance", &instance), ("line", "judge")]));
    }
}

#[cfg(test)]
mod tests {
    use crate::lang::{speaking, Tongue};

    #[test]
    fn the_transcript_a_judge_reads_is_headed_in_english_under_the_phones_other_languages() {
        let heads = |t| speaking(t, || crate::lang::plain(|| super::words(&eravon_casepost::letter::Line::Group, "Tea")));
        let en = heads(Tongue::En);
        for t in [Tongue::Es, Tongue::Ar, Tongue::Fr, Tongue::Id] {
            assert_eq!(heads(t), en, "victim: a judge handed evidence headed in {t:?}");
        }
    }
}
