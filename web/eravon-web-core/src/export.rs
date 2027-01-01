use crate::fault;
use crate::fmt::{dot, row};
use crate::orders::Entry;
use crate::say::{fill, list, maybe, obj, say, str_of, text, Lang, Word as W};
use crate::web::{Go, How, Trouble, Web};
use eravon_casepost::host::Said;
use eravon_dossier::index;
use eravon_export::assemble::{assemble, Ask, Assembled};
use eravon_export::docs::{from_pack, Got};
use eravon_export::seam;
use eravon_literals::json::{Out, Raw};
use eravon_recheck::check::{self, Opts};
use eravon_recheck::dossier::{self as rd, Case};
use eravon_recheck::report::{Item, Name, State};
use eravon_statement::Statement;

const MADE: &str = "exported";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Dossier,
    Statement,
}

#[derive(Clone)]
struct Shape {
    rows: usize,
    terminal: Option<String>,
    entry: bool,
    compliance: bool,
    posted: String,
    attachments: usize,
}

#[derive(Clone)]
struct Done {
    files: Vec<(W, Result<(String, Vec<u8>), Said>)>,
    report: Option<Result<Vec<Item>, Said>>,
    shape: Option<Shape>,
    statement: Option<Statement>,
    beside: Option<Result<(), Said>>,
    compliance: bool,
}

#[derive(Clone, Default)]
pub struct Exporting {
    tab: Tab,
    q: String,
    picked: Option<String>,
    job: Option<u64>,
    done: Option<Done>,
    said: Option<Said>,
}

fn whole(a: &Assembled) -> Result<Case, Said> {
    let bad = |d: String| ("E_R1_DOSSIER".to_string(), d);
    let r1 = |e: eravon_recheck::fault::Fault| (e.name(), e.detail());
    let idx = index::index(&a.index).map_err(|f| bad(f.token.name().to_string()))?;
    let value = eravon_galeed::canon::accept(&a.index).map_err(|t| bad(t.name().to_string()))?;
    let of = |n: &str| a.files.iter().find(|(x, _)| x == n).map(|(_, b)| b.clone()).ok_or_else(|| bad(n.to_string()));
    let listing_bytes = of(seam::FILE_LISTING)?;
    let listing = eravon_link::listing::listing(&listing_bytes).map_err(|f| bad(f.token.name().to_string()))?;
    let receipt = eravon_link::receipt::receipt(&of(seam::FILE_RECEIPT)?).map_err(|f| bad(f.token.name().to_string()))?;
    let bound = eravon_link::receipt::bind_receipt(&listing, &receipt).map_err(|_| bad("receipt".into()))?;
    let entry = match idx.seat.entry_id {
        None => None,
        Some(_) => {
            let bytes = of(seam::FILE_ENTRY)?;
            let value = eravon_galeed::entry::accept(&bytes).map_err(|t| bad(t.name().to_string()))?.value;
            Some(rd::Entry { bytes, value })
        }
    };
    let seller_consent = if listing.by_call.iter().any(|(x, _)| *x == usize::try_from(receipt.candidate).unwrap_or(usize::MAX)) { eravon_terms::sig::Form::Call } else { eravon_terms::sig::Form::Secp256k1 };
    Ok(Case {
        chain_id: idx.chain_id,
        posted: idx.posted.clone(),
        listing_bytes,
        instance: idx.instance.clone(),
        case_id: idx.case_id.clone(),
        logic: idx.logic.clone(),
        proxy_code_hash: idx.proxy_code_hash.clone(),
        seat: idx.seat.clone(),
        rows: rd::rows(&value).map_err(r1)?,
        terminal: rd::terminal(&value).map_err(r1)?,
        buyer_consent: bound.form,
        seller_consent,
        entry,
        listing,
        receipt,
        bound,
    })
}

fn makes(on: &eravon_buyer::page::check::On, pack: &[u8], tab: Tab, serial: u64, now: u64) -> Result<Done, Said> {
    let w = on.wire();
    let Got::Docs(d) = from_pack(pack)? else { return Err(("E_S7_PACK".into(), String::new())) };
    let a = assemble(&w.t, &w.table, &d, &Ask { serial, opened: 0 })?;
    if tab == Tab::Statement {
        let receipt = a.files.iter().find(|(n, _)| n == seam::FILE_RECEIPT).map(|(_, b)| b.clone()).unwrap_or_default();
        let st = eravon_statement::statement(&w.t, &w.table, &a.index, &d.listing, &receipt)?;
        let mut files = vec![(W::ExTabStatement, Ok((seam::statement_name(&a.case_id, now), eravon_statement::statement_bytes(&st))))];
        let beside = eravon_statement::compliance_bytes(&a.index).map(|b| files.push((W::ExCompliance, Ok((seam::compliance_name(&a.case_id, now), b)))));
        return Ok(Done { files, report: None, shape: None, statement: Some(st), beside: Some(beside), compliance: a.compliance });
    }
    let report = whole(&a).and_then(|c| check::run(&w.t, &w.table, &c, &Opts { registries: w.registries.clone(), events_from: None }).map_err(|e| (e.name(), e.detail())));
    let top = seam::dossier_name(&a.case_id, now);
    let mut all: Vec<(String, Vec<u8>)> = vec![(format!("{top}/{}", eravon_literals::literals::DOSSIER_INDEX_FILE), a.index.clone())];
    all.extend(a.files.iter().map(|(n, b)| (format!("{top}/{n}"), b.clone())));
    let zip = eravon_buyer::pack::stored(&all, now).map(|z| (format!("{top}.zip"), z)).map_err(|d| ("E_S7_TRANSCRIPT".to_string(), d));
    let files = vec![(W::TrPieceZip, zip), (W::TrPieceOriginal, Ok((format!("{top}.json"), a.index.clone())))];
    let shape = Shape { rows: a.rows, terminal: a.terminal.clone(), entry: a.entry, compliance: a.compliance, posted: a.posted.0.clone(), attachments: a.attachments };
    Ok(Done { files, report: Some(report), shape: Some(shape), statement: None, beside: None, compliance: a.compliance })
}

impl Web {
    pub(crate) fn arrive_export(&self, screen: &str, asked: &str) -> Option<(&'static str, &'static str)> {
        (screen == "export").then(|| ("export", if asked == "picker" && !self.exportable().is_empty() { "picker" } else { self.export_sub() }))
    }

    pub(crate) fn settle_export(&mut self, screen: &str) {
        if screen != "export" {
            return;
        }
        let here = self.proof_place().filter(|k| self.entry_place(k).is_some_and(|e| e.order.is_some()));
        let x = &mut self.hold.exporting;
        if x.picked.is_none() || (x.job.is_none() && x.picked != here) {
            *x = Exporting { tab: x.tab, picked: here, ..Exporting::default() };
        }
    }

    fn exportable(&self) -> Vec<Entry<'_>> {
        self.entries().into_iter().filter(|e| e.row.is_some_and(|r| r.row.chain.as_ref().is_some_and(|v| v.phase != 0))).collect()
    }

    fn picking_order(&self) -> bool {
        ["picker", "picker-nomatch", "missing"].contains(&self.at("export"))
    }

    pub(crate) fn export_sub(&self) -> &'static str {
        let x = &self.hold.exporting;
        if self.runs(x.job) {
            return "busy";
        }
        if x.said.is_some() {
            return "fail";
        }
        if let Some(d) = &x.done {
            return match &d.report {
                _ if d.files.iter().any(|(_, f)| f.is_err()) => "piece-fail",
                None => "done-statement",
                Some(Err(_)) => "done-nochain",
                Some(Ok(all)) if all.iter().all(|i| i.state == State::Pass) => "done-clean",
                Some(Ok(_)) => "done-diff",
            };
        }
        if x.picked.is_some() || !self.exportable().is_empty() {
            return "unpicked";
        }
        match self.sync_state().0 {
            "failed" => "read-fail",
            "done" => "none",
            _ => "loading",
        }
    }

    pub(crate) fn export_live(&self, screen: &str) -> Option<&'static str> {
        (screen == "export" && !self.picking_order()).then(|| self.export_sub())
    }

    fn matches(&self) -> Vec<Entry<'_>> {
        let q = self.hold.exporting.q.to_lowercase();
        self.exportable().into_iter().filter(|e| q.is_empty() || format!("{} {}", e.number(), self.title_of(e)).to_lowercase().contains(&q)).collect()
    }

    fn picker_sub(&self) -> &'static str {
        let all = self.matches();
        if all.is_empty() {
            "picker-nomatch"
        } else if all.iter().any(|e| e.order.is_none()) {
            "missing"
        } else {
            "picker"
        }
    }

    pub(crate) fn exporting(&mut self, here: &str, name: &str, args: &Raw) -> Option<Go> {
        if here != "export" {
            return None;
        }
        let mut sub = None;
        match name {
            "bo-export" => self.sync(true),
            "ex-tab" => {
                let tab = if str_of(args, "tab")? == "statement" { Tab::Statement } else { Tab::Dossier };
                let x = &mut self.hold.exporting;
                if x.job.is_none() {
                    (x.tab, x.done, x.said) = (tab, None, None);
                }
            }
            "ex-search" => {
                self.hold.exporting.q = str_of(args, "q").unwrap_or_default().trim().to_string();
                sub = Some(self.picker_sub());
            }
            "ex-pick" => {
                let at = str_of(args, "instance")?;
                let key = self.exportable().iter().find(|e| e.instance().eq_ignore_ascii_case(&at) && e.order.is_some()).map(crate::after::place_of)?;
                let x = &mut self.hold.exporting;
                *x = Exporting { tab: x.tab, picked: Some(key), ..Exporting::default() };
            }
            "ex-run" => self.runs_export()?,
            "ex-save" => {
                let want = str_of(args, "name")?;
                let (name, bytes) = self.hold.exporting.done.as_ref()?.files.iter().filter_map(|(_, f)| f.as_ref().ok()).find(|(n, _)| *n == want)?.clone();
                return Some(Go::Give(name, bytes, Box::new(|w, took| {
                    let args = w.hold.chat.args();
                    let sub = w.export_sub();
                    let r = w.go("export", sub, How::Replace, args);
                    Go::Done(if took { r } else { r.trouble(Trouble::new("E_WEB_FILE", "the browser took no file")) })
                })));
            }
            _ => return None,
        }
        let sub = sub.unwrap_or_else(|| self.export_sub());
        let args = self.hold.chat.args();
        Some(Go::Done(self.go("export", sub, How::Replace, args)))
    }

    fn runs_export(&mut self) -> Option<()> {
        let key = self.hold.exporting.picked.clone()?;
        let (on, pack) = self.entry_place(&key).and_then(|e| Some((self.on(e.chain())?, e.order?.bytes.clone())))?;
        if self.runs(self.hold.exporting.job) {
            return Some(());
        }
        let serial = self.shelf.get(MADE).and_then(|b| std::str::from_utf8(b).ok()?.parse::<u64>().ok()).unwrap_or(0) + 1;
        let (tab, now) = (self.hold.exporting.tab, self.secs());
        let job = self.read(move || makes(&on, pack.as_bytes(), tab, serial, now), move |w, said| {
            let x = &mut w.hold.exporting;
            x.job = None;
            match said.unwrap_or_else(|| Err(("E_CHAIN_UNREAD".into(), String::new()))) {
                Ok(d) => {
                    let counts = d.compliance;
                    x.done = Some(d);
                    if counts {
                        w.later(vec![(MADE.to_string(), Some(serial.to_string().into_bytes()))], |_, _| {});
                    }
                }
                Err(f) => x.said = Some(f),
            }
        });
        let x = &mut self.hold.exporting;
        (x.job, x.done, x.said) = (Some(job), None, None);
        Some(())
    }

    fn done_out(&self, d: &Done, e: Option<&Entry<'_>>) -> Out {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let line = |k: W, v: String, quiet: bool| obj(vec![("k", text(s(k))), ("quiet", if quiet { Out::B(true) } else { Out::Null }), ("v", text(v))]);
        let mut rows = Vec::new();
        if let Some(x) = &d.shape {
            rows.push(line(W::ExResTerms, s(W::ExHas), false));
            rows.push(line(W::ExRows, fill(W::BoTxs, l, &[&x.rows.to_string()]), false));
            rows.push(line(W::ExTerminal, x.terminal.as_ref().map_or_else(|| s(W::ExNoTerminal), |t| end_word(t, l)), x.terminal.is_none()));
            rows.push(line(W::CaseBoardTx, crate::fmt::short(&x.posted), false));
            rows.push(line(W::ExAttachments, fill(W::ExFilesN, l, &[&x.attachments.to_string()]), false));
            rows.push(line(W::OrdersEntryRuling, s(if x.entry { W::ExHas } else { W::ExResEntryNone }), !x.entry));
            rows.push(line(W::ExCompliance, s(if x.compliance { W::ExHas } else { W::ExResCompNone }), !x.compliance));
        }
        if let Some((st, e)) = d.statement.as_ref().zip(e) {
            let coin = e.money(&st.token, l);
            let open = ["", "open"].contains(&st.state.as_str());
            rows.push(line(W::ExTerminal, end_word(&st.state, l), open));
            rows.push(line(W::ExPrice, coin.shown(&st.price), false));
            if !st.judge_fee.is_empty() {
                rows.push(line(W::CandsQPremium, coin.shown(&st.judge_fee), false));
            }
            if !st.deposit.is_empty() {
                rows.push(line(W::OrdersKvBond, coin.shown(&st.deposit), false));
            }
            rows.push(line(W::OrdersKvLf, coin.shown(&st.lf), false));
            rows.push(line(W::ExLfFrom, s(if st.lf_source == "Priced" { W::ExLfFromPriced } else { W::ExLfFromQuoted }), true));
            for (i, k) in [W::OrdersSplitBuyer, W::OrdersSplitSeller, W::OrdersSplitJudge, W::OrdersSplitBond].into_iter().enumerate() {
                let v = st.split.as_ref().map(|x| coin.shown(&x[i]));
                rows.push(line(k, v.clone().unwrap_or_else(|| s(W::OrdersSplitLater)), v.is_none()));
            }
            rows.push(line(W::ExRows, fill(W::BoTxs, l, &[&st.rows.len().to_string()]), false));
        }
        match &d.beside {
            Some(Ok(())) => rows.push(line(W::ExCompliance, s(W::ExHas), false)),
            Some(Err((n, why))) => rows.push(line(W::ExCompliance, fault::words(n, why, l).0, true)),
            None => {}
        }
        let all = d.report.as_ref().and_then(|r| r.as_ref().ok());
        let clean = d.report.is_none() || all.is_some_and(|x| x.iter().all(|i| i.state == State::Pass));
        let n = |x: &[Item], st: State| x.iter().filter(|i| i.state == st).count().to_string();
        let counts = all.map(|x| Out::A(vec![row(s(W::ExMatch), n(x, State::Pass)), row(s(W::ExMismatch), n(x, State::Mismatch)), row(s(W::ExUnread), n(x, State::Unread))]));
        let chain = d.report.as_ref().map(|r| {
            let (word, shade, why) = match r {
                Ok(_) if clean => (W::ExMatch, "ok", None),
                Ok(x) if x.iter().any(|i| i.state == State::Mismatch) => (W::ExMismatch, "bad", None),
                Ok(_) => (W::ExUnread, "warn", None),
                Err((n, _)) => (W::ExUnread, "warn", Some(if eravon_watch::act::unread(n) { s(W::SyncReadFail) } else { fault::words(n, "", l).0 })),
            };
            obj(vec![("say", text(s(word))), ("shade", text(shade)), ("why", maybe(why, text))])
        });
        let items = list(all.into_iter().flatten().filter(|i| i.state != State::Pass), |i| {
            let (word, shade) = if i.state == State::Mismatch { (W::ExMismatch, "bad") } else { (W::ExUnread, "warn") };
            obj(vec![("detail", text(item_detail(i, l))), ("say", text(s(word))), ("shade", text(shade)), ("title", text(item_said(i, l)))])
        });
        let title = match (&d.statement, clean) {
            (Some(_), _) => W::ExDoneStatement,
            (_, true) => W::ExDoneDossier,
            _ => W::ExDoneDossierDiff,
        };
        let pieces = list(&d.files, |(k, f)| obj(vec![("fail", Out::B(f.is_err())), ("k", text(s(*k))), ("name", text(f.as_ref().map(|(n, _)| n.clone()).unwrap_or_default()))]));
        let body = obj(vec![("chain", chain.unwrap_or(Out::Null)), ("clean", Out::B(clean)), ("counts", counts.unwrap_or(Out::Null)), ("items", items), ("rows", Out::A(rows)), ("title", text(s(title)))]);
        obj(vec![("body", body), ("pieces", pieces)])
    }

    pub(crate) fn export_fields(&self) -> Vec<(&'static str, Out)> {
        let (x, l) = (&self.hold.exporting, self.lang);
        let s = |w| say(w, l).to_string();
        let sub = if self.picking_order() { self.at("export") } else { self.export_sub() };
        let at = |e: &Entry<'_>| e.row.filter(|r| r.row.placed > 0).map(|r| crate::when::day_here(r.row.placed)).unwrap_or_default();
        let here = x.picked.as_ref().and_then(|k| self.entry_place(k));
        let order = here.as_ref().map(|e| obj(vec![("name", text(self.title_of(e))), ("number", text(e.number())), ("placed", text(at(e)))]));
        let picks = list(self.matches(), |e| {
            let missing = e.order.is_none().then(|| fill(W::ExLacks, l, &[&s(W::ExMissReceipt)]));
            obj(vec![("at", text(at(&e))), ("instance", text(e.instance())), ("missing", maybe(missing, text)), ("name", text(self.title_of(&e))), ("no", text(e.number()))])
        });
        let unread = (sub == "read-fail").then(|| {
            let raw = self.lists.on.values().find_map(|s| s.said.as_ref()).map(|x| crate::after::raw(&x.name, &x.detail)).unwrap_or_default();
            obj(vec![("head", text(s(W::SyncReadFail))), ("next", text(s(W::SyncTryLater))), ("raw", text(raw))])
        });
        let said = x.said.as_ref().map(|(n, d)| {
            let (head, next) = if eravon_watch::act::unread(n) { (s(W::SyncReadFail), s(W::SyncTryLater)) } else { fault::words(n, "", l) };
            obj(vec![("bad", Out::B(true)), ("detail", text(crate::after::raw(n, d))), ("head", text(head)), ("next", text(next))])
        });
        let tab = |id: &'static str, w: W| obj(vec![("id", text(id)), ("label", text(s(w)))]);
        vec![("exports", obj(vec![
            ("busy", Out::B(sub == "busy")),
            ("done", maybe(x.done.as_ref(), |d| self.done_out(d, here.as_ref()))),
            ("order", order.unwrap_or(Out::Null)),
            ("picks", obj(vec![
                ("box", unread.unwrap_or(Out::Null)),
                ("empty", if sub == "none" { text(s(W::ExNoOrders)) } else { Out::Null }),
                ("loading", if sub == "loading" { Out::B(true) } else { Out::Null }),
                ("noMatch", if sub == "picker-nomatch" { text(s(W::ExNoMatch)) } else { Out::Null }),
                ("rows", picks),
            ])),
            ("q", text(x.q.clone())),
            ("said", said.unwrap_or(Out::Null)),
            ("tab", text(if x.tab == Tab::Statement { "statement" } else { "dossier" })),
            ("tabs", Out::A(vec![tab("dossier", W::ExTabDossier), tab("statement", W::ExTabStatement)])),
        ]))]
    }
}

fn end_word(name: &str, l: Lang) -> String {
    say(match name {
        "Refunded" => W::OrdersWordRefunded,
        "Released" => W::Done,
        "Settled" => W::OrdersWordSettled,
        "Ruled" => W::OrdersWordRuled,
        "Resigned" => W::OrdersResignOther,
        "Lapsed" => W::OrdersWordLapsed,
        "expired" => W::OrdersStateExpired,
        "" | "open" => W::ExNoTerminal,
        _ => return name.to_string(),
    }, l)
    .to_string()
}

fn kind_word(kind: &str) -> Option<W> {
    Some(match kind {
        "post" => W::ExKindPost,
        "expire" => W::ExKindExpire,
        "revoke" => W::ExKindRevoke,
        "advance" => W::ExKindAdvance,
        "initDeposit" => W::ExKindInitDeposit,
        "redraw" => W::ExKindRedraw,
        "setPayout" => W::ExKindSetPayout,
        "withdraw" => W::ExKindWithdraw,
        "sweep" => W::ExKindSweep,
        "consent" => W::ExKindConsent,
        "fundBind" => W::ExKindFundBind,
        _ => return None,
    })
}

fn item_said(i: &Item, l: Lang) -> String {
    let w = match i.item {
        Name::Posted => W::ExItemPosted,
        Name::Code => W::ExItemCode,
        Name::RowTx => W::ExItemRowTx,
        Name::RowTimestamp => W::ExItemRowTimestamp,
        Name::RowKind => W::ExItemRowKind,
        Name::OpenedBuyer => W::ExItemOpenedBuyer,
        Name::OpenedSeller => W::ExItemOpenedSeller,
        Name::OpenedCaller => W::ExItemOpenedCaller,
        Name::SettledBuyer => W::ExItemSettledBuyer,
        Name::SettledSeller => W::ExItemSettledSeller,
        Name::SeatedEvent => W::ExItemSeatedEvent,
        Name::SeatedSeatOf => W::ExItemSeatedSeatOf,
        Name::Beyond => W::ExItemBeyond,
        Name::PanelFrozen => W::ExItemPanelFrozen,
        Name::Terminal => W::ExItemTerminal,
        Name::Anchored => W::ExItemAnchored,
        Name::EntryJudge => W::ExItemEntryJudge,
        Name::EntryAmanah => W::ExItemEntryAmanah,
        Name::EntryDecision => W::ExItemEntryDecision,
        Name::Ledger => W::ExItemLedger,
        Name::Complete => W::ExItemComplete,
    };
    match &i.row {
        Some((n, kind)) => {
            let place = fill(w, l, &[&(n + 1).to_string()]);
            kind_word(kind).map_or(place.clone(), |k| dot(&place, say(k, l)))
        }
        None => say(w, l).to_string(),
    }
}

fn item_detail(i: &Item, l: Lang) -> String {
    let why = i.why.clone().unwrap_or_default();
    if why == check::WHY_UNTRACED {
        return say(W::ExRcWhyUntraced, l).to_string();
    }
    match (l, why.is_empty()) {
        (Lang::Zh, true) => i.read.clone(),
        (Lang::Zh, false) => dot(&i.read, &why),
        _ => i.item.word().to_string(),
    }
}
