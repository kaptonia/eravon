use crate::host::Host;
use crate::safe::{buyer_of, opened, sealed};
use crate::say::{bool_of, list, maybe, obj, say, str_of, text, Word};
use crate::web::{unstored, Args, Go, How, Trouble, Web};
use eravon_casepost::blossom::{probe_over, Takes};
use eravon_casepost::host::{Host as _, Set};
use eravon_casepost::letter::Case;
use eravon_casepost::post::{self, CaseRef};
use eravon_casepost::table::{set_stations, stations, Stations};
use eravon_galeed::vault::Key;
use eravon_literals::json::{read_raw, write, Out, Raw};
use eravon_web_post::desk::{Desk, Live, Slot, SEAT};
use eravon_web_post::keys::Held;
use eravon_web_post::ship::Bought;
use eravon_web_post::{Air, Chest, House, Keep};
use std::collections::BTreeMap;
use std::future::Future;
use std::rc::Rc;

pub const SET: &str = "messages";

#[derive(Clone, Debug, Default)]
pub struct Looked {
    files: BTreeMap<String, (Takes, u64)>,
    pub(crate) bad: Option<String>,
    pub(crate) kind: Option<String>,
}

struct Box_ {
    host: Host,
    master: Key,
}

impl Chest for Box_ {
    fn shut(&self, name: &str, plain: &[u8]) -> Option<Vec<u8>> {
        sealed(&self.host, &self.master, plain, name).ok()
    }

    fn open(&self, name: &str, shut: &[u8]) -> Option<Vec<u8>> {
        opened(&self.master, shut, name).map(|b| b.to_vec())
    }
}

fn set_of(b: &[u8], own: &Stations) -> Option<Set> {
    let v = read_raw(b).ok()?;
    let urls = |k: &str| -> Vec<String> { crate::say::arr_of(&v, k).iter().filter_map(|u| u.as_str().map(str::to_string)).collect() };
    let now = stations();
    let gone = urls("gone");
    let whole = |mine: Vec<String>, now: &[String], own: &[String]| {
        let mut out: Vec<String> = now.iter().filter(|u| !gone.contains(u)).cloned().collect();
        out.extend(mine.into_iter().filter(|u| !now.contains(u) && !own.contains(u)));
        out
    };
    let inbox = whole(urls("inbox"), &now.inbox, &own.inbox);
    Some(Set { on: bool_of(&v, "on")?, inbox: if inbox.is_empty() { now.inbox.clone() } else { inbox }, files: whole(urls("files"), &now.files, &own.files) })
}

fn set_bytes(s: &Set) -> Vec<u8> {
    let urls = |v: &[String]| list(v, |u| text(u.clone()));
    let now = stations();
    let mine = |all: &[String], now: &[String]| all.iter().filter(|u| !now.contains(u)).cloned().collect::<Vec<String>>();
    let gone: Vec<String> = now.inbox.iter().filter(|u| !s.inbox.contains(u)).chain(now.files.iter().filter(|u| !s.files.contains(u))).cloned().collect();
    write(&obj(vec![("files", urls(&mine(&s.files, &now.files))), ("gone", urls(&gone)), ("inbox", urls(&mine(&s.inbox, &now.inbox))), ("on", Out::B(s.on))]))
}

pub(crate) fn bought(pack: &str) -> Option<Bought> {
    let p = eravon_link::pack::pack(pack.as_bytes()).ok()?;
    let case = Case::new(p.chain_id, &p.instance, &p.case_id)?;
    let title = eravon_literals::constants::order_number(p.chain_id, &p.instance);
    Some(Bought { at: CaseRef { case, title, seat: SEAT.into() }, seller: p.listing.order.seller_key.to_ascii_lowercase(), buyer: p.receipt.buyer_key.to_ascii_lowercase() })
}

impl Web {
    pub(crate) fn stations_here(&mut self) {
        let Some(site) = self.site.as_ref().filter(|s| !s.relays.is_empty() || !s.files.is_empty()) else { return };
        if self.own_stations.directory.is_empty() {
            self.own_stations = stations();
        }
        let (relays, files, own) = (site.relays.clone(), site.files.clone(), self.own_stations.clone());
        let mut directory = own.directory.clone();
        directory.extend(relays.iter().filter(|u| !own.directory.contains(u)).cloned());
        set_stations(Some(Stations { directory, inbox: if relays.is_empty() { own.inbox } else { relays }, files: if files.is_empty() { own.files } else { files } }));
    }

    pub(crate) fn sit_down(&mut self) {
        self.fill_agents();
        self.notify_known();
        let Some((safe, open)) = self.safe.as_ref().zip(self.open.as_ref()) else { return };
        let Some(buyer) = safe.entropy(&open.master).and_then(|e| buyer_of(&e)) else { return };
        let chest = Box_ { host: self.host, master: open.master.clone() };
        let kept: Vec<(&str, &[u8])> = self.shelf.keys().filter_map(|k| Some((k, self.shelf.get(k)?))).collect();
        let keep = Rc::new(Keep::of(kept.into_iter(), Box::new(chest)));
        let set = self.shelf.get(SET).and_then(|b| opened(&open.master, b, SET)).and_then(|b| set_of(&b, &self.own_stations));
        let desk = Desk::with(Box::new(Held::new(&buyer.address, *buyer.key)), self.agent_desks(), keep, set, Rc::new(self.lang), self.seat_from());
        self.sat(desk);
        self.orders_known();
        self.fetch_goes_on();
    }

    pub(crate) fn orders_known(&mut self) {
        let all = self.orders().iter().filter_map(|id| self.order(id)).filter_map(|o| bought(&o.pack)).collect();
        if let Some(d) = &self.desk {
            d.house.buys(all);
        }
        self.fill_book();
    }

    pub fn house(&self) -> Option<Rc<House>> {
        self.desk.as_ref().map(|d| d.house.clone())
    }


    pub(crate) fn wait<T: 'static, F: Future<Output = T> + 'static>(&mut self, work: impl FnOnce(Rc<House>, Air) -> F, then: impl FnOnce(&mut Web, T) -> Go + 'static) -> Option<Go> {
        let slot: Slot<T> = self.desk.as_mut()?.start(work);
        let mut then = Some(then);
        Some(Go::Wait(Box::new(move |w| {
            let got = slot.borrow_mut().take()?;
            Some(then.take()?(w, got))
        })))
    }

    pub(crate) fn unread(&self) -> u64 {
        self.house().map_or(0, |h| crate::chat::unread(&h))
    }

    pub(crate) fn mail(&self) -> Option<Set> {
        self.house()?.set()
    }

    pub(crate) fn arrive_stations(&self, screen: &str) -> Option<(&'static str, &'static str)> {
        match screen {
            "set-stations" => Some(("set-stations", self.stations_state())),
            "set-station-add" => Some(("set-station-add", "idle")),
            _ => None,
        }
    }

    fn stations_state(&self) -> &'static str {
        let (Some(h), Some(set)) = (self.house(), self.mail()) else { return "off" };
        if !set.on {
            return "off";
        }
        let looked = &self.hold.stations.files;
        let file = |t: Takes| set.files.iter().any(|u| looked.get(u).is_some_and(|(x, _)| *x == t));
        let lives: Vec<Option<Live>> = set.inbox.iter().map(|u| h.live_of(u).map(|(l, _)| l)).collect();
        if lives.iter().any(|l| *l == Some(Live::Unreachable)) || file(Takes::Down) {
            "unreachable"
        } else if file(Takes::MediaOnly) {
            "media-only"
        } else if file(Takes::Refused) {
            "refused"
        } else if lives.iter().any(|l| *l != Some(Live::Ok)) {
            "checking"
        } else if set.inbox.len() == 1 {
            "relay-last"
        } else {
            "normal"
        }
    }

    fn keep_set(&mut self, set: Set, then: impl FnOnce(&mut Web, Result<(), Trouble>) -> Go + 'static) -> Go {
        let made = self.open.as_ref().map(|o| sealed(&self.host, &o.master, &set_bytes(&set), SET));
        match made {
            Some(Ok(b)) => Go::Save(vec![(SET.to_string(), Some(b))], Box::new(move |w, took| {
                if !took {
                    return then(w, Err(unstored()));
                }
                if let Some(d) = w.desk.as_mut() {
                    d.change_set(Some(set));
                }
                then(w, Ok(()))
            })),
            Some(Err(l)) => then(self, Err(l.into())),
            None => then(self, Err(Trouble::new("E_WEB_LOCKED", "locked"))),
        }
    }

    pub(crate) fn keeps_wide(&mut self, set: Set) {
        if let Some(Ok(b)) = self.open.as_ref().map(|o| sealed(&self.host, &o.master, &set_bytes(&set), SET)) {
            self.stores(vec![(SET.to_string(), Some(b))]);
        }
        if let Some(d) = self.desk.as_mut() {
            d.change_set(Some(set));
        }
    }

    pub(crate) fn stations(&mut self, here: &str, name: &str, args: &Raw) -> Option<Go> {
        self.desk.as_ref()?;
        match (here, name) {
            ("set-stations" | "msg-inbox" | "chat", "set-messages") => {
                let on = bool_of(args, "on").unwrap_or(true);
                let set = Set { on, ..self.mail().unwrap_or_else(post::defaults) };
                let screen = ["set-stations", "msg-inbox", "chat"].into_iter().find(|s| *s == here)?;
                Some(self.keep_set(set, move |w, r| {
                    if on && r.is_ok() {
                        w.sync(true);
                    }
                    let sub = w.state_again(screen);
                    let to = w.go(screen, sub, How::Replace, w.hold.chat.args());
                    Go::Done(match r {
                        Ok(()) => to,
                        Err(t) => to.trouble(t),
                    })
                }))
            }
            ("set-stations", "msg-status" | "refresh") => self.look_at_stations(),
            ("set-stations", "set-inbox-remove" | "set-files-remove") => self.changed_station(&str_of(args, "url")?, false, name == "set-inbox-remove"),
            ("set-station-add", "set-inbox-add" | "set-files-add") => {
                self.hold.stations.bad = str_of(args, "url");
                self.changed_station(&str_of(args, "url")?, true, name == "set-inbox-add")
            }
            _ => None,
        }
    }

    fn changed_station(&mut self, url: &str, add: bool, relay: bool) -> Option<Go> {
        let mut set = self.mail().unwrap_or_else(|| Set { on: false, ..post::defaults() });
        let kind = Args { kind: Some(if relay { "inbox" } else { "files" }.to_string()), ..Args::default() };
        if let Err((n, d)) = post::station(if relay { &mut set.inbox } else { &mut set.files }, url, add, relay) {
            if !add {
                let sub = self.stations_state();
                return Some(Go::Done(self.go("set-stations", sub, How::Replace, Args::default()).trouble(Trouble::new(n, d))));
            }
            let sub = if n == post::E_STATION_HAVE { "dup" } else { "bad" };
            return Some(Go::Done(self.go("set-station-add", sub, How::Replace, kind).failed()));
        }
        Some(self.keep_set(set, move |w, r| match r {
            Ok(()) => {
                w.hold.stations.bad = None;
                let sub = w.stations_state();
                Go::Done(w.go("set-stations", sub, if add { How::Back } else { How::Replace }, Args::default()))
            }
            Err(t) if add => Go::Done(w.go("set-station-add", "idle", How::Replace, kind).trouble(t)),
            Err(t) => {
                let sub = w.stations_state();
                Go::Done(w.go("set-stations", sub, How::Replace, Args::default()).trouble(t))
            }
        }))
    }

    fn look_at_stations(&mut self) -> Option<Go> {
        self.set("set-stations", "checking");
        self.wait(
            |h, air| async move {
                let Some(set) = h.set() else { return Vec::new() };
                let Ok(me) = eravon_casepost::book::Me::of(&*h, &h.me) else { return Vec::new() };
                let mut out = Vec::new();
                for url in set.files {
                    let t = probe_over(&air, &url, &me.comm, h.now()).await;
                    out.push((url, t));
                }
                out
            },
            |w, got| {
                let now = w.secs();
                w.hold.stations.files = got.into_iter().map(|(u, t)| (u, (t, now))).collect();
                let sub = w.stations_state();
                Go::Done(w.go("set-stations", sub, How::Replace, Args::default()))
            },
        )
    }

    pub(crate) fn state_again(&self, screen: &'static str) -> &'static str {
        self.arrive_with(screen, "", &self.hold.chat.args()).filter(|(s, _)| *s == screen).map_or("", |(_, sub)| sub)
    }

    pub(crate) fn stations_fields(&self) -> Vec<(&'static str, Out)> {
        let set = self.mail().unwrap_or_else(|| Set { on: false, ..post::defaults() });
        let h = self.house();
        let when = |t: u64| text(crate::when::minute(t));
        let inbox = list(&set.inbox, |u| {
            let live = h.as_ref().filter(|_| set.on).and_then(|h| h.live_of(u));
            let state = match live {
                Some((Live::Ok, _)) => "ok",
                Some((Live::Unreachable, _)) => "unreachable",
                _ => "",
            };
            obj(vec![("checkedAt", maybe(live, |(_, t)| when(t))), ("checkedAtSecs", maybe(live, |(_, t)| crate::when::secs(t))), ("live", maybe(live, |(l, _)| text(l.as_str()))), ("state", text(state)), ("url", text(u.clone()))])
        });
        let files = list(&set.files, |u| {
            let seen = self.hold.stations.files.get(u).copied();
            let state = seen.map_or("", |(t, _)| t.word());
            let live = seen.map(|(t, _)| if t == Takes::Down { "unreachable" } else { "ok" });
            obj(vec![("checkedAt", maybe(seen, |(_, t)| when(t))), ("checkedAtSecs", maybe(seen, |(_, t)| crate::when::secs(t))), ("live", maybe(live, text)), ("state", text(state)), ("url", text(u.clone()))])
        });
        vec![("shown", obj(vec![("post", obj(vec![("files", files), ("inbox", inbox), ("on", Out::B(set.on)), ("refused", Out::Null), ("said", Out::Null)]))]))]
    }

    pub(crate) fn station_add_fields(&self) -> Vec<(&'static str, Out)> {
        vec![("stationAdd", obj(vec![("kind", text(self.hold.stations.kind.clone().unwrap_or_else(|| "inbox".into()))), ("url", text(self.hold.stations.bad.clone().unwrap_or_default()))]))]
    }

    pub(crate) fn banner(&self, name: &str) -> (String, String) {
        let (head, next) = match name {
            post::E_CHAIN_UNREAD => (Word::ErrEMSGCHAINUNREAD, Word::ErrEMSGCHAINUNREADNext),
            "E_MSG_NO_CASE" => (Word::ErrEMSGNOCASE, Word::ErrEMSGNOCASENext),
            eravon_casepost::refuse::RELAY_DOWN => (Word::ErrEMSGRELAYDOWN, Word::ErrEMSGRELAYDOWNNext),
            post::E_NO_MESSAGE => (Word::ErrEMSGNOMESSAGE, Word::ErrEMSGNOMESSAGENext),
            post::E_NOT_FILE => (Word::ErrEMSGNOTFILE, Word::ErrEMSGNOTFILENext),
            crate::proof::E_PICK_LINE => (Word::ErrEMSGPICKLINE, Word::ErrEMSGPICKLINENext),
            eravon_casepost::refuse::FILE_GONE => (Word::ErrEMSGFILEGONE, Word::ErrEMSGFILEGONENext),
            eravon_casepost::refuse::FILES_DOWN => (Word::ErrEMSGFILESDOWN, Word::ErrEMSGFILESDOWNNext),
            eravon_casepost::refuse::TRANSCRIPT_UNBOUND => (Word::ErrEMSGTRANSCRIPTUNBOUND, Word::ErrEMSGTRANSCRIPTUNBOUNDNext),
            post::E_UNSENT => (Word::ErrEMSGUNSENT, Word::ErrEMSGUNSENTNext),
            eravon_casepost::refuse::NOT_MEMBER => (Word::ErrEMSGNOTMEMBER, Word::ErrEMSGNOTMEMBERNext),
            eravon_casepost::refuse::HIDDEN_NO_JUDGE => (Word::ErrEMSGHIDDENNOJUDGE, Word::ErrEMSGHIDDENNOJUDGENext),
            eravon_casepost::refuse::TOO_LONG => (Word::ErrEMSGTOOLONG, Word::ErrEMSGTOOLONGNext),
            _ => (Word::FirstFailed, Word::FaultNextWorkerPanicked),
        };
        (say(head, self.lang).to_string(), say(next, self.lang).to_string())
    }
}
