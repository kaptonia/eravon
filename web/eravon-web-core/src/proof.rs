use crate::acting::What;
use crate::chat::delivery_words;
use crate::fmt::{dot, native, row};
use crate::own::{owned, Own};
use crate::say::{arr_of, bool_of, fill, list, maybe, num_of, obj, say, str_of, text, Word};
use crate::web::{Args, Go, How, Trouble, Web};
use eravon_casepost::host::{Host as _, Said};
use eravon_casepost::letter::{self, Line, Type};
use eravon_casepost::outbox::{self, File, Staged};
use eravon_casepost::post::{self, CaseRef};
use eravon_casepost::transcript::{self, Params, Person};
use eravon_evidence_case::seal;
use eravon_evidence_case::sheet::{self, Sheet};
use eravon_literals::json::{Out, Raw};
use eravon_web_post::desk::{Paper, Slot};
use eravon_web_post::ship::Bought;
use eravon_web_post::{Air, House};
use eravon_casepost::wire::Wire as _;
use std::rc::Rc;

pub(crate) type Staging = Slot<Result<(), Said>>;

pub(crate) type Quoting = Slot<Result<Vec<(String, Vec<u8>)>, Said>>;

pub(crate) const TRANSCRIPT: &str = "transcript.html";
const LEFT_SECS: u64 = 86_400;

#[derive(Clone, Debug, Default)]
pub struct Picked {
    pub files: Vec<(String, Vec<u8>)>,
    bad: Option<String>,
    note: String,
    sheet: Option<Sheet>,
    n: Option<u64>,
    messages: u64,
    done: bool,
    refused: Option<Said>,
    pub sealed: Sealing,
}

#[derive(Clone, Debug, Default)]
pub struct Sealing {
    done: Option<Vec<String>>,
    said: Option<Said>,
    job: Option<u64>,
}

fn hexed(m: &[u8; 32]) -> String {
    eravon_standard::order::hex_of(m)
}

async fn keeps(h: Rc<House>, air: Air, c: CaseRef, sheet: Sheet, files: Vec<File>, messages: u64) -> Result<(), Said> {
    let id = outbox::record_id(&c.case.venue, &hexed(&sheet.manifest));
    h.keeps_paper(&id, &Paper { manifest: sheet.bytes.clone(), files });
    let me = h.who(&c.case.venue);
    if !outbox::list(&*h, &me)?.iter().any(|s| s.id == id) {
        outbox::stage(&*h, &me, &c.case.venue, c.case.chain, &c.case.case_id, &sheet.bytes, &outbox::Origins::default(), &[], None, outbox::FROM_EVIDENCE, h.now())?;
        outbox::count(&*h, &me, &id, messages)?;
    }
    if air.kept().await { Ok(()) } else { Err(("E_WEB_STORE".into(), "the browser did not store it".into())) }
}

async fn papers(h: Rc<House>, air: Air, c: CaseRef, ids: Vec<String>, people: Vec<Person>, words: [Vec<(String, String)>; 2], zone: i32) -> Result<Vec<(String, Vec<u8>)>, Said> {
    let no = |n: &str, d: String| (n.to_string(), d);
    let of = |r: eravon_casepost::refuse::Refusal| (r.name.to_string(), r.detail);
    let me = h.who(&c.case.venue);
    let book = post::books(&*h, &me)?.into_iter().find(|b| b.case.as_ref() == Some(&c.case)).ok_or_else(|| no(post::E_NO_MESSAGE, c.title.clone()))?;
    let picked: Vec<_> = ids.iter().map(|i| book.entries.iter().find(|e| e.letter.id_hex() == *i).ok_or_else(|| no(post::E_NO_MESSAGE, i.clone()))).collect::<Result<_, _>>()?;
    let Some(first) = picked.first() else { return Err(no(post::E_NO_MESSAGE, String::new())) };
    if picked.iter().any(|e| e.line != first.line) {
        return Err(no(E_PICK_LINE, "the messages are on different lines".into()));
    }
    let mk = eravon_casepost::book::Me::of(&*h, &me)?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for e in &picked {
        let l = letter::read(&e.letter).ok_or_else(|| no(post::E_NO_MESSAGE, e.letter.id_hex()))?;
        if !matches!(l.kind, Type::Note | Type::File) {
            return Err(no(post::E_NOT_FILE, format!("{} is not a message or a file", e.letter.id_hex())));
        }
        if let (Some(b), Some(k)) = (l.blobs.first(), e.keys.first()) {
            let plain = eravon_casepost::book::get_file_over(&air, b, k, &[], &mk.comm, h.now()).await.map_err(|r| no(r.name, format!("{} \u{b7} {}", b.name, r.detail)))?;
            files.push((b.name.clone(), plain));
        }
    }
    let made = picked.iter().map(|e| e.letter.created_at).max().unwrap_or(0);
    let keys: Vec<[u8; 32]> = picked.iter().map(|e| e.letter.pubkey).collect();
    let (bindings, answered) = post::bindings_asked_over(&air, &keys, made).await;
    let [group, private] = words;
    let words = if first.line == Line::Group { group } else { private };
    let sheet = transcript::Paper { params: Params { zone_minutes: zone, made, line: first.line.word(), by: me.clone(), people, words }, letters: picked.iter().map(|e| e.letter.clone()).collect(), bindings };
    let html = transcript::render(&sheet).map_err(of)?;
    match transcript::verify(&html, None) {
        Ok(_) => {}
        Err(r) if !answered && r.name == eravon_casepost::refuse::TRANSCRIPT_UNBOUND => return Err(no(eravon_casepost::refuse::RELAY_DOWN, r.detail)),
        Err(r) => return Err(of(r)),
    }
    let mut out = vec![(TRANSCRIPT.to_string(), html.into_bytes())];
    for (i, (n, b)) in files.into_iter().enumerate() {
        let mut name = sheet::packed_name(i, &n);
        if out.iter().any(|(x, _)| *x == name) {
            name = sheet::packed_name(i, "");
        }
        out.push((name, b));
    }
    Ok(out)
}

pub const E_PICK_LINE: &str = "E_MSG_PICK_LINE";

impl Web {
    pub(crate) fn proof_place(&self) -> Option<String> {
        let c = self.order_at()?.at.case;
        Some(format!("{} {}", c.chain, c.venue.to_ascii_lowercase()))
    }

    pub(crate) fn proof_manifest(&self, key: &str) -> Option<[u8; 32]> {
        if self.proof_place().as_deref() != Some(key) {
            return None;
        }
        self.hold.proof.sheet.as_ref().map(|s| s.manifest)
    }

    pub(crate) fn stages_proof(&mut self) -> Option<Staging> {
        let c = self.order_at()?.at;
        let (sheet, messages) = (self.hold.proof.sheet.clone()?, self.hold.proof.messages);
        let files = self.hold.proof.files.iter().map(|(n, b)| (n.clone(), sheet::MEDIA.to_string(), b.clone())).collect();
        Some(self.desk.as_mut()?.start(move |h, air| keeps(h, air, c, sheet, files, messages)))
    }

    pub(crate) fn proof_lodged(&mut self, key: &str, manifest: &[u8; 32], ok: bool) {
        if !ok {
            return;
        }
        let (Some(h), Some(instance)) = (self.house(), key.split(' ').nth(1)) else { return };
        h.lodges(instance, [hexed(manifest)]);
        if self.proof_manifest(key) == Some(*manifest) {
            self.hold.proof.done = true;
        }
    }

    pub(crate) fn proof_done(&self) -> &'static str {
        let kept = self.hold.proof.sheet.as_ref().zip(self.order_at()).is_some_and(|(s, o)| {
            let id = outbox::record_id(&o.at.case.venue, &hexed(&s.manifest));
            self.kept_out(self.hold.chat.n).iter().any(|x| x.id == id)
        });
        match (kept, self.mail().is_some_and(|m| m.on)) {
            (false, _) => "done-not-kept",
            (_, false) => "done-not-queued",
            _ => "done",
        }
    }

    pub(crate) fn proof_looks(&mut self) {
        let Some(h) = self.house() else { return };
        let Some((chain, judge)) = h.pick_wanted().filter(|_| !self.runs(self.hold.proof.sealed.job)) else { return };
        let Some(on) = self.on(chain) else { return };
        let (at, now) = (judge.clone(), self.secs());
        let job = self.read(move || read_pick(&on, &at, now), move |w, said| {
            w.hold.proof.sealed.job = None;
            if let Some(h) = w.house() {
                h.pick_read(chain, &judge, said.unwrap_or_else(|| Err(("E_CHAIN_UNREAD".into(), String::new()))));
            }
        });
        self.hold.proof.sealed.job = Some(job);
    }

    pub(crate) fn proofs_read(&mut self, chain: u64) {
        let Some(h) = self.house() else { return };
        let all: Vec<(String, Vec<String>)> = self.entries().iter().filter(|e| e.chain() == chain).filter_map(|e| {
            let v = e.row?.row.chain.as_ref()?;
            let mine = [e.buyer(), self.acts_for(e.chain(), &e.buyer()).unwrap_or_default()];
            Some((e.instance(), v.events.iter().filter(|x| x.name == "Committed" && x.args.get(1).is_some_and(|a| mine.iter().any(|m| a.eq_ignore_ascii_case(m)))).filter_map(|x| x.args.get(2).cloned()).collect()))
        }).collect();
        let now = h_now(&h);
        for (instance, mine) in &all {
            h.lodges(instance, mine.iter().cloned());
        }
        let busy: Vec<String> = self.sents().into_iter().filter(|(_, r)| r.act == "commit").map(|(_, r)| r.to).collect();
        for (owner, s) in h.owners().into_iter().flat_map(|o| outbox::list(&*h, &o).unwrap_or_default().into_iter().map(move |s| (o.clone(), s))).collect::<Vec<_>>() {
            let read = all.iter().any(|(i, _)| i.eq_ignore_ascii_case(&s.instance));
            let out = busy.iter().any(|t| t.eq_ignore_ascii_case(&s.instance)) || self.proof_runs(&format!("{} {}", s.chain, s.instance)).is_some();
            if read && s.chain == chain && !out && s.at + LEFT_SECS < now && !h.lodged(&s.instance, &s.manifest) && matches!(s.state.as_str(), outbox::STAGED | outbox::WAITING) {
                h.drops_paper(&s.id);
                let _ = eravon_casepost::host::Store::delete(&*h, &owner, eravon_casepost::host::Shelf::Outbox, &s.id);
            }
        }
    }

    pub(crate) fn settle_proof(&mut self, screen: &str, with: &Args) {
        if !["evidence", "evidence-outbox", "evidence-seal", "dispute-tab", "complaint", "export", "chat-evidence"].contains(&screen) {
            return;
        }
        self.hold.chat.open(with);
        self.order_n = with.n.and_then(|n| usize::try_from(n).ok()).unwrap_or(self.order_n);
        self.sync(false);
        let p = &self.hold.proof;
        if p.n != with.n || (p.done && screen == "evidence") {
            self.hold.proof = Picked { n: with.n, ..Picked::default() };
        }
        match screen {
            "evidence-seal" => {
                self.hold.proof.sealed = Sealing { job: self.hold.proof.sealed.job, ..Sealing::default() };
                self.asks_judge_key(false);
            }
            "chat-evidence" => self.quotes(),
            _ => {}
        }
    }

    pub(crate) fn arrive_proof(&self, screen: &str, with: &Args) -> Option<(&'static str, &'static str)> {
        let mut look = self.hold.chat.clone();
        look.open(with);
        Some(match screen {
            "evidence" => {
                let p = &self.hold.proof;
                let mine = p.n == with.n && !p.done;
                ("evidence", if self.proof_place().and_then(|k| self.proof_runs(&k)).is_some() && mine { "registering" } else if p.files.is_empty() || !mine { "empty" } else { "picked" })
            }
            "evidence-outbox" => ("evidence-outbox", self.kept_out(look.n).first().map_or("empty", outbox_word)),
            "evidence-seal" => ("evidence-seal", "reading"),
            "dispute-tab" => ("dispute-tab", "loading"),
            "chat-evidence" => ("chat-evidence", "quoting"),
            _ => return None,
        })
    }

    pub(crate) fn proof_live(&self, screen: &str) -> Option<&'static str> {
        Some(match screen {
            "evidence" => {
                let run = self.proof_place().and_then(|k| self.proof_runs(&k));
                match run {
                    Some(true) => "sealing",
                    Some(false) => "registering",
                    None => return None,
                }
            }
            "evidence-outbox" => self.kept_out(self.hold.chat.n).first().map_or("empty", outbox_word),
            "evidence-seal" => self.seal_sub(),
            "dispute-tab" => self.dispute_sub(),
            "chat-evidence" => self.chat_evidence_sub(),
            _ => return None,
        })
    }

    fn kept_out(&self, n: Option<u64>) -> Vec<Staged> {
        let one = || {
            let h = self.house()?;
            let o = h.bought().get(usize::try_from(n.unwrap_or(0)).ok()?).cloned()?;
            let shown = |s: &Staged| h.lodged(&s.instance, &s.manifest) || !matches!(s.state.as_str(), outbox::STAGED | outbox::WAITING);
            Some(outbox::list(&*h, &h.who(&o.at.case.venue)).ok()?.into_iter().filter(|s| s.instance.eq_ignore_ascii_case(&o.at.case.venue) && shown(s)).collect())
        };
        one().unwrap_or_default()
    }

    pub(crate) fn sheet_for(&self, o: &Bought, note: &str) -> Result<Sheet, (String, String)> {
        let logic = self.order(&o.at.case.case_id).and_then(|p| eravon_link::pack::pack(p.pack.as_bytes()).ok()).map(|p| p.listing.logic).ok_or_else(|| (sheet::E_LIST.to_string(), "no order file".to_string()))?;
        let items = self.hold.proof.files.iter().map(|(n, b)| sheet::item(n, b)).collect::<Result<Vec<_>, _>>()?;
        if items.is_empty() {
            return Err((sheet::E_EMPTY.to_string(), String::new()));
        }
        let me = self.acts_for(o.at.case.chain, &o.buyer).unwrap_or_default();
        sheet::written(sheet::in_order(items), &me, &o.at.case.venue, &o.at.case.case_id, o.at.case.chain, &logic, Some(note.to_string()))
    }

    pub(crate) fn proving(&mut self, here: &str, name: &str, args: &Raw, with: &Args) -> Option<Go> {
        if ["evidence-seal", "dispute-tab", "chat-evidence"].contains(&here) {
            return self.sealing(here, name, args);
        }
        if here != "evidence" {
            return None;
        }
        self.hold.chat.open(with);
        if self.hold.proof.n != with.n {
            self.hold.proof = Picked { n: with.n, ..Picked::default() };
        }
        let sub = match name {
            "ev-pick" => {
                self.hold.proof.bad = None;
                match num_of(args, "remove") {
                    Some(i) => {
                        let i = usize::try_from(i).ok().filter(|i| *i < self.hold.proof.files.len())?;
                        self.hold.proof.files.remove(i);
                        if self.hold.proof.files.is_empty() { "empty" } else { "picked" }
                    }
                    None => self.takes_files(args),
                }
            }
            "bo-evidence-open" => {
                self.hold.proof.note = str_of(args, "note").unwrap_or_default();
                let made = self.sheet_for(&self.order_at()?, &self.hold.proof.note);
                let ok = made.is_ok();
                (self.hold.proof.sheet, self.hold.proof.messages) = (made.ok(), 0);
                if let Some(key) = self.proof_place().filter(|_| ok) {
                    self.commits_from(&key, "evidence", "review");
                }
                if ok { "review" } else { "list-fail" }
            }
            "bo-commit" => {
                let key = self.proof_place()?;
                let paid = self.after.flow.as_ref().and_then(|f| f.way);
                if !self.after.flow.as_ref().is_some_and(|f| f.key == key && f.what == What::Commit) {
                    self.commits_from(&key, "evidence", "review");
                }
                return self.presses(What::Commit, paid);
            }
            _ => return None,
        };
        let r = self.go("evidence", sub, How::Replace, self.hold.chat.args());
        Some(Go::Done(if ["empty", "picked", "review"].contains(&sub) { r } else { r.failed() }))
    }

    fn takes_files(&mut self, args: &Raw) -> &'static str {
        let mut sub = "picked";
        let mut bad: Vec<String> = Vec::new();
        for f in arr_of(args, "files") {
            let Some((name, bytes)) = self.take_file(f) else { continue };
            if !sheet::packable(&name) {
                bad.push(name);
                sub = "name-bad";
            } else if bytes.len() as u64 > eravon_casepost::FILE_MAX {
                bad.push(name);
                sub = if sub == "picked" { "too-big" } else { sub };
            } else {
                self.hold.proof.files.retain(|(n, _)| *n != name);
                self.hold.proof.files.push((name, bytes));
            }
        }
        self.hold.proof.bad = (!bad.is_empty()).then(|| bad.join(" \u{b7} "));
        if sub == "picked" && self.hold.proof.files.is_empty() { "empty" } else { sub }
    }

    pub(crate) fn proof_fields(&self) -> Vec<(&'static str, Out)> {
        let (p, l) = (&self.hold.proof, self.lang);
        let files = list(&p.files, |(n, b)| obj(vec![("name", text(n.clone())), ("size", Out::N(b.len() as u64))]));
        let run = self.proof_place().and_then(|k| self.proof_runs(&k));
        let steps = run.map(|staging| {
            let of = |i: usize| if (i == 0) == staging { "run" } else if i == 0 { "done" } else if i == 1 && !staging { "run" } else { "wait" };
            list([Word::DoingSealEvidence, Word::OrdersEvidenceKey, Word::MsgEvToJudge].into_iter().enumerate(), |(i, w)| obj(vec![("state", text(of(i))), ("word", text(say(w, l)))]))
        });
        let mut out = vec![("evidence", obj(vec![("bad", maybe(p.bad.clone(), text)), ("files", files), ("sent", Out::Null), ("steps", steps.unwrap_or(Out::Null))])), ("keep", text(""))];
        out.extend(self.commit_fields());
        out
    }

    fn commit_fields(&self) -> Vec<(&'static str, Out)> {
        let Some(key) = self.proof_place() else { return Vec::new() };
        let Some(e) = self.entry_place(&key) else { return Vec::new() };
        let look = self.look_at(What::Commit, &key);
        vec![("act", self.act_out(What::Commit, &e, look)), ("feeGate", self.gate_out(&e, look))]
    }

    pub(crate) fn outbox_fields(&self) -> Vec<(&'static str, Out)> {
        let title = self.order_at().map(|o| o.at.title).unwrap_or_default();
        let h = self.house();
        let rows = list(self.kept_out(self.hold.chat.n), |s| {
            let why = (outbox_word(&s) == "not-delivered").then(|| delivery_words("failed", &s.why, "judge", self.lang).map(|t| t.words)).flatten();
            obj(vec![("at", text(crate::when::minute(s.at))), ("atSecs", crate::when::secs(s.at)), ("files", Out::N(h.as_ref().map_or(0, |h| h.files_of(&s)))), ("state", text(outbox_word(&s))), ("why", maybe(why, text))])
        });
        vec![("order", obj(vec![("name", text(title.clone())), ("number", text(title))])), ("outbox", rows)]
    }

    fn judge_now(&self) -> Option<(u64, String)> {
        let key = self.proof_place()?;
        let e = self.entry_place(&key)?;
        let j = e.row?.row.chain.as_ref().filter(|v| v.seats > 0).map(|v| v.judge.to_ascii_lowercase())?;
        j.trim_start_matches("0x").chars().any(|c| c != '0').then(|| (e.chain(), j))
    }

    fn asks_judge_key(&mut self, anew: bool) {
        let (Some(h), Some((chain, judge))) = (self.house(), self.judge_now()) else { return };
        if anew || h.pick(chain, &judge).is_none() {
            h.wants_pick(chain, &judge);
        }
    }

    fn newest(&self) -> Option<(Staged, Paper)> {
        let h = self.house()?;
        let mut all = self.kept_out(self.hold.chat.n);
        all.sort_by_key(|s| s.at);
        all.into_iter().rev().find_map(|s| Some((s.clone(), h.paper(&s.id)?)))
    }

    fn seal_sub(&self) -> &'static str {
        let p = &self.hold.proof.sealed;
        if self.newest().is_none() {
            return "nothing";
        }
        if let Some((n, _)) = &p.said {
            return match n.as_str() {
                seal::E_SEAL_CHANGED => "changed",
                seal::E_SEAL_SEATS => "seats",
                _ => "no-recipient",
            };
        }
        if p.done.is_some() {
            return "sealed";
        }
        let Some((h, (chain, judge))) = self.house().zip(self.judge_now()) else { return "unread" };
        match h.pick(chain, &judge) {
            _ if h.pick_wanted().is_some() => "reading",
            None => "unread",
            Some(got) if seal::sealing_why(&got).is_some() => if got.is_err() { "unread" } else { "no-recipient" },
            Some(_) => "ready",
        }
    }

    fn seals(&mut self) -> Option<Go> {
        let (s, p) = self.newest()?;
        let (chain, judge) = self.judge_now()?;
        let got = self.house()?.pick(chain, &judge)?;
        let made = got.and_then(|pick| {
            let items = p.files.iter().map(|(n, _, b)| sheet::item(n, b)).collect::<Result<Vec<_>, _>>()?;
            let listed = eravon_evidence::sheet::check(&p.manifest).map_err(|e| (seal::E_SEAL_CHANGED.to_string(), e.name().to_string()))?;
            if eravon_standard::order::hex_of(&eravon_galeed::hash::sha256(&p.manifest)) != s.manifest || listed.files.len() != items.len() || !items.iter().all(|i| listed.files.contains(i)) {
                return Err((seal::E_SEAL_CHANGED.to_string(), s.manifest.clone()));
            }
            seal::seal_bytes(&p.manifest, &p.files, &[pick])
        });
        let now = self.secs();
        let parts = match made.and_then(|parts| Ok((parts.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>(), eravon_buyer::pack::stored(&parts, now).map_err(|d| (seal::E_SEAL_CHANGED.to_string(), d))?))) {
            Ok(x) => x,
            Err(f) => {
                self.hold.proof.sealed.said = Some(f);
                let sub = self.seal_sub();
                let args = self.hold.chat.args();
                return Some(Go::Done(self.go("evidence-seal", sub, How::Replace, args).failed()));
            }
        };
        let name = format!("eravon-evidence-{}-{}.zip", self.short_number(), crate::when::day(now));
        let (names, zip) = parts;
        Some(Go::Give(name, zip, Box::new(move |w, took| {
            w.hold.proof.sealed.done = took.then_some(names);
            let sub = w.seal_sub();
            let args = w.hold.chat.args();
            let r = w.go("evidence-seal", sub, How::Replace, args);
            Go::Done(if took { r } else { r.trouble(Trouble::new("E_WEB_FILE", "the browser took no file")) })
        })))
    }

    pub(crate) fn short_number(&self) -> String {
        let at = self.order_at().map(|o| o.at.case.venue.to_ascii_lowercase()).unwrap_or_default();
        at.trim_start_matches("0x").chars().take(8).collect()
    }

    fn sealing(&mut self, here: &str, name: &str, args: &Raw) -> Option<Go> {
        let screen = ["evidence-seal", "dispute-tab", "chat-evidence"].into_iter().find(|s| *s == here)?;
        match (here, name) {
            ("evidence-seal", "bo-evidence-judge") => {
                self.hold.proof.sealed.said = None;
                self.asks_judge_key(true);
            }
            ("evidence-seal", "bo-evidence-seal") => return self.seals(),
            ("dispute-tab", "refresh") => self.sync(true),
            ("chat-evidence", "msg-evidence") if bool_of(args, "send") == Some(true) => {
                let key = self.proof_place()?;
                self.hold.proof.sheet.as_ref()?;
                if !self.after.flow.as_ref().is_some_and(|f| f.key == key && f.what == What::Commit) {
                    self.commits_from(&key, "chat-evidence", "");
                }
                return self.presses(What::Commit, None);
            }
            ("chat-evidence", "msg-evidence") => self.quotes(),
            _ => return None,
        }
        let sub = self.proof_live(screen).unwrap_or("");
        let args = self.hold.chat.args();
        Some(Go::Done(self.go(screen, sub, How::Replace, args)))
    }

    pub(crate) fn seal_fields(&self) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let sub = self.seal_sub();
        let title = self.order_at().map(|o| o.at.title).unwrap_or_default();
        let who = self.proof_place().and_then(|k| self.entry_place(&k).map(|e| self.judge_said(&e))).unwrap_or_default();
        let pick = self.house().zip(self.judge_now()).and_then(|(h, (c, j))| h.pick(c, &j));
        let key = match &pick {
            Some(Ok(seal::Pick::One(b))) => Some(dot(&s(Word::JudgeRecipient), &short_key(b.recipient()))),
            Some(Err((n, d))) if sub == "unread" => Some(fill(Word::JudgeRecipientUnread, l, &[&crate::after::raw(n, d)])),
            _ => None,
        };
        let p = &self.hold.proof.sealed;
        let said = match sub {
            "no-recipient" => Some((Word::ErrEEVIDENCENORECIPIENT, Word::ErrEEVIDENCENORECIPIENTNext)),
            "seats" => Some((Word::ErrEEVIDENCESEATS, Word::ErrEEVIDENCESEATSNext)),
            "changed" => Some((Word::ErrEEVIDENCECHANGED, Word::ErrEEVIDENCECHANGEDNext)),
            _ => None,
        };
        let said = said.map(|(h, n)| obj(vec![("head", text(s(h))), ("next", text(s(n)))]));
        let sealed = (said.is_some() || p.done.is_some()).then(|| obj(vec![("files", maybe(p.done.clone().filter(|_| said.is_none()), |f| list(f, text))), ("line", maybe(p.done.as_ref().filter(|_| said.is_none()), |f| text(owned(Own::AfterSealed, l, &[&f.len().to_string()])))), ("said", said.unwrap_or(Out::Null))]));
        let none = sub == "nothing";
        vec![
            ("dispute", obj(vec![("seal", obj(vec![
                ("exportLabel", text(s(Word::SealExportKey))),
                ("go", text(if ["ready", "sealed"].contains(&sub) { "export" } else { "none" })),
                ("nothing", if none { text(s(Word::SealNothing)) } else { Out::Null }),
                ("read", if sub == "unread" { text(s(Word::JudgeReadKey)) } else { Out::Null }),
                ("sealable", Out::B(!none)),
                ("sub", maybe(key, text)),
                ("who", text(who)),
            ]))])),
            ("order", obj(vec![("name", text(title.clone())), ("number", text(title))])),
            ("sealed", sealed.unwrap_or(Out::Null)),
        ]
    }

    fn dispute_sub(&self) -> &'static str {
        use eravon_orders::status::Word as S;
        let Some(key) = self.proof_place() else { return "loading" };
        let Some(e) = self.entry_place(&key).filter(|e| e.row.is_some()) else { return "loading" };
        match e.word() {
            Some(S::Ruled) => "ruled",
            Some(S::JudgeOverdue) => "judge-overdue",
            Some(S::Disputed) => "open",
            _ if e.done() && e.row.and_then(|r| r.row.chain.as_ref()).is_some_and(|v| v.events.iter().any(|x| x.name == "Disputed")) => "ruled",
            _ => "none",
        }
    }

    pub(crate) fn dispute_fields(&self) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let sub = self.dispute_sub();
        let Some(e) = self.proof_place().and_then(|k| self.entry_place(&k)) else { return vec![("card", Out::Null), ("dispute", Out::Null), ("loading", Out::B(true)), ("order", Out::Null), ("overdue", Out::B(false)), ("ruleBy", Out::Null), ("ruled", Out::Null)] };
        let token = e.token();
        let coin = e.money(&token, l);
        let f = crate::orders::face_of(&e, self.trading());
        let v = e.row.and_then(|r| r.row.chain.as_ref());
        let rows = v.filter(|_| !["none", "loading"].contains(&sub)).map(|v| obj(vec![("rows", Out::A(vec![
            row(say(Word::OrdersBuyerLf, l), coin.shown(&if v.phase == 3 { v.lf_held.to_dec() } else { v.lf.to_dec() })),
            row(say(Word::BoEvidence, l), v.events.iter().filter(|x| x.name == "Committed").count().to_string()),
        ]))]));
        let cost = e.row.map(|r| eravon_orders::detail::fee(&r.row)).unwrap_or_default();
        let split = cost.split.as_ref().filter(|_| sub == "ruled");
        let at = e.row.and_then(|r| r.row.chain.as_ref()).and_then(|v| v.events.iter().rev().find(|x| ["Ruled", "Closed"].contains(&x.name.as_str()))).and_then(|x| self.lists.on.get(&e.chain())?.read.as_ref()?.stamps.get(&x.block).copied());
        vec![
            ("card", obj(vec![
                ("say", text(say(f.word, l))),
                ("shade", text(f.shade)),
                ("share", maybe(split, |(b, ..)| text(crate::order::share(b, &e.amount())))),
                ("split", maybe(split, |(b, s, ..)| Out::A(vec![row(say(Word::OrdersSplitBuyer, l), coin.shown(b)), row(say(Word::OrdersSplitSeller, l), coin.shown(s))]))),
            ])),
            ("dispute", rows.unwrap_or(Out::Null)),
            ("loading", Out::B(sub == "loading")),
            ("order", obj(vec![("amount", coin.out(&e.amount())), ("name", text(self.title_of(&e)))])),
            ("overdue", Out::B(sub == "judge-overdue")),
            ("ruleBy", crate::fmt::due(e.row.map_or(0, |r| r.row.deadline), self.chain_secs(e.chain()))),
            ("ruled", if sub == "ruled" { obj(vec![("at", text(at.map(crate::when::minute).unwrap_or_default()))]) } else { Out::Null }),
        ]
    }

    fn quotes(&mut self) {
        let (Some(o), ids) = (self.order_at(), self.hold.chat.picks()) else { return };
        let Some(h) = self.house() else { return };
        self.hold.proof = Picked { n: self.hold.chat.n, messages: ids.len() as u64, ..Picked::default() };
        let l = self.lang;
        let members = h.case(&o.at.case).map(|c| c.members);
        let people = members.iter().flat_map(|m| m.parties.iter().chain(m.judges.iter()).map(|p| Person { address: p.address.clone(), role: crate::chat::seat_word(crate::chat::role_of(Some(m), &p.address), l).into(), label: String::new() }).collect::<Vec<_>>()).collect();
        let words = [Word::MsgLineAll, Word::PlCands].map(|line| {
            let s = |w| say(w, l).to_string();
            vec![("title".into(), dot(&s(Word::MsgPaperTitle), &o.at.title)), ("line".into(), fill(Word::MsgPaperLine, l, &[&s(line)])), ("made".into(), s(Word::MsgPaperMade)), ("bytes".into(), s(Word::MsgPaperBytes)), ("sha256".into(), "SHA-256".into()), ("foot".into(), s(Word::MsgPaperFoot))]
        });
        let zone = crate::when::zone();
        let c = o.at.clone();
        let Some(d) = self.desk.as_mut() else { return };
        self.hold.quoting = Some(d.start(move |h, air| papers(h, air, c, ids, people, words, zone)));
    }

    pub(crate) fn quoted(&mut self) {
        let Some(got) = self.hold.quoting.as_ref().and_then(|s| s.borrow_mut().take()) else { return };
        self.hold.quoting = None;
        let made = got.and_then(|files| {
            self.hold.proof.files = files;
            self.sheet_for(&self.order_at().ok_or_else(|| (sheet::E_LIST.to_string(), String::new()))?, "")
        });
        match made {
            Ok(s) => {
                self.hold.proof.sheet = Some(s);
                if let Some(key) = self.proof_place() {
                    self.commits_from(&key, "chat-evidence", "");
                }
            }
            Err(f) => self.hold.proof.refused = Some(f),
        }
    }

    pub(crate) fn chat_evidence_sub(&self) -> &'static str {
        let key = self.proof_place().unwrap_or_default();
        if self.proof_runs(&key).is_some() {
            return "sending";
        }
        if self.hold.proof.refused.is_some() {
            return "refused";
        }
        match self.look_at(What::Commit, &key).filter(|_| self.hold.proof.sheet.is_some()) {
            None => "quoting",
            Some(look) => match look.fees.as_ref() {
                Some(Ok(f)) if f.short() => "fee-short",
                _ => "ready",
            },
        }
    }

    pub(crate) fn chat_evidence_fields(&self) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let p = &self.hold.proof;
        let sub = self.chat_evidence_sub();
        let key = self.proof_place().unwrap_or_default();
        let chain = key.split(' ').next().and_then(|c| c.parse().ok()).unwrap_or(0);
        let refused = p.refused.as_ref().map(|(n, _)| self.banner(n));
        let look = self.look_at(What::Commit, &key);
        let fee = look.and_then(|x| x.fees.as_ref()).map(|f| match f {
            Ok(f) => obj(vec![("fee", text(native(&f.need.to_dec(), chain, l))), ("short", text(if f.short() { fill(Word::WlFeeShort, l, &[&crate::gate::native_name(chain), &native(&f.gap().to_dec(), chain, l)]) } else { String::new() }))]),
            Err(_) => obj(vec![("fee", text(say(Word::SyncReadFail, l))), ("short", text(""))]),
        });
        let quote = (sub != "quoting").then(|| obj(vec![("fee", fee.filter(|_| refused.is_none()).unwrap_or(Out::Null)), ("files", if refused.is_some() { Out::Null } else { list(&p.files, |(n, _)| text(n.clone())) }), ("next", maybe(refused.clone(), |(_, n)| text(n))), ("refused", maybe(p.refused.as_ref(), |(n, _)| text(n.clone()))), ("said", maybe(refused, |(h, _)| text(h)))]));
        let ids = self.hold.chat.picks();
        vec![("shown", obj(vec![("busy", Out::B(sub == "sending")), ("list", obj(vec![("messages", list(&ids, |i| obj(vec![("id", text(i.clone()))])))])), ("picked", list(&ids, |i| text(i.clone()))), ("quote", quote.unwrap_or(Out::Null))]))]
    }
}

fn h_now(h: &House) -> u64 {
    eravon_casepost::host::Host::now(h)
}

fn short_key(k: &str) -> String {
    if k.len() > 20 { format!("{}\u{2026}{}", &k[..12], &k[k.len() - 6..]) } else { k.to_string() }
}

fn read_pick(on: &eravon_buyer::page::check::On, judge: &str, now: u64) -> eravon_web_post::desk::Picked {
    let absent = |a: eravon_cands::fault::Absent| (a.name().to_string(), a.detail());
    let w = on.cands(now);
    let logs = eravon_cands::registry::logs_of(&w, &[judge.to_ascii_lowercase()]).map_err(absent)?;
    let r = eravon_cands::judge::in_case(&w, &logs, judge, "").map_err(absent)?;
    let ledger = eravon_cands::judge::whole(&w, &r.view.root, &r.view.basis, None);
    Ok(ledger.as_ref().ok().and_then(eravon_scan::ledger::Ledger::audit_input).map_or(seal::Pick::Unread, |b| seal::pick_of_input(&b)))
}

fn outbox_word(s: &Staged) -> &'static str {
    match (s.state.as_str(), s.why.as_str()) {
        (outbox::DELIVERED, _) if !s.was_judge.is_empty() => "redirected",
        (outbox::DELIVERED, _) => "delivered",
        (outbox::RECEIVED, _) => "received",
        (outbox::HELD, _) => "held",
        (outbox::ENDED, _) => "ended",
        (outbox::ON, outbox::WHY_RESELECT) => "originals-gone",
        (outbox::ON, _) => "not-delivered",
        _ => "taking",
    }
}
