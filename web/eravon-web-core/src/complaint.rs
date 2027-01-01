use crate::fault;
use crate::fmt::short;
use crate::say::{arr_of, list, maybe, num_of, obj, say, str_of, text, Word};
use crate::web::{Args, Go, How, Trouble, Web};
use eravon_cands::guild::Card;
use eravon_casepost::host::Said;
use eravon_dispute::complaint::{self as cp, Attachment, Draft, Kind, Role};
use eravon_literals::json::{Out, Raw};

#[derive(Clone, Debug)]
pub struct Guild {
    address: String,
    pointer: String,
    card: Result<Card, Said>,
}

#[derive(Clone, Debug, Default)]
pub struct Complaint {
    key: String,
    judge: String,
    got: Option<Result<Vec<Guild>, Said>>,
    job: Option<u64>,
    written: Option<(String, Vec<u8>)>,
    bad: Option<&'static str>,
    bad_file: Option<usize>,
}

fn guilds(on: &eravon_buyer::page::check::On, now: u64, judge: &str, pool: Option<String>, listed: &[String]) -> Result<Vec<Guild>, Said> {
    use eravon_cands::{fault::Absent, registry, table::pointer_of};
    let absent = |a: Absent| (a.name().to_string(), a.detail());
    let w = on.cands(now);
    let chain = on.table.on;
    let of = |c: Card| Guild { pointer: pointer_of(chain, &c.address), address: c.address.clone(), card: Ok(c) };
    let Some(g) = pool else { return Ok(registry::guilds_listing(&w, judge, listed).map_err(absent)?.into_iter().map(of).collect()) };
    match registry::pool_guild(&w, &g) {
        Ok(c) => Ok(vec![of(c)]),
        Err(a) if a.name() == Absent::Retired.name() => Err(absent(a)),
        Err(a) => Ok(vec![Guild { pointer: pointer_of(chain, &g), address: g, card: Err(absent(a)) }]),
    }
}

impl Web {
    pub(crate) fn arrive_complaint(&self, screen: &str) -> Option<(&'static str, &'static str)> {
        (screen == "complaint").then_some(("complaint", "loading"))
    }

    pub(crate) fn settle_complaint(&mut self, screen: &str) {
        if screen != "complaint" {
            return;
        }
        let key = self.proof_place().unwrap_or_default();
        if self.hold.complaint.key != key || self.hold.complaint.written.is_some() {
            self.hold.complaint = Complaint { key, ..Complaint::default() };
        }
        self.looks_for_guilds();
    }

    fn looks_for_guilds(&mut self) {
        let c = &self.hold.complaint;
        if self.runs(c.job) || c.got.as_ref().is_some_and(Result::is_ok) {
            return;
        }
        let key = c.key.clone();
        let Some((on, judge, pool, listed)) = self.entry_place(&key).and_then(|e| {
            let v = e.row?.row.chain.as_ref().filter(|v| v.seats > 0)?;
            let p = &e.order?.pack;
            let n = usize::try_from(p.receipt.candidate).ok()?;
            let listed: Vec<String> = p.listing.guilds.iter().map(|g| g.address.to_ascii_lowercase()).collect();
            let pool = n.checked_sub(p.listing.judges.len()).and_then(|i| listed.get(i).cloned());
            Some((self.on(e.chain())?, v.judge.to_ascii_lowercase(), pool, listed))
        }) else {
            return;
        };
        self.hold.complaint.judge = judge.clone();
        self.hold.complaint.got = None;
        let now = self.secs();
        let job = self.read(move || guilds(&on, now, &judge, pool.clone(), &listed), |w, said| {
            w.hold.complaint.job = None;
            w.hold.complaint.got = Some(said.unwrap_or_else(|| Err(("E_CHAIN_UNREAD".into(), String::new()))));
        });
        self.hold.complaint.job = Some(job);
    }

    pub(crate) fn complaint_looks(&mut self) {
        if self.is_here("complaint") && self.hold.complaint.judge.is_empty() && self.hold.complaint.job.is_none() {
            self.looks_for_guilds();
        }
    }

    pub(crate) fn complaint_sub(&self) -> &'static str {
        let c = &self.hold.complaint;
        if c.written.is_some() {
            return "done";
        }
        if let Some(b) = c.bad {
            return b;
        }
        match &c.got {
            None => {
                let sat = self.entry_place(&c.key).and_then(|e| e.row.and_then(|r| r.row.chain.as_ref()).map(|v| v.seats > 0 && e.order.is_some()));
                if sat == Some(false) { "no-guild" } else { "loading" }
            }
            Some(Err(_)) => "guild-read-fail",
            Some(Ok(l)) => match l.as_slice() {
                [] => "no-guild",
                [g] => match &g.card {
                    Err(_) => "card-unread",
                    Ok(c) if c.none() => "card-none",
                    Ok(c) if !c.read() => "card-unread",
                    Ok(c) if c.name.is_none() => "noname",
                    Ok(_) => "one-guild",
                },
                _ => "pick-guild",
            },
        }
    }

    pub(crate) fn complaining(&mut self, here: &str, name: &str, args: &Raw) -> Option<Go> {
        if here != "complaint" {
            return None;
        }
        match name {
            "complaint-open" => self.looks_for_guilds(),
            "complaint-save" => {
                let (name, bytes) = self.hold.complaint.written.clone()?;
                return Some(Go::Give(name, bytes, Box::new(|w, took| {
                    let args = w.hold.chat.args();
                    let r = w.go("complaint", "done", How::Replace, args);
                    Go::Done(if took { r } else { r.trouble(Trouble::new("E_WEB_FILE", "the browser took no file")) })
                })));
            }
            "complaint-write" => self.writes_complaint(args),
            _ => return None,
        }
        let sub = self.complaint_sub();
        let args = self.hold.chat.args();
        let r = self.go("complaint", sub, How::Replace, args);
        Some(Go::Done(if sub.starts_with("fail-") { r.failed() } else { r }))
    }

    fn writes_complaint(&mut self, args: &Raw) {
        (self.hold.complaint.bad, self.hold.complaint.bad_file) = (None, None);
        match self.complaint_file(args) {
            Ok(x) => self.hold.complaint.written = Some(x),
            Err((n, _)) => {
                self.hold.complaint.bad = Some(match n.as_str() {
                    cp::E_TEXT => "fail-text",
                    cp::E_FILE => "fail-file",
                    cp::E_SIGNER => "fail-signer",
                    _ => "fail-write",
                });
            }
        }
    }

    fn complaint_file(&mut self, args: &Raw) -> Result<(String, Vec<u8>), Said> {
        let no = |n: &str| (n.to_string(), String::new());
        let said = str_of(args, "text").unwrap_or_default();
        if said.trim().is_empty() {
            return Err(no(cp::E_TEXT));
        }
        let mut attachments = Vec::new();
        for (i, f) in arr_of(args, "files").iter().enumerate() {
            let Some((name, bytes)) = self.take_file(f) else {
                self.hold.complaint.bad_file = Some(i);
                return Err(no(cp::E_FILE));
            };
            attachments.push(Attachment { kind: str_of(f, "kind").and_then(|k| Kind::of(&k)).unwrap_or(Kind::Other), name, bytes });
        }
        let c = &self.hold.complaint;
        let all = match &c.got {
            Some(Ok(l)) => l,
            Some(Err(e)) => return Err(e.clone()),
            None => return Err(no(cp::E_NO_GUILD)),
        };
        let guild = match all.as_slice() {
            [one] => Some(one),
            l => num_of(args, "guild").and_then(|i| l.get(usize::try_from(i).ok()?)),
        };
        let e = self.entry_place(&c.key).ok_or_else(|| no(cp::E_SIGNER))?;
        if e.read_only() {
            return Err(no(cp::E_SIGNER));
        }
        let me = self.acts_for(e.chain(), &e.buyer()).ok_or_else(|| no(cp::E_SIGNER))?;
        let key = self.key_of(&me).ok_or_else(|| no(cp::E_SIGNER))?;
        let o = e.order.ok_or_else(|| no(cp::E_FORM))?;
        let d = Draft {
            chain_id: e.chain(),
            instance: e.instance().to_ascii_lowercase(),
            case_id: o.pack.case_id.to_ascii_lowercase(),
            logic: o.pack.listing.logic.clone(),
            judge: c.judge.clone(),
            guild: guild.map(|g| g.pointer.clone()),
            complainant: me,
            role: Role::Buyer,
            text: said,
            created_at: self.secs(),
            attachments,
        };
        let bytes = cp::sign(&d, &key.bytes())?;
        let (by, named) = cp::signer(&bytes)?;
        if !by.eq_ignore_ascii_case(&named) {
            return Err(no(cp::E_FORM));
        }
        Ok((cp::file_name(&d), bytes))
    }

    pub(crate) fn complaint_fields(&self) -> Vec<(&'static str, Out)> {
        let (c, l) = (&self.hold.complaint, self.lang);
        let s = |w| say(w, l).to_string();
        let sub = self.complaint_sub();
        let form = obj(vec![("badFile", maybe(c.bad_file, |i| Out::N(i as u64)))]);
        if sub == "loading" {
            return vec![("complaint", Out::Null), ("form", form)];
        }
        let guild = |g: &Guild| {
            let (name, home, note, unread) = match &g.card {
                Ok(c) if c.read() => (c.name.clone(), c.home.clone(), c.words.clone().filter(|x| !x.trim().is_empty()), c.name.is_none().then(|| s(Word::CpNoName))),
                Ok(c) if c.none() => (None, None, None, Some(s(Word::CpCardNone))),
                _ => (None, None, None, Some(s(Word::CpCardUnread))),
            };
            obj(vec![("home", maybe(home, text)), ("name", maybe(name, text)), ("note", maybe(note, text)), ("short", text(short(&g.address))), ("unread", maybe(unread, text))])
        };
        let all = c.got.as_ref().and_then(|g| g.as_ref().ok()).map(Vec::as_slice).unwrap_or_default();
        let to = match (&c.got, sub) {
            (Some(Err((n, _))), _) => {
                let (head, next) = if eravon_watch::act::unread(n) { (s(Word::SyncReadFail), s(Word::SyncTryLater)) } else { fault::words(n, "", l) };
                Some(obj(vec![("head", text(head)), ("next", text(next)), ("retry", Out::B(true))]))
            }
            (_, "no-guild") if c.judge.is_empty() => Some(obj(vec![("head", text(s(Word::CpNotSeated))), ("next", text("")), ("retry", Out::Null)])),
            (_, "no-guild") => Some(obj(vec![("head", text(s(Word::ErrECOMPLAINTNOGUILD))), ("next", text(s(Word::ErrECOMPLAINTNOGUILDNext))), ("retry", Out::Null)])),
            _ => None,
        };
        let kinds = [(Kind::Dispatch, Word::CpKindDispatch), (Kind::Pass, Word::CpKindPass), (Kind::AuditInput, Word::CpKindAuditInput), (Kind::Other, Word::CpKindOther)];
        let who = self.entry_place(&c.key).map(|e| self.judge_said(&e)).unwrap_or_default();
        vec![
            ("complaint", obj(vec![
                ("guilds", list(all, guild)),
                ("judge", text(who)),
                ("judgeAddress", text(if c.judge.is_empty() { format!("0x{}", "0".repeat(40)) } else { c.judge.clone() })),
                ("kinds", list(kinds, |(k, w)| obj(vec![("label", text(s(w))), ("word", text(k.word()))]))),
                ("pickHint", if all.len() > 1 { text(say(Word::CpPickGuild, l)) } else { Out::Null }),
                ("toSaid", to.unwrap_or(Out::Null)),
                ("written", maybe(c.written.as_ref(), |(n, _)| obj(vec![("file", text(n.clone()))]))),
            ])),
            ("form", form),
        ]
    }

    pub(crate) fn settle_reports(&mut self, screen: &str, _with: &Args) {
        self.settle_complaint(screen);
        self.settle_export(screen);
    }
}
