use super::*;
use crate::house::action::Action as Step;
use crate::house::i18n::{t, Key};
use crate::house::post::rows::{flag, get, list, num, text};
use eravon_literals::json::Out;
use eravon_ui::button::Role;
use eravon_ui::icons::Glyph;
use super::chatcard;
use eravon_ui::{card, tokens as tk};

fn seat_word(seat: &str) -> String {
    crate::house::post::words::seat_word(seat)
}

fn short(a: &str) -> String {
    eravon_orders::table::short(a)
}

fn local_day(at: u64) -> (i64, u32, u32) {
    let off = eravon_orders::when::offset_at(at);
    let (y, m, d, _, _, _) = eravon_orders::when::civil((at as i64 + off).max(0) as u64);
    (y, m, d)
}

fn day_word(at: u64, now: u64) -> String {
    let (y, m, d) = local_day(at);
    if (y, m, d) == local_day(now) {
        t(Key::DateToday)
    } else {
        crate::fill!(Key::MsgDay; m.to_string(), d.to_string())
    }
}

fn card_seat(o: &Out) -> chatcard::Seat {
    chatcard::Seat::of(&text(o, "seat"))
}

fn named_or_short(o: &Out) -> (String, bool) {
    let label = text(o, "label");
    if label.is_empty() { (short(&text(o, "address")), false) } else { (label, true) }
}

fn member_state(st: &str) -> (chatcard::MemberState, String) {
    match st {
        "none" => (chatcard::MemberState::None, t(Key::MsgStateNone)),
        "closed" | "off" => (chatcard::MemberState::Closed, t(Key::MsgStateClosed)),
        "unreachable" => (chatcard::MemberState::Down, t(Key::NetSaidUnreachable)),
        "conflict" => (chatcard::MemberState::Down, t(Key::MsgWhyConflict)),
        _ => (chatcard::MemberState::Ok, t(Key::MsgCanReceive)),
    }
}

fn said_of(to: &[Out]) -> (u8, bool, Vec<chatcard::Said>) {
    let state = |o: &Out| text(o, "state");
    let sending = to.iter().any(|o| state(o) == "sending");
    let got: Vec<&Out> = to.iter().filter(|o| matches!(state(o).as_str(), "delivered" | "received")).collect();
    let ticks = if got.is_empty() { 0 } else if got.iter().all(|o| state(o) == "received") { 2 } else { 1 };
    let any_ok = !got.is_empty();
    let said = to.iter().filter(|o| !text(o, "said").is_empty()).map(|o| chatcard::Said { words: text(o, "said"), bad: flag(o, "hard") || !any_ok, opens: flag(o, "resend") || flag(o, "settings") }).collect();
    (ticks, sending, said)
}

pub fn moving_state(up: bool, key: &str, said: String) -> (chatcard::FileState, String) {
    match eravon_casepost::moving::of(key).and_then(|m| m.percent().map(|n| (n, m.total))) {
        Some((n, total)) => (chatcard::FileState::Going(up, n), total.map(crate::house::shown::figure::size_say).unwrap_or_default()),
        None => (chatcard::FileState::Moving(up, said), String::new()),
    }
}

fn file_state(f: &Out, mine: bool) -> chatcard::FileState {
    let kept = !text(f, "path").is_empty();
    match text(f, "state").as_str() {
        "fetched" if kept => chatcard::FileState::Saved,
        "bad" => chatcard::FileState::Bad(t(Key::MsgFileBad)),
        "gone" => chatcard::FileState::Bad(t(Key::MsgFileGone)),
        _ if mine && kept => chatcard::FileState::Saved,
        _ if mine => chatcard::FileState::Sent,
        _ => chatcard::FileState::Fetch,
    }
}

fn evidence_body(e: &Out, mine: bool) -> chatcard::Body {
    let (n, f) = (num(e, "messages"), num(e, "files"));
    let sub = match (n, f) {
        (0, f) => crate::fill!(Key::BoFilesN; f.to_string()),
        (n, 0) => crate::fill!(Key::MsgEvN; n.to_string()),
        (n, f) => crate::fill!(Key::MsgEvNF; n.to_string(), f.to_string()),
    };
    let (pill, ok) = match (mine, flag(e, "chained")) {
        (false, _) => (t(Key::MsgEvReceived), true),
        (true, true) => (t(Key::MsgEvOnChain), true),
        (true, false) => (t(Key::QueueWaiting), false),
    };
    let title = if text(e, "from") == eravon_dispute::outbox::FROM_DELIVERY { t(Key::BoTabDelivery) } else { t(Key::OrdersEvidence) };
    chatcard::Body::Evidence { title, sub, pill, ok }
}

fn place_of(s: &Out, mine: bool) -> chatcard::Place {
    let rows: Vec<(String, String)> = list(s, "rows").iter().map(|r| (text(r, "label"), text(r, "value"))).collect();
    let of = |f: &str| list(s, "rows").iter().find(|r| text(r, "field") == f).map(|r| text(r, "value")).unwrap_or_default();
    let current = flag(s, "current");
    let short = [of("name"), of("city"), of("line1")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    chatcard::Place { title: t(Key::ShipOne), rows, copy_all: (!mine && current).then(|| t(Key::ShipCopyAll)), was: (!current).then(|| (short, t(Key::ShipOld))) }
}

fn system_item(m: &Out, from: &Out) -> chatcard::Item {
    let s = get(m, "system").cloned().unwrap_or(Out::Null);
    let event = text(&s, "event");
    let (text, warn, mark) = match event.as_str() {
        "judgeAdded" if text(&s, "class") == "verifier" => (t(Key::MsgVerifierAdded), false, chatcard::SysMark::Judge),
        "judgeAdded" => (t(Key::MsgJudgeAdded), false, chatcard::SysMark::Judge),
        "judgeOn" => (t(Key::MsgJudgeOn), false, chatcard::SysMark::Judge),
        "judgeSwap" => (t(Key::MsgJudgeSwap), false, chatcard::SysMark::Judge),
        "evidenceIn" => (crate::fill!(Key::MsgEvSentSys; crate::house::post::words::who_word(&text(from, "seat"), &text(from, "address"))), false, chatcard::SysMark::Judge),
        "selfClosed" => (t(Key::MsgSelfClosed), false, chatcard::SysMark::None),
        "selfReopened" => (t(Key::MsgSelfReopened), false, chatcard::SysMark::None),
        "memberClosed" => (crate::fill!(Key::MsgMemberClosed; seat_word(&text(from, "seat"))), true, chatcard::SysMark::None),
        _ => (crate::fill!(Key::MsgMemberReopened; seat_word(&text(from, "seat"))), false, chatcard::SysMark::None),
    };
    let d = get(m, "delivery").cloned().unwrap_or(Out::Null);
    let mine = flag(from, "me");
    chatcard::Item::System { id: self::text(m, "id"), text, warn, mark, seq: num(m, "seq"), unread: flag(m, "unread") && !mine, said: if mine { said_of(list(&d, "to")).2 } else { Vec::new() } }
}

pub(crate) struct Extra {
    pub set_up_at: Option<u64>,
    pub lock: Option<(u64, u64)>,
    pub fetching: Option<String>,
}

fn sys(day: String, text: String, warn: bool, mark: chatcard::SysMark) -> chatcard::Dated {
    chatcard::Dated { day, item: chatcard::Item::System { id: String::new(), text, warn, mark, seq: 0, unread: false, said: Vec::new() } }
}

fn moves_of(m: &crate::house::post::motion::Motion) -> chatcard::Moves {
    chatcard::Moves { entered: m.entered.as_ref().map(|e| (e.id.clone(), e.stamp)), ticked: m.ticked.clone(), stepped: m.stepped.clone() }
}

pub(crate) fn stream_of(rows: &[Out], picking: bool, picked: &[String], now: u64, first_new: &mut Option<String>, extra: &Extra) -> Vec<chatcard::Item> {
    let mut dated: Vec<(u64, chatcard::Dated)> = Vec::new();
    for m in rows {
        let id = text(m, "id");
        let from = get(m, "from").cloned().unwrap_or(Out::Null);
        let mine = flag(&from, "me");
        let at = num(m, "at");
        let day = if at > 0 { day_word(at, now) } else { String::new() };
        let kind = text(m, "kind");
        if kind == "system" {
            dated.push((at, chatcard::Dated { day, item: system_item(m, &from) }));
            continue;
        }
        let body = match kind.as_str() {
            "file" => {
                let f = get(m, "file").cloned().unwrap_or(Out::Null);
                let going = mine && flag(&get(m, "delivery").cloned().unwrap_or(Out::Null), "sending");
                let (state, moved) = if extra.fetching.as_deref() == Some(id.as_str()) {
                    moving_state(false, &id, t(Key::MsgDownloading))
                } else if going {
                    moving_state(true, &id, t(Key::MsgUploading))
                } else {
                    (file_state(&f, mine), String::new())
                };
                let size = if moved.is_empty() { crate::house::shown::figure::size_say(num(&f, "bytes")) } else { moved };
                chatcard::Body::File { name: text(&f, "name"), size, state, caption: text(m, "text") }
            }
            "evidence" => evidence_body(&get(m, "evidence").cloned().unwrap_or(Out::Null), mine),
            _ => match get(m, "shipTo") {
                Some(s) => chatcard::Body::Place(place_of(s, mine)),
                None => chatcard::Body::Text(text(m, "text")),
            },
        };
        let hidden = get(m, "hidden");
        let alone = hidden.filter(|h| !flag(h, "content")).and_then(|h| eravon_casepost::hidden::Of::ALL.into_iter().find(|o| o.word() == text(h, "of")));
        let body = match alone {
            Some(of) => chatcard::Body::Hidden { says: crate::house::post::hidden::says(of), missing: Some(t(Key::HideNotCome)) },
            None => body,
        };
        let d = get(m, "delivery").cloned().unwrap_or(Out::Null);
        let (ticks, sending, said) = if mine { said_of(list(&d, "to")) } else { (0, false, Vec::new()) };
        let (who, named) = named_or_short(&from);
        let former = !mine && text(&from, "seat") == "judge" && flag(&from, "former");
        dated.push((
            if at > 0 { at } else { u64::MAX },
            chatcard::Dated {
                day,
                item: chatcard::Item::Msg(chatcard::Msg {
                    id: id.clone(),
                    seq: num(m, "seq"),
                    unread: flag(m, "unread"),
                    mine,
                    seat: card_seat(&from),
                    role: seat_word(&text(&from, "seat")),
                    who,
                    named,
                    flag: former.then(|| t(Key::MsgFormerJudge)),
                    at: if at > 0 { eravon_orders::when::hm(at) } else { String::new() },
                    body,
                    ticks,
                    sending,
                    said,
                    pickable: picking && alone.is_none() && matches!(kind.as_str(), "text" | "file"),
                    picked: picked.contains(&id),
                    unseen: hidden.filter(|_| alone.is_none()).map(|_| t(Key::HideMark)),
                }),
            },
        ));
    }
    if let Some(at) = extra.set_up_at {
        dated.push((at, sys(day_word(at, now), t(Key::MsgSetUpDone), false, chatcard::SysMark::None)));
    }
    if let Some((locked, opened)) = extra.lock {
        let n = rows.iter().filter(|m| !flag(&get(m, "from").cloned().unwrap_or(Out::Null), "me") && num(m, "at") >= locked && num(m, "gotAt") >= opened.saturating_sub(1)).count();
        if n > 0 {
            dated.push((opened, sys(day_word(opened, now), crate::fill!(Key::MsgLockCatch; n.to_string()), false, chatcard::SysMark::Lock)));
        }
    }
    dated.sort_by_key(|(at, _)| *at);
    let dated: Vec<chatcard::Dated> = dated.into_iter().map(|(_, d)| d).collect();
    if let Some(f) = chatcard::first_unread(&dated) {
        if first_new.is_none() {
            *first_new = Some(f);
        }
    }
    chatcard::arrange(dated, first_new.as_deref(), &t(Key::MsgRemind))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Draft {
    pub text: String,
    pub file: Option<(String, String)>,
    pub hide: Option<bool>,
}

impl Draft {
    pub(super) fn id(instance: &str, line: &str) -> egui::Id {
        egui::Id::new(("chat-draft", instance.to_ascii_lowercase(), line.to_string()))
    }

    pub(super) fn hiding(&self, line: &str, due: bool) -> bool {
        line == crate::house::post::hidden::ALL && self.hide.unwrap_or(due && self.file.is_some())
    }

    fn attach(&mut self, path: String, size: String) {
        self.file = Some((path, size));
        self.hide = self.hide.filter(|on| *on);
    }

    pub(super) fn back(&mut self, text: String, hidden: bool) {
        self.text = text;
        if hidden || !(self.file.is_some() || self.hide == Some(true)) {
            self.hide = Some(hidden);
        }
    }

    fn said(&self, line: &str, due: bool) -> &'static str {
        let said = self.hide.or_else(|| self.hiding(line, due).then_some(true)).filter(|_| line == crate::house::post::hidden::ALL);
        match said {
            Some(true) => "true",
            Some(false) => "false",
            None => "",
        }
    }
}

impl Win {
    pub(super) fn chat_tab(&mut self, ui: &mut egui::Ui, instance: &str) {
        let pass = ui.ctx().cumulative_pass_nr();
        let pass_id = egui::Id::new(("chat-pass", instance.to_string()));
        let new_id = egui::Id::new(("chat-new-from", instance.to_string()));
        let last_pass: u64 = ui.ctx().data(|d| d.get_temp(pass_id)).unwrap_or(0);
        let entered = pass > last_pass + 1;
        ui.ctx().data_mut(|d| d.insert_temp(pass_id, pass));
        let p = &self.shell.desk.post;
        let line = p.line_on(instance);
        let loaded = p.instance.eq_ignore_ascii_case(instance) && p.lines.is_some();
        let stale = p.seen_gen != crate::house::post::listen::generation();
        if entered {
            ui.ctx().data_mut(|d| d.remove_temp::<String>(new_id));
        }
        if !loaded || stale || entered {
            self.shell.desk.post.seen_gen = crate::house::post::listen::generation();
            let _ = self.step(Step::MsgList, &[("instance", instance), ("line", &line)]);
            if self.shell.desk.post.status.is_none() || entered {
                let _ = self.step(Step::MsgStatus, &[(crate::house::post::page::QUIET, "true")]);
            }
        }
        let lines = self.shell.desk.post.lines.clone();
        let msgs = crate::house::post::page::listed(&self.shell.desk.post);
        let Some(Ok(lines)) = lines else {
            if let Some(Err(e)) = lines {
                let (n, d) = e.split_once(": ").unwrap_or((e.as_str(), ""));
                states::err_box(ui, "chat-unread", &crate::house::refusal::line(crate::lang::lang(), n, d), &crate::house::refusal::next(crate::lang::lang(), n).unwrap_or_default(), &t(Key::U3RawError), e.as_str());
            } else {
                eravon_ui::sheet::busy_note(ui, &t(Key::DoingReadHome), true);
            }
            return;
        };
        let company = flag(&lines, "company");
        let set_up = flag(&lines, "setUp");
        let master = flag(&lines, "on");
        let open = set_up && !company && master;
        let cells: Vec<chatcard::LineCell> = if open {
            list(&lines, "lines").iter().map(|l| chatcard::LineCell { label: if text(l, "line") == "all" { t(Key::MsgLineAll) } else { t(Key::PlCands) }, unread: num(l, "unread") as usize }).collect()
        } else {
            Vec::new()
        };
        let words: Vec<String> = list(&lines, "lines").iter().map(|l| text(l, "line")).collect();
        let at = words.iter().position(|w| *w == line).unwrap_or(0);
        let line = words.get(at).cloned().unwrap_or(line);
        let muted = flag(&lines, "muted");
        let receiving = flag(&lines, "receiving");
        let shown_members: Vec<&Out> = list(&lines, "members").iter().filter(|m| line == "all" || flag(m, "me") || list(m, "lines").iter().any(|l| matches!(l, Out::S(w) if *w == line)) || text(m, "seat") == "judge").filter(|m| !(company && flag(m, "me"))).collect();
        let mut members: Vec<(chatcard::Member, (String, String, String), bool)> = shown_members
            .iter()
            .map(|m| {
                let (st, says) = member_state(&text(m, "state"));
                let (who, named) = named_or_short(m);
                (chatcard::Member { seat: card_seat(m), role: seat_word(&text(m, "seat")), me: flag(m, "me"), who, named, state: if flag(m, "me") { chatcard::MemberState::Ok } else { st }, state_says: says }, (text(m, "address"), text(m, "label"), text(m, "seat")), flag(m, "me"))
            })
            .collect();
        let rank = |s: chatcard::Seat| match s {
            chatcard::Seat::Buyer => 1,
            chatcard::Seat::Seller => 2,
            chatcard::Seat::Judge => 3,
        };
        members.sort_by_key(|(m, _, me)| (!*me, rank(m.seat)));
        let member_addrs: Vec<(String, String, String)> = members.iter().map(|(_, a, _)| a.clone()).collect();
        let members: Vec<chatcard::Member> = members.into_iter().map(|(m, _, _)| m).collect();
        let picked = self.shell.desk.post.picked_on(instance).map(<[String]>::to_vec);
        let (picking, picked) = (picked.is_some(), picked.unwrap_or_default());
        let now = self.shell.desk.now();
        let rows: Vec<Out> = match &msgs {
            Some(Ok(m)) if text(m, "instance").eq_ignore_ascii_case(instance) => list(m, "messages").to_vec(),
            _ => Vec::new(),
        };
        let status = self.shell.desk.post.status.clone().and_then(|r| r.ok());
        let extra = Extra {
            set_up_at: (line == "all").then(|| status.as_ref().map(|s| num(s, "setUpAt"))).flatten().filter(|t| *t > 0),
            lock: self.shell.desk.post.lock,
            fetching: self.shell.desk.post.fetching.clone(),
        };
        let mut first_new: Option<String> = ui.ctx().data(|d| d.get_temp(new_id));
        let items = stream_of(&rows, picking, &picked, now, &mut first_new, &extra);
        if let Some(f) = &first_new {
            ui.ctx().data_mut(|d| d.insert_temp(new_id, f.clone()));
        }
        let setting_up = self.shell.desk.post.setting_up;
        let block = if company {
            Some(chatcard::Block { title: t(Key::ErrEMSGCOMPANY), sub: t(Key::MsgCompanySub), key: None, blue: false, busy: false })
        } else if !set_up {
            Some(chatcard::Block { title: t(Key::MsgSetUpTitle), sub: t(Key::MsgSetUpSub), key: Some(if setting_up { t(Key::MsgSettingUp) } else { t(Key::MsgSetUpKey) }), blue: true, busy: setting_up })
        } else if !master {
            Some(chatcard::Block { title: t(Key::MsgMasterOffTitle), sub: t(Key::MsgMasterOffSub), key: Some(t(Key::PhoneAllowGo)), blue: false, busy: false })
        } else {
            None
        };
        let draft_id = Draft::id(instance, &line);
        let mut draft: Draft = ui.ctx().data(|d| d.get_temp(draft_id)).unwrap_or_default();
        if draft.text.is_empty()
            && let Some(i) = crate::house::post::page::back_on(&self.shell.desk.post, instance, &line).map(|(i, _)| i)
        {
            let u = self.shell.desk.post.unsent.remove(i);
            draft.back(u.text.clone(), u.covered());
            crate::house::post::page::took(&mut self.shell, &u);
        }
        let accepted = flag(&lines, "judgeAccepted");
        let due = flag(&lines, "awaitsDelivery") && matches!(self.shell.desk.seat(), crate::house::shell::Seat::Seller);
        let hiding = draft.hiding(&line, due);
        let tools = line == crate::house::post::hidden::ALL && (accepted || hiding || !crate::house::post::page::ended_here(&self.shell, instance));
        let hide = tools.then(|| chatcard::Tool { tip: t(if accepted || hiding { Key::HideOn } else { Key::HideAfterAccept }), on: hiding, ready: accepted || hiding });
        let ship_off = self.shell.desk.sh.buyer_orders.as_ref().and_then(|b| b.find(instance)).is_some_and(|r| crate::house::post::ship::no_ship(&self.shell.desk.data, &self.shell.desk.addr, r));
        let locate = (tools && self.ship_here() && !ship_off).then(|| chatcard::Tool { tip: t(if accepted { Key::ShipSend } else { Key::HideAfterAccept }), on: false, ready: accepted });
        let shown_attach = draft.file.as_ref().map(|(p, size)| {
            let name = std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            (name, size.clone())
        });
        let (hint, attach_tip, send_tip) = (t(if hiding { Key::HideHint } else { Key::MsgHint }), t(Key::MsgAttach), t(Key::MsgSend));
        let n_picked = picked.len();
        let foot = if !open {
            None
        } else if !receiving {
            Some(chatcard::Foot::Bar { says: t(Key::MsgStateClosed), warn: true, keys: vec![(t(Key::MsgReopen), Role::Secondary, true)] })
        } else if picking {
            Some(chatcard::Foot::Bar { says: if n_picked > 0 { crate::fill!(Key::MsgSelN; n_picked.to_string()) } else { t(Key::MsgSelHint) }, warn: false, keys: vec![(t(Key::CfBack), Role::Secondary, true), (t(Key::OrdersEvidenceKey), Role::Primary, n_picked > 0)] })
        } else {
            Some(chatcard::Foot::Compose { draft: &mut draft.text, hint: &hint, attach_tip: &attach_tip, send_tip: &send_tip, attached: shown_attach, locate, hide })
        };
        let shut: Vec<String> = shown_members.iter().filter(|m| open && !flag(m, "me") && matches!(text(m, "state").as_str(), "closed" | "off")).map(|m| seat_word(&text(m, "seat"))).collect();
        if !shut.is_empty() {
            states::banner(ui, states::Banner::Warn, &crate::fill!(Key::MsgMemberClosed; shut.join(&t(Key::ListJoin))), |_| ());
            ui.add_space(tk::KEY_GAP);
        }
        let card_id = egui::Id::new(("chat", instance.to_string()));
        let view = chatcard::View {
            id: card_id,
            lines: cells,
            line: at,
            members,
            muted: open.then(|| (muted, if muted { t(Key::MsgUnmute) } else { t(Key::MsgMute) })),
            more_tip: open.then(|| t(Key::WlMore)),
            items,
            picking,
            block,
            foot,
            empty: t(Key::MsgEmpty),
            below: t(Key::MsgBelow),
            height: chatcard::room(ui, tk::PAGE_PAD),
            moves: moves_of(&self.shell.desk.post.motion),
        };
        let hits = chatcard::card(ui, view);
        let menu_id = egui::Id::new(("chat-more", instance.to_string()));
        let ask_id = egui::Id::new(("chat-close-ask", instance.to_string()));
        let ev_id = egui::Id::new(("chat-ev-ask", instance.to_string()));
        let del_id = egui::Id::new(("chat-delivery", instance.to_string()));
        let mut more_at: Option<egui::Rect> = ui.ctx().data(|d| d.get_temp::<egui::Rect>(menu_id.with("at")));
        let mut seen: Option<u64> = None;
        let mut asked_file = false;
        for h in hits {
            match h {
                chatcard::Hit::Line(i) => {
                    if let Some(w) = words.get(i) {
                        ui.ctx().data_mut(|d| d.remove_temp::<String>(new_id));
                        let _ = self.step(Step::MsgLine, &[("instance", instance), ("line", w)]);
                    }
                }
                chatcard::Hit::Member(i) => {
                    if let Some((a, l, _)) = member_addrs.get(i) {
                        self.party_open(a, l);
                    }
                }
                chatcard::Hit::Mute => {
                    let _ = self.step(Step::MsgMute, &[("instance", instance), ("on", if muted { "false" } else { "true" })]);
                }
                chatcard::Hit::More(r) => {
                    more_at = Some(r);
                    ui.ctx().data_mut(|d| d.insert_temp(menu_id.with("at"), r));
                    eravon_ui::menu::toggle(ui.ctx(), menu_id);
                }
                chatcard::Hit::Fetch(id) => {
                    let _ = self.step(Step::MsgFetch, &[("instance", instance), ("message", &id)]);
                }
                chatcard::Hit::Open(id) => {
                    if let Some(m) = rows.iter().find(|m| text(m, "id") == id) {
                        let path = text(&get(m, "file").cloned().unwrap_or(Out::Null), "path");
                        if let Err(e) = crate::house::platform::open_url(&format!("file://{path}")) {
                            self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Bad, head: e, next: String::new(), detail: Some("E_APP_BROWSER".into()) });
                        }
                    }
                }
                chatcard::Hit::Pick(id) => {
                    let _ = self.step(Step::MsgPick, &[("instance", instance), ("line", &line), ("message", &id)]);
                }
                chatcard::Hit::Said(id) => {
                    ui.ctx().data_mut(|d| d.insert_temp(del_id, id));
                }
                chatcard::Hit::Attach => {
                    asked_file = true;
                }
                chatcard::Hit::Unattach => draft.file = None,
                chatcard::Hit::CopyAll(id) => {
                    if let Some(s) = rows.iter().find(|m| text(m, "id") == id).and_then(|m| get(m, "shipTo")) {
                        ui.ctx().copy_text(text(s, "formatted"));
                        tell_copied(ui.ctx(), Some(text(s, "formatted")));
                    }
                }
                chatcard::Hit::CopyRow(id, i) => {
                    if let Some(v) = rows.iter().find(|m| text(m, "id") == id).and_then(|m| get(m, "shipTo")).and_then(|s| list(s, "rows").get(i)).map(|r| text(r, "value")) {
                        ui.ctx().copy_text(v.clone());
                        tell_copied(ui.ctx(), Some(v));
                    }
                }
                chatcard::Hit::Locate => {
                    self.step(Step::ShipOpen, &[("instance", instance)]);
                }
                chatcard::Hit::Hide => {
                    draft.hide = Some(!hiding);
                }
                chatcard::Hit::Send => {
                    let (text, hidden) = (draft.text.trim(), draft.said(&line, due));
                    let _ = match &draft.file {
                        Some((path, _)) => self.step(Step::MsgSendFile, &[("instance", instance), ("line", &line), ("file", path), ("text", text), ("hidden", hidden)]),
                        None => self.step(Step::MsgSend, &[("instance", instance), ("line", &line), ("text", text), ("hidden", hidden)]),
                    };
                    draft = Draft { hide: draft.hide, ..Draft::default() };
                }
                chatcard::Hit::BarKey(0) if !receiving => {
                    let _ = self.step(Step::MsgReceiving, &[("instance", instance), ("on", "true")]);
                }
                chatcard::Hit::BarKey(0) => {
                    let _ = self.step(Step::MsgPick, &[("instance", instance), ("line", &line), ("on", "false")]);
                }
                chatcard::Hit::BarKey(_) => {
                    self.shell.desk.post.quote = None;
                    let ids = picked.join(",");
                    let _ = self.step(Step::MsgEvidence, &[("instance", instance), ("messages", &ids)]);
                    ui.ctx().data_mut(|d| d.insert_temp(ev_id, true));
                }
                chatcard::Hit::BlockKey if !set_up => {
                    let _ = self.step(Step::SetMessages, &[("on", "true")]);
                }
                chatcard::Hit::BlockKey => {
                    self.go(crate::nav::Place::Settings(crate::nav::Section::Notify), ui.input(|i| i.time));
                }
                chatcard::Hit::Seen(seq) => seen = Some(seen.map_or(seq, |s| s.max(seq))),
            }
        }
        if let Some(p) = super::super::common::path_answer(ui.ctx(), draft_id.with("attach"), asked_file, crate::platform::Pick::File) {
            let size = crate::house::shown::figure::file_size_say(&p);
            draft.attach(p, size);
        }
        ui.ctx().data_mut(|d| d.insert_temp(draft_id, draft));
        if let Some(r) = more_at {
            let (pick_word, close_word) = (t(Key::MsgMoreEvidence), t(Key::MsgMoreClose));
            let items = [eravon_ui::menu::row(&pick_word), eravon_ui::menu::Item::Row(eravon_ui::menu::Row { label: &close_word, disabled: !receiving, ..Default::default() })];
            match eravon_ui::menu::show(ui.ctx(), menu_id, r, false, 180.0, &items) {
                Some(0) => {
                    let _ = self.step(Step::MsgPick, &[("instance", instance), ("line", &line), ("on", "true")]);
                }
                Some(1) if receiving => {
                    ui.ctx().data_mut(|d| d.insert_temp(ask_id, true));
                }
                _ => {}
            }
        }
        if ui.ctx().data(|d| d.get_temp::<bool>(ask_id)).unwrap_or(false) {
            let close = t(Key::MsgCloseKey);
            let ctx = ui.ctx().clone();
            let (_, hit, back) = Self::sheet_pick(&ctx, "chat-close", eravon_ui::metrics::MODAL_W, |ui, keys| {
                Self::sheet_head(ui, &t(Key::MsgCloseQ), &t(Key::MsgCloseSub));
                Self::sheet_keys(keys, &t(Key::CfBack), Some((&close, Role::Danger, true)));
            });
            if hit == Some(0) {
                self.step(Step::MsgReceiving, &[("instance", instance), ("on", "false")]);
            }
            if hit.is_some() || back {
                ctx.data_mut(|d| d.remove_temp::<bool>(ask_id));
            }
        }
        if ui.ctx().data(|d| d.get_temp::<bool>(ev_id)).unwrap_or(false) {
            let seen_first = rows.iter().any(|m| picked.contains(&text(m, "id")) && get(m, "hidden").is_some());
            self.evidence_sheet(ui.ctx(), instance, &picked, ev_id, seen_first);
        }
        if let Some(id) = ui.ctx().data(|d| d.get_temp::<String>(del_id)) {
            self.delivery_sheet(ui.ctx(), instance, &id, &rows, del_id);
        }
        let told_id = egui::Id::new(("chat-read-told", instance, line.as_str()));
        if let Some(seq) = seen.filter(|seq| ui.ctx().data(|d| d.get_temp::<u64>(told_id)).is_none_or(|told| told < *seq)) {
            ui.ctx().data_mut(|d| d.insert_temp(told_id, seq));
            let _ = self.step(Step::MsgRead, &[("instance", instance), ("line", &line), ("through", &seq.to_string()), (crate::house::post::page::QUIET, "true")]);
        }
    }

    fn evidence_sheet(&mut self, ctx: &egui::Context, instance: &str, picked: &[String], ev_id: egui::Id, hidden: bool) {
        if self.shell.desk.post.evidence_sent.as_deref().is_some_and(|i| i.eq_ignore_ascii_case(instance)) {
            self.shell.desk.post.evidence_sent = None;
            ctx.data_mut(|d| d.remove_temp::<bool>(ev_id));
            return;
        }
        let sending = ctx.data(|d| d.get_temp::<bool>(ev_id.with("sending"))).unwrap_or(false);
        let quote = self.shell.desk.post.quote.clone();
        let busy = self.shell.house_in_flight(crate::task::Kind::Post);
        let q = quote.as_ref().and_then(|r| r.as_ref().ok());
        let short = q.and_then(|q| get(q, "fee")).map(|f| text(f, "short")).filter(|s| !s.is_empty());
        let fee_say = match q.and_then(|q| get(q, "fee")) {
            Some(f) if !text(f, "fee").is_empty() => text(f, "fee"),
            Some(f) if !text(f, "unread").is_empty() => {
                let e = text(f, "unread");
                let (n, d) = e.split_once(": ").unwrap_or((e.as_str(), ""));
                crate::house::refusal::line(crate::lang::lang(), n, d)
            }
            _ => t(Key::MsgEvFeeReading),
        };
        let what = q.map(|q| {
            let f = list(q, "files").len().saturating_sub(1);
            let paper = t(Key::MsgEvPaper);
            if f > 0 { format!("{paper};{}", crate::fill!(Key::MsgEvFiles; f.to_string())) } else { paper }
        });
        let already = q.is_some_and(|q| flag(q, "already"));
        let short = short.filter(|_| !already);
        let owed = already && q.is_some_and(|q| flag(q, "owed"));
        let ready = q.is_some() && (!already || owed) && short.is_none() && !busy;
        let go = t(Key::OrdersEvidenceKey);
        let n = picked.len();
        let (_, hit, back) = Self::sheet_pick(ctx, "chat-evidence", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &crate::fill!(Key::MsgEvT; n.to_string()), &t(if hidden { Key::HideWillShow } else { Key::MsgEvS }));
            card::form(ui, |ui, f| {
                f.info_words(ui, &t(Key::DataContent), &what.clone().unwrap_or_else(|| t(Key::MsgEvTaking)));
                f.info_words(ui, &t(Key::MsgEvTo), &t(Key::MsgEvToJudge));
                f.info_words(ui, &t(Key::SetTokensFromChain), &t(Key::MsgEvChainOne));
                if !already {
                    f.info_words(ui, &t(Key::WlFee), &fee_say);
                }
                if sending && busy {
                    let _ = f.row_with(ui, Some(eravon_ui::mark::Mark::Busy), &t(Key::MsgEvTaking), "", card::Value::None, |_| ());
                }
            });
            if owed {
                states::banner(ui, states::Banner::Warn, &t(Key::MsgEvOwed), |_| ());
            } else if already {
                states::banner(ui, states::Banner::Ok, &t(Key::OrdersSentCommit), |_| ());
            }
            if let Some(s) = &short {
                states::banner(ui, states::Banner::Bad, s, |_| ());
            }
            if let Some(Err(e)) = &quote {
                let (nm, d) = e.split_once(": ").unwrap_or((e.as_str(), ""));
                states::banner(ui, states::Banner::Bad, &crate::house::refusal::line(crate::lang::lang(), nm, d), |_| ());
            }
            Self::sheet_keys(keys, &t(Key::CfBack), Some((&go, Role::Commit, ready)));
        });
        if hit == Some(0) && ready {
            let ids = picked.join(",");
            let _ = self.step(Step::MsgEvidence, &[("instance", instance), ("messages", &ids), ("send", "true")]);
            ctx.data_mut(|d| d.insert_temp(ev_id.with("sending"), true));
        } else if hit.is_some() || back {
            ctx.data_mut(|d| d.remove_temp::<bool>(ev_id.with("sending")));
            self.shell.desk.post.quote = None;
            ctx.data_mut(|d| d.remove_temp::<bool>(ev_id));
        }
    }
}

impl Win {
    pub(super) fn messages_card(&mut self, ui: &mut egui::Ui) -> bool {
        let p = &self.shell.desk.post;
        if p.inbox.is_none() && self.shell.desk.post_listener.is_some() && !self.shell.house_in_flight(crate::task::Kind::Post) {
            self.step(Step::MsgInbox, &[]);
        }
        let Some(Ok((count, o))) = self.shell.desk.post.inbox.clone() else { return false };
        let on_list = matches!(self.route(), crate::nav::Route::Root(crate::nav::Place::View(crate::nav::View::Alerts, 1)));
        if self.shell.desk.post.inbox_open && !on_list {
            let _ = self.step(Step::HomeInbox, &[("open", "false")]);
        }
        let open = self.shell.desk.post.inbox_open && on_list;
        let now = self.shell.desk.now();
        let ink = eravon_ui::palette::c(eravon_ui::palette::C::Ink);
        if !open {
            let say = if count > 0 { crate::fill!(Key::NoteMsgs; count.to_string()) } else { t(Key::NoteMsgsNone) };
            card::group_title(ui, &t(Key::BoTabMessages));
            let mut hit = false;
            card::form(ui, |ui, f| {
                let (r, _) = f.line(ui, Some(card::Lead::Glyph(Glyph::Inbox)), &say, "", false, true, ink, |ui| {
                    if count > 0 {
                        chatcard::badge_in(ui, count as usize, false);
                    }
                });
                chatcard::lead_tile(ui.painter(), chatcard::lead_at(ui.ctx(), r.rect));
                hit = r.clicked();
            });
            if hit {
                let _ = self.step(Step::HomeInbox, &[("open", "true")]);
                self.go(crate::nav::Place::View(crate::nav::View::Alerts, 1), ui.input(|i| i.time));
            }
            ui.add_space(tk::BLOCK_GAP);
            return false;
        }
        let me = match self.shell.desk.seat() {
            crate::house::shell::Seat::Seller => chatcard::Seat::Seller,
            _ => chatcard::Seat::Buyer,
        };
        let rows: Vec<Out> = list(&o, "conversations").iter().filter(|c| num(c, "unread") > 0).cloned().collect();
        let mut go: Option<(String, String)> = None;
        {
            card::form(ui, |ui, f| {
                if rows.is_empty() {
                    let _ = f.line(ui, None, &t(Key::NoteMsgsNone), "", false, false, eravon_ui::palette::c(eravon_ui::palette::C::Ink2), |_| ());
                }
                for c in &rows {
                    let last = get(c, "last").cloned().unwrap_or(Out::Null);
                    let line = text(c, "line");
                    let line_name = if line == "all" { t(Key::MsgLineAll) } else { t(Key::PlCands) };
                    let words = text(&last, "say");
                    let from = get(&last, "from").cloned().unwrap_or(Out::Null);
                    let seat = seat_word(&text(&from, "seat"));
                    let sender = if flag(&from, "me") { t(Key::MsgMe) } else if seat.is_empty() { named_or_short(&from).0 } else { seat };
                    let title = crate::house::post::page::goods_of(&self.shell, &text(c, "instance")).unwrap_or_else(|| text(c, "title"));
                    let sub = if words.is_empty() { String::new() } else { format!("{sender}:{words}") };
                    let at = num(&last, "at");
                    let muted = flag(c, "muted");
                    let n = num(c, "unread") as usize;
                    let (r, _) = f.line(ui, Some(card::Lead::Glyph(Glyph::Person)), &format!("{title} · {line_name}"), &sub, false, true, ink, |ui| {
                        chatcard::badge_in(ui, n, muted);
                        ui.label(egui::RichText::new(eravon_orders::when::clock_or_day(at, now)).font(eravon_ui::tokens::Type::Tiny.font()).family(egui::FontFamily::Monospace).color(eravon_ui::palette::c(eravon_ui::palette::C::Ink3)));
                    });
                    chatcard::lead_avatar(ui.painter(), chatcard::lead_at(ui.ctx(), r.rect), if line == "all" { me } else { chatcard::Seat::Judge });
                    if r.clicked() {
                        go = Some((text(c, "instance"), line));
                    }
                }
            });
        }
        if let Some((i, line)) = go {
            let _ = self.step(Step::HomeOrder, &[("i", &i), ("tab", "messages"), ("line", &line)]);
        }
        true
    }
}

impl Win {
    fn delivery_sheet(&mut self, ctx: &egui::Context, instance: &str, id: &str, rows: &[Out], del_id: egui::Id) {
        let Some(m) = rows.iter().find(|m| text(m, "id") == id) else {
            ctx.data_mut(|d| d.remove_temp::<String>(del_id));
            return;
        };
        let to: Vec<Out> = list(&get(m, "delivery").cloned().unwrap_or(Out::Null), "to").to_vec();
        let ink = eravon_ui::palette::c(eravon_ui::palette::C::Ink);
        let (mut resend, mut settings): (Option<String>, bool) = (None, false);
        let resending = self.shell.desk.post.resending.clone().filter(|(m, _)| m == id).map(|(_, to)| to);
        let (_, hit, back) = Self::sheet_pick(ctx, "chat-delivery", eravon_ui::metrics::MODAL_WIDE_W, |ui, keys| {
            Self::sheet_head(ui, &t(Key::MsgDeliveryTitle), "");
            card::card(ui, |ui| {
                card::form(ui, |ui, f| {
                    for o in &to {
                        let st = text(o, "state");
                        let role = seat_word(&text(o, "seat"));
                        let sub = text(o, "line");
                        let (r, _) = f.line(ui, Some(card::Lead::Glyph(Glyph::Person)), &format!("{role} · {}", named_or_short(o).0), &sub, false, false, ink, |ui| match st.as_str() {
                            "received" | "delivered" => {
                                chatcard::ticks_in(ui, if st == "received" { 2 } else { 1 });
                            }
                            _ if resending.as_deref().is_some_and(|to| to.is_empty() || to.eq_ignore_ascii_case(&text(o, "address"))) => {
                                let _ = eravon_ui::mark::mark(ui, eravon_ui::mark::Mark::Busy);
                                ui.label(egui::RichText::new(t(Key::MsgResending)).color(eravon_ui::palette::c(eravon_ui::palette::C::Ink2)));
                            }
                            _ if flag(o, "resend") || flag(o, "settings") => {
                                if flag(o, "resend") && eravon_ui::button::key(ui, &t(Key::MsgResend), Role::Secondary, true).clicked() {
                                    resend = Some(text(o, "address"));
                                }
                                if flag(o, "settings") && eravon_ui::button::key(ui, &t(Key::PhoneAllowGo), Role::Secondary, true).clicked() {
                                    settings = true;
                                }
                            }
                            _ => {}
                        });
                        chatcard::lead_small_avatar(ui.painter(), chatcard::lead_at(ui.ctx(), r.rect), chatcard::Seat::of(&text(o, "seat")));
                    }
                });
            });
            Self::sheet_keys(keys, &t(Key::ToastClose), None);
        });
        if let Some(to) = resend {
            let _ = self.step(Step::MsgResend, &[("instance", instance), ("message", id), ("to", &to)]);
        }
        if settings {
            ctx.data_mut(|d| d.remove_temp::<String>(del_id));
            self.go(crate::nav::Place::Settings(crate::nav::Section::Notify), ctx.input(|i| i.time));
            return;
        }
        if hit.is_some() || back {
            ctx.data_mut(|d| d.remove_temp::<String>(del_id));
        }
    }
}

#[cfg(test)]
mod quote_tests {
    use super::*;
    use crate::house::i18n::get;
    use crate::lang::{lang, Lang};

    fn words(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|x| words(x, out)),
            egui::Shape::Text(t) => out.push(t.galley.job.text.clone()),
            _ => {}
        }
    }

    fn drawn(already: bool) -> Vec<String> {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let fee = Out::O(vec![("fee", Out::S("0.0001 ETH".into())), ("short", Out::S("not enough for the fee".into()))]);
        let mut quote = vec![("fee", fee), ("files", Out::A(vec![Out::Null])), ("ok", Out::B(true)), ("quote", Out::B(true))];
        if already {
            quote.push(("already", Out::B(true)));
        }
        sh.desk.post.quote = Some(Ok(Out::O(quote)));
        let mut win = crate::window::faces::fresh_win(sh, Typed::default(), Ux { wizard_asked: true, ..Ux::default() });
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(crate::window::W, crate::window::H));
        let mut said = Vec::new();
        for i in 0..12 {
            let out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(f64::from(i) * 0.5), ..Default::default() }, |ui| win.evidence_sheet(ui.ctx(), "0x00000000000000000000000000000000000000aa", &["ab".to_string()], egui::Id::new("quote-test"), false));
            said.clear();
            out.shapes.iter().for_each(|c| words(&c.shape, &mut said));
        }
        said
    }

    #[test]
    fn a_sellers_file_goes_hidden_once_delivery_is_due_whenever_it_was_picked_and_only_an_answer_given_says_otherwise() {
        let hidden = |d: &Draft, line: &str, due: bool| Some(d.said(line, due)).filter(|v| !v.is_empty());
        let mut d = Draft { text: "成品".into(), ..Draft::default() };
        assert_eq!((hidden(&d, "all", true), hidden(&d, "all", false)), (None, None), "words say nothing until the key is touched");
        d.attach("/a/成品.zip".into(), "1 KB".into());
        assert_eq!((d.hiding("all", false), hidden(&d, "all", false)), (false, None), "picked before a judge accepts: the send decides");
        assert_eq!((d.hiding("all", true), hidden(&d, "all", true)), (true, Some("true")), "victim: a seller who picked the goods early and whose judge gets them");
        assert_eq!((d.hiding("judge", true), hidden(&d, "judge", true)), (false, None));
        d.hide = Some(false);
        assert_eq!((d.hiding("all", true), hidden(&d, "all", true)), (false, Some("false")), "turned off by hand, it stays off");
        d.attach("/a/二稿.zip".into(), "1 KB".into());
        assert!(d.hiding("all", true), "another file is asked about anew");
    }

    #[test]
    fn evidence_already_submitted_is_said_before_the_key_is_pressed_and_shows_no_fee() {
        let l: Lang = lang();
        let has = |v: &[String], w: &str| v.iter().any(|t| t.contains(w));
        let (done, fee) = (get(l, Key::OrdersSentCommit).0, get(l, Key::WlFee).0);
        let (first, again) = (drawn(false), drawn(true));
        assert!(!has(&first, &done) && has(&first, &fee) && has(&first, "not enough for the fee"), "{first:?}");
        assert!(has(&again, &done) && !has(&again, &fee) && !has(&again, "not enough for the fee"), "victim: a party asked to pay for evidence already given: {again:?}");
    }
}
