use crate::passcode;
use crate::recovery::{self, Inside, Refused};
use crate::safe::{buyer_of, marks, marks_change, order_ids, tries_change, words_of, Handed, Kdf, Lack, Open, Order, Safe, ENTROPY_LEN, VAULT};
use crate::say::{arr_of, bool_of, num_of, secret_of, str_of, Secret};
use crate::shelf::Change;
use crate::web::{unstored, Args, Asked, Fresh, Go, How, Reply, Standing, Trouble, Unshut, Web};
use eravon_galeed::vault::{Key, Zeroizing};
use eravon_literals::json::Raw;

const PICKS: usize = 3;

fn done(r: Reply) -> Option<Go> {
    Some(Go::Done(r))
}

fn in_setup(with: &Args) -> bool {
    with.flow.as_deref().is_some_and(|f| ["new", "words", "file"].contains(&f))
}

fn picks(random: &[u8]) -> Vec<usize> {
    let mut left: Vec<usize> = (0..12).collect();
    let mut out: Vec<usize> = random.iter().map(|b| left.remove(usize::from(*b) % left.len())).collect();
    out.sort_unstable();
    out
}

pub(crate) fn unlock_sub(w: &Web) -> &'static str {
    if w.tries_left() == 1 {
        "last"
    } else if w.awaited() {
        "pending"
    } else {
        ""
    }
}

impl Web {
    pub(crate) fn left_for(&mut self, screen: &str) {
        if screen != "new-words" {
            if let Some(f) = self.hold.fresh.as_mut() {
                f.shown = false;
            }
        }
        if screen != "set-words" {
            self.hold.shown = None;
        }
        if screen != "restore-file" {
            self.hold.file = None;
            self.hold.unshut = None;
        }
        self.hold.pin_left = None;
        self.hold.verify = None;
        self.hold.looked = false;
        self.hold.bad_word = None;
    }

    pub(crate) fn arrive(&self, screen: &str, asked: &str) -> Option<(&'static str, &'static str)> {
        self.arrive_with(screen, asked, &Args::default())
    }

    pub(crate) fn arrive_with(&self, screen: &str, asked: &str, with: &Args) -> Option<(&'static str, &'static str)> {
        let standing = self.standing();
        let shut = match standing {
            Standing::Absent => Some(("start", self.start_state())),
            Standing::Dead => Some(("unlock", "dead")),
            Standing::Damaged => Some(("unlock", "damaged")),
            Standing::Locked => Some(("unlock", if self.quick_ready() && asked != "pin" { "quick" } else { unlock_sub(self) })),
            Standing::Open => None,
        };
        let mine = |to| Some(shut.unwrap_or(to));
        let fresh = self.hold.fresh.as_ref();
        match screen {
            "start" if asked == "start.lang" => Some(("start", "lang")),
            "start" if standing == Standing::Absent => Some(("start", self.start_state())),
            "start" => mine(("home", "")),
            "new-words" | "new-check" if standing != Standing::Absent => mine(("restore", "has-identity")),
            "new-words" => Some(match fresh {
                None => ("start", self.start_state()),
                Some(_) if asked == "new-words.leave" => ("new-words", "leave"),
                Some(f) => ("new-words", if f.seen { "seen" } else { "" }),
            }),
            "new-check" => Some(match fresh {
                None => ("start", self.start_state()),
                Some(f) if !f.seen => ("new-words", ""),
                Some(_) => ("new-check", ""),
            }),
            "passcode-set" => match (standing, fresh.is_some_and(|f| f.checked) || self.hold.brought.is_some()) {
                (Standing::Open, _) => Some(("restore", "has-identity")),
                (_, true) => Some(("passcode-set", "")),
                _ => mine(("start", "")),
            },
            "quick-unlock" => mine(if self.quick_asks() { ("quick-unlock", "") } else { ("backup-file", self.backup_state()) }),
            "backup-file" => mine(("backup-file", self.backup_state())),
            "setup-done" => mine(("setup-done", self.done_state())),
            "restore" if standing == Standing::Absent => Some(("restore", "")),
            "restore" => mine(("restore", "has-identity")),
            "restore-words" if standing == Standing::Damaged => shut,
            "restore-words" if standing == Standing::Open => Some(("restore", "has-identity")),
            "restore-words" => Some(("restore-words", "")),
            "restore-file" if standing == Standing::Damaged => shut,
            "restore-file" => Some(("restore-file", "")),
            "unlock" => mine(("home", "")),
            "forgot" => match standing {
                Standing::Open if self.hold.recovered => Some(("forgot", "done")),
                Standing::Locked | Standing::Dead => Some(("forgot", "")),
                _ => mine(("home", "")),
            },
            s if self.ask_page() == Some(s) => Some((self.ask_page()?, self.sign_sub())),
            "wipe" if standing == Standing::Absent => shut,
            "wipe" => Some(("wipe", self.wipe_state())),
            "agent-link" | "agent-wallet" => self.arrive_agents(screen),
            "entry" => match self.entry_state() {
                Some(s) => Some(("entry", s)),
                None => shut,
            },
            other => {
                if shut.is_some() && crate::pages::OPEN_ONLY.contains(&other) {
                    return shut;
                }
                self.arrive_settings(other).or_else(|| self.arrive_stations(other)).or_else(|| self.arrive_ship(other, asked, with)).or_else(|| self.arrive_chat(other, with)).or_else(|| self.arrive_proof(other, with)).or_else(|| self.arrive_complaint(other)).or_else(|| self.arrive_export(other, asked)).or_else(|| self.arrive_pay(other)).or_else(|| self.arrive_door(other)).or_else(|| self.arrive_orders(other, asked)).or_else(|| self.arrive_order(other, with)).or_else(|| self.arrive_after(other, with)).or_else(|| (other == "fee-usdc" && self.after.flow.is_some()).then(|| ("fee-usdc", self.fee_usdc_sub()))).or_else(|| self.arrive_net(other)).or_else(|| self.arrive_agents(other)).or_else(|| (other == "restore-scan").then(|| ("restore-scan", self.restore_sub()))).map(|to| shut.unwrap_or(to))
            }
        }
    }

    fn start_state(&self) -> &'static str {
        if self.fatal.is_some() {
            "fatal"
        } else if self.site.is_none() {
            "loading"
        } else if self.awaited() {
            "pending"
        } else if self.place.ios_tab {
            "a2hs"
        } else {
            ""
        }
    }

    pub(crate) fn backup_state(&self) -> &'static str {
        match self.stale() {
            Some("order") => "stale",
            Some("hand") => "stale-hand",
            Some(_) => "stale-passcode",
            None => "",
        }
    }

    fn done_state(&self) -> &'static str {
        if self.awaited() {
            "pending"
        } else if self.place.persisted == Some(false) {
            "persist-no"
        } else {
            ""
        }
    }

    fn wipe_state(&self) -> &'static str {
        if self.standing() != Standing::Open {
            "locked"
        } else if self.stale().is_some() {
            "stale"
        } else if !self.orders().is_empty() {
            "open-orders"
        } else {
            ""
        }
    }

    pub(crate) fn setup(&mut self, here: &str, name: &str, args: &Raw, with: Args) -> Option<Go> {
        match (here, name) {
            ("start" | "new-words" | "wipe" | "agent-link", "NewIdentity") => {
                if self.standing() != Standing::Absent {
                    let (to, sub) = self.arrive("restore", "")?;
                    return done(self.go(to, sub, How::Push, with.carried()).failed());
                }
                self.set("new-words", "busy");
                let from_here = here == "new-words";
                Some(Go::Then(Box::new(move |w| {
                    let how = if from_here { How::Replace } else { How::Push };
                    let args = Args { n: None, ..with.flow("new") };
                    let made = w.host.bytes::<ENTROPY_LEN>().zip(w.host.bytes::<PICKS>()).and_then(|(e, p)| {
                        let entropy = Zeroizing::new(e.to_vec());
                        Some(Fresh { words: words_of(&entropy)?, entropy, picks: picks(&p), bad: Vec::new(), shown: false, seen: false, checked: false })
                    });
                    let ok = made.is_some();
                    w.hold.fresh = made;
                    let r = w.go("new-words", if ok { "" } else { "fail-entropy" }, how, args);
                    Go::Done(Reply { ok, ..r })
                })))
            }
            ("start", "refresh") => {
                let sub = self.start_state();
                done(self.go("start", sub, How::Replace, with.carried()))
            }
            ("new-words", "ShownWords") => {
                let f = self.hold.fresh.as_mut()?;
                (f.shown, f.seen) = (true, true);
                done(self.go("new-words", "shown", How::Replace, with.carried()))
            }
            ("new-words", "HideWords") => {
                self.hold.fresh.as_mut()?.shown = false;
                done(self.go("new-words", "seen", How::Replace, with.carried()))
            }
            ("new-words", "DropFresh") => {
                self.hold.fresh = None;
                let sub = self.start_state();
                done(self.go("start", sub, How::Clear, Args { flow: None, ..with.carried() }))
            }
            ("new-check", "CheckWord") => {
                let f = self.hold.fresh.as_ref()?;
                let at = usize::try_from(num_of(args, "at")?).ok().filter(|i| f.picks.contains(i))?;
                let hit = said_word(&str_of(args, "word")?) == f.words[at];
                done(Reply { hit: Some(hit), ..Reply::stay() })
            }
            ("new-check", "ConfirmIdentity") => {
                let f = self.hold.fresh.as_mut().filter(|f| f.seen)?;
                let said: Vec<(u64, String)> = arr_of(args, "answers").iter().filter_map(|a| if let Raw::Arr(a) = a { Some((a.first()?.as_u64()?, said_word(a.get(1)?.as_str()?))) } else { None }).collect();
                f.bad = f.picks.iter().copied().filter(|i| !said.iter().any(|(at, w)| *at == *i as u64 && *w == f.words[*i])).collect();
                f.checked = f.bad.is_empty();
                let ok = f.checked;
                done(if ok { self.go("passcode-set", "", How::Push, with.carried()) } else { self.go("new-check", "wrong", How::Replace, with.carried()).failed() })
            }
            ("passcode-set", "SetPin" | "RecoverWords") => {
                let entropy = match name {
                    "SetPin" => self.hold.fresh.as_ref().filter(|f| f.checked)?.entropy.clone(),
                    _ => self.hold.brought.clone()?,
                };
                self.set_passcode(entropy, secret_of(args, "pin"), secret_of(args, "again"), with)
            }
            ("restore-words", "RecoverWords") => {
                let words: Vec<Secret> = arr_of(args, "words").iter().map(|w| Zeroizing::new(said_word(w.as_str().unwrap_or_default()))).collect();
                self.recover(&words, with)
            }
            ("backup-file", "ExportBackup") => {
                if self.standing() != Standing::Open {
                    return None;
                }
                self.set("backup-file", "busy");
                Some(Go::Then(Box::new(move |w| {
                    w.hand_file(Box::new(move |w, took| {
                        let r = w.go("backup-file", if took.is_ok() { "made" } else { "fail-write" }, How::Replace, with.carried());
                        Go::Done(told(r, took))
                    }))
                })))
            }
            ("backup-file", "PeekBackup") => {
                let bytes = self.take_file(args)?.1;
                self.look_again(&bytes, with)
            }
            ("backup-file", "BackupStored") => {
                self.hold.recovered = false;
                if !in_setup(&with) {
                    return done(Reply::back());
                }
                let sub = self.done_state();
                done(self.go("setup-done", sub, How::Clear, with.carried()))
            }
            ("restore-file", "PickBackup") => {
                self.hold.unshut = None;
                self.hold.file = Some(self.take_file(args)?);
                done(self.go("restore-file", "picked", How::Replace, with.carried()))
            }
            ("restore-file", "PeekBackup") => {
                if let Some(f) = self.take_file(args) {
                    self.hold.file = Some(f);
                }
                let (name, bytes) = self.hold.file.clone()?;
                self.unshut(name, bytes, secret_of(args, "password"), with)
            }
            ("restore-file", "RestoreBackup") => {
                let u = self.hold.unshut.take()?;
                self.set("restore-file", "busy");
                Some(Go::Then(Box::new(move |w| w.restore(u, with))))
            }
            ("unlock", "Unlock") => {
                if !matches!(self.standing(), Standing::Locked | Standing::Dead) {
                    return None;
                }
                self.set("unlock", "busy");
                Some(self.ask(secret_of(args, "pin"), move |w, asked| Go::Done(w.unlocked(asked, with))))
            }
            ("wipe", "Wipe") => {
                let args = secret_of(args, "pin");
                if self.standing() == Standing::Open && self.at("wipe") != "fail" {
                    self.set("wipe", "busy");
                    return Some(self.ask(args, move |w, asked| w.wipe_asked(asked, with)));
                }
                self.set("wipe", "busy");
                Some(self.wiped("wipe", "fail"))
            }
            _ => None,
        }
    }

    pub(crate) fn unlocked(&mut self, asked: Asked, with: Args) -> Reply {
        match asked {
            Asked::Right(master) => {
                let Some(open) = self.safe.as_ref().and_then(|s| s.open(master)) else {
                    self.damaged = Some(format!("{VAULT}: key"));
                    return self.go("unlock", "damaged", How::Clear, Args::default()).failed();
                };
                self.open = Some(open);
                self.sit_down();
                self.fetch_agents();
                if let Some(page) = self.ask_page().filter(|_| self.ask_waits().is_some()) {
                    let sub = self.sign_sub();
                    return self.go(page, sub, How::Clear, Args::default());
                }
                if self.arrival.title().is_some() {
                    let sub = self.entry_state().unwrap_or("opening");
                    return self.go("entry", sub, How::Clear, Args::default());
                }
                if self.pair_waits() {
                    let sub = self.link_state();
                    return self.go("agent-link", sub, How::Clear, Args::default());
                }
                Reply::to("home".to_string(), How::Clear, Args::default())
            }
            Asked::Wrong(left) => {
                let sub = if left == 1 { "last" } else { "wrong" };
                self.go("unlock", sub, How::Replace, with.carried().left(left)).failed()
            }
            Asked::Dead => self.go("unlock", "dead", How::Clear, Args::default()).failed(),
            Asked::Not(t) => {
                let (to, sub) = self.arrive("unlock", "pin").unwrap_or(("unlock", ""));
                self.go(to, sub, How::Replace, with.carried()).trouble(t)
            }
        }
    }

    fn wipe_asked(&mut self, asked: Asked, with: Args) -> Go {
        let sub = self.wipe_state();
        match asked {
            Asked::Right(_) => self.wiped("wipe", "fail"),
            Asked::Wrong(left) => {
                self.hold.pin_left = Some(left);
                Go::Done(self.go("wipe", sub, How::Replace, with.carried().left(left)).failed())
            }
            Asked::Dead => Go::Done(self.go("unlock", "dead", How::Clear, Args::default()).failed()),
            Asked::Not(t) => Go::Done(self.go("wipe", sub, How::Replace, with.carried()).trouble(t)),
        }
    }

    pub(crate) fn wiped(&mut self, screen: &'static str, failed: &'static str) -> Go {
        self.get_up();
        let mut keys: Vec<String> = self.shelf.keys().map(str::to_string).chain(self.behind_keys()).collect();
        keys.sort();
        keys.dedup();
        let changes = keys.into_iter().map(|k| (k, None)).collect();
        Go::Save(changes, Box::new(move |w, took| {
            if !took {
                w.sit_down();
                return Go::Done(w.go(screen, failed, How::Replace, Args::default()).trouble(unstored()));
            }
            w.close();
            (w.safe, w.damaged, w.handed) = (None, None, None);
            Go::Done(w.go(screen, "done", How::Clear, Args::default()))
        }))
    }

    fn set_passcode(&mut self, entropy: crate::safe::Entropy, pin: Secret, again: Secret, with: Args) -> Option<Go> {
        let refuse = |w: &mut Web, sub| done(w.go("passcode-set", sub, How::Replace, with.carried()).failed());
        match passcode::trouble(&pin) {
            Some(passcode::Trouble::Shape) => return refuse(self, "fail-shape"),
            Some(_) => return refuse(self, "fail-simple"),
            None if pin != again => return refuse(self, "fail-differ"),
            None => {}
        }
        self.set("passcode-set", "busy");
        Some(Go::Then(Box::new(move |w| {
            let sealed = w.fresh_key(&pin).and_then(|(kdf, key)| w.reseal(&entropy, kdf, key));
            match sealed {
                Err(t) => Go::Done(w.go("passcode-set", "", How::Replace, with.carried()).trouble(t)),
                Ok((safe, open)) => {
                    let mut changes = vec![safe.change(), tries_change(0)];
                    if w.safe.is_none() {
                        changes.push(crate::quick::dropped());
                    }
                    Go::Save(changes, Box::new(move |w, took| {
                        if !took {
                            return Go::Done(w.go("passcode-set", "fail-store", How::Replace, with.carried()).failed());
                        }
                        w.take_open(safe, open);
                        w.hold = Default::default();
                        Go::Done(w.past_passcode(with))
                    }))
                }
            }
        })))
    }

    pub(crate) fn fresh_key(&self, pin: &str) -> Result<(Kdf, Key), Trouble> {
        let kdf = Kdf::fresh(&self.host)?;
        let key = kdf.key(&self.host, pin)?.ok_or_else(|| Trouble::new("E_WEB_VAULT", "kdf"))?;
        Ok((kdf, key))
    }

    fn reseal(&self, entropy: &[u8], kdf: Kdf, key: Key) -> Result<(Safe, Open), Trouble> {
        let damaged = |what: &str| Trouble::new("E_WEB_VAULT", what);
        match &self.safe {
            None => {
                let address = buyer_of(entropy).ok_or_else(|| damaged("address"))?.address;
                Ok(Safe::new(&self.host, entropy, &address, self.secs(), kdf, key)?)
            }
            Some(s) => {
                let master = s.master_by_words(entropy).ok_or_else(|| damaged("spare"))?;
                Ok(s.resealed(&self.host, &master, kdf, key)?)
            }
        }
    }

    fn past_passcode(&mut self, with: Args) -> Reply {
        if with.is("forgot") || with.is("locked") {
            self.hold.recovered = true;
            return self.go("forgot", "done", How::Clear, with.carried());
        }
        if self.quick_asks() {
            return self.go("quick-unlock", "", How::Clear, with.carried());
        }
        self.to_backup(with)
    }

    pub(crate) fn to_backup(&mut self, with: Args) -> Reply {
        if with.is("words") || with.is("file") {
            self.settle_restore(&with);
            let sub = self.restore_sub();
            return self.go("restore-scan", sub, How::Clear, with.carried());
        }
        let sub = self.backup_state();
        self.go("backup-file", sub, How::Clear, with.carried())
    }

    fn recover(&mut self, words: &[Secret], with: Args) -> Option<Go> {
        if !matches!(self.standing(), Standing::Absent | Standing::Locked | Standing::Dead) || words.len() != 12 {
            return None;
        }
        use eravon_galeed::words::MnemonicError as E;
        let with = Args { flow: with.flow.or_else(|| Some("words".to_string())), ..with };
        let fail = |w: &mut Web, sub| done(w.go("restore-words", sub, How::Replace, with.carried()).failed());
        let phrase = Zeroizing::new(words.iter().map(|w| w.as_str()).collect::<Vec<_>>().join(" "));
        self.hold.bad_word = words.iter().position(|w| w.is_empty() || w.contains(' '));
        let entropy = match eravon_galeed::words::entropy(&phrase) {
            _ if self.hold.bad_word.is_some() => return fail(self, "fail-strange"),
            Ok(e) if e.len() == ENTROPY_LEN => Zeroizing::new(e),
            Err(E::UnknownWord(i)) => {
                self.hold.bad_word = Some(i);
                return fail(self, "fail-strange");
            }
            Ok(_) | Err(_) => return fail(self, "fail-invalid"),
        };
        let address = buyer_of(&entropy).map(|b| b.address);
        if self.safe.is_some() && self.address() != address {
            return fail(self, "fail-other-identity");
        }
        self.hold.brought = Some(entropy);
        let with = if self.safe.is_some() { with.flow("forgot") } else { with.carried() };
        done(self.go("passcode-set", "", How::Push, with))
    }

    pub(crate) fn inside(&self) -> Option<Inside> {
        let (safe, open) = (self.safe.as_ref()?, self.open.as_ref()?);
        let orders = order_ids(&self.shelf).iter().map(|id| Order::read(&self.shelf, &open.master, id)).collect::<Option<_>>()?;
        Some(Inside { address: safe.address.clone(), at: self.secs(), entropy: safe.entropy(&open.master)?, orders, marks: marks(&self.shelf, &open.master)? })
    }

    pub fn recovery_file(&self) -> Result<(String, Vec<u8>, Handed), Trouble> {
        let (Some(safe), Some(open)) = (&self.safe, &self.open) else { return Err(Trouble::new("E_WEB_LOCKED", "locked")) };
        let inside = self.inside().ok_or_else(|| Trouble::new("E_WEB_VAULT", "an order or the words do not open"))?;
        let bytes = recovery::made(&self.host, &safe.kdf, &open.passcode, &inside)?;
        let name = recovery::name(&safe.address, self.secs());
        let handed = Handed { at: self.secs(), name: name.clone(), salt: safe.kdf.salt, orders: inside.orders.into_iter().map(|o| o.id).collect(), marks: inside.marks.iter().filter_map(crate::hand::Mark::read).map(|m| m.case).collect() };
        Ok((name, bytes, handed))
    }

    pub(crate) fn hand_file(&mut self, then: Box<dyn FnOnce(&mut Web, Result<(), Trouble>) -> Go>) -> Go {
        let (name, bytes, handed) = match self.recovery_file() {
            Ok(f) => f,
            Err(t) => return then(self, Err(t)),
        };
        Go::Give(name, bytes, Box::new(move |w, took| {
            if !took {
                return then(w, Err(Trouble::new("E_WEB_FILE", "the browser took no file")));
            }
            Go::Save(vec![handed.change()], Box::new(move |w, _| {
                w.handed = Some(handed);
                then(w, Ok(()))
            }))
        }))
    }

    fn look_again(&mut self, bytes: &[u8], with: Args) -> Option<Go> {
        let (safe, open) = (self.safe.as_ref()?, self.open.as_ref()?);
        let bad = |w: &mut Web, why| {
            w.hold.verify = Some(why);
            done(w.go("backup-file", "verify-bad", How::Replace, with.carried()).failed())
        };
        let inside = match recovery::shut(bytes) {
            Err(_) => return bad(self, "shape"),
            Ok(s) if s.kdf != safe.kdf => return bad(self, "other"),
            Ok(s) => s.open(&open.passcode),
        };
        let inside = match inside {
            Ok(i) => i,
            Err(Refused::Password) => return bad(self, "other"),
            Err(_) => return bad(self, "shape"),
        };
        let had: Vec<String> = inside.orders.iter().map(|o| o.id.clone()).collect();
        if self.orders().iter().all(|o| had.contains(o)) {
            self.hold.looked = true;
            return done(self.go("backup-file", "verify-ok", How::Replace, with.carried()));
        }
        let handed = Handed { at: inside.at, name: recovery::name(&inside.address, inside.at), salt: safe.kdf.salt, orders: had, marks: inside.marks.iter().filter_map(crate::hand::Mark::read).map(|m| m.case).collect() };
        Some(Go::Save(vec![handed.change()], Box::new(move |w, _| {
            w.handed = Some(handed);
            let sub = w.backup_state();
            Go::Done(w.go("backup-file", sub, How::Replace, with.carried()).failed())
        })))
    }

    fn unshut(&mut self, name: String, bytes: Vec<u8>, password: Secret, with: Args) -> Option<Go> {
        self.set("restore-file", "busy");
        Some(Go::Then(Box::new(move |w| {
            let read = || -> Result<Result<Unshut, Refused>, Lack> {
                let shut = match recovery::shut(&bytes) {
                    Ok(s) => s,
                    Err(r) => return Ok(Err(r)),
                };
                let Some(key) = (if password.is_empty() { None } else { shut.kdf.key(&w.host, &password)? }) else {
                    return Ok(Err(if password.is_empty() { Refused::Password } else { Refused::Shape }));
                };
                Ok(shut.open(&key).map(|inside| Unshut { inside, kdf: shut.kdf.clone(), key, name }))
            };
            let read = match read() {
                Err(lack) => return Go::Done(w.go("restore-file", "picked", How::Replace, with.carried()).trouble(lack.into())),
                Ok(r) => r,
            };
            let sub = match &read {
                Ok(u) if w.safe.as_ref().is_some_and(|s| s.address != u.inside.address) => "fail-other-identity",
                Ok(_) => "opened",
                Err(Refused::NotOurs) => "fail-not-ours",
                Err(Refused::AppBackup) => "fail-app-backup",
                Err(Refused::Newer) => "fail-newer",
                Err(Refused::Shape) => "fail-shape",
                Err(Refused::Password) => "fail-password",
            };
            let ok = sub == "opened";
            w.hold.unshut = read.ok().filter(|_| ok);
            let r = w.go("restore-file", sub, How::Replace, with.carried());
            Go::Done(Reply { ok, ..r })
        })))
    }

    fn restore(&mut self, u: Unshut, with: Args) -> Go {
        let standing = self.standing();
        let made = if standing == Standing::Open { Ok(None) } else { self.reseal(&u.inside.entropy, u.kdf.clone(), u.key.clone()).map(Some) };
        let stop = |w: &mut Web, u: Unshut, with: &Args, t: Trouble| {
            w.hold.unshut = Some(u);
            Go::Done(w.go("restore-file", "opened", How::Replace, with.carried()).trouble(t))
        };
        let made = match made {
            Ok(m) => m,
            Err(t) => return stop(self, u, &with, t),
        };
        let Some(master) = made.as_ref().map(|(_, o)| o.master.clone()).or_else(|| self.open.as_ref().map(|o| o.master.clone())) else {
            return stop(self, u, &with, Trouble::new("E_WEB_LOCKED", "locked"));
        };
        let had = self.orders();
        let new: Vec<&Order> = u.inside.orders.iter().filter(|o| !had.contains(&o.id)).collect();
        let added = new.len();
        let changes = || -> Result<Vec<Change>, Trouble> {
            let mut c: Vec<Change> = new.iter().map(|o| o.change(&self.host, &master)).collect::<Result<_, _>>()?;
            let kept = marks(&self.shelf, &master).ok_or_else(|| Trouble::new("E_WEB_VAULT", "marks"))?;
            let more: Vec<Raw> = u.inside.marks.iter().filter(|m| !kept.contains(m)).cloned().collect();
            if !more.is_empty() {
                c.push(marks_change(&self.host, &master, &[kept, more].concat())?);
            }
            if let Some((safe, _)) = &made {
                let handed = Handed { at: u.inside.at, name: u.name.clone(), salt: safe.kdf.salt, orders: u.inside.orders.iter().map(|o| o.id.clone()).collect(), marks: u.inside.marks.iter().filter_map(crate::hand::Mark::read).map(|m| m.case).collect() };
                c.extend([safe.change(), tries_change(0), handed.change()]);
                if self.safe.is_none() {
                    c.push(crate::quick::dropped());
                }
            }
            Ok(c)
        };
        let changes = match changes() {
            Ok(c) => c,
            Err(t) => return stop(self, u, &with, t),
        };
        Go::Save(changes, Box::new(move |w, took| {
            if !took {
                return stop(w, u, &with, unstored());
            }
            let count = u.inside.orders.len() as u64;
            let Some((safe, open)) = made else {
                w.hold.merged = added;
                return Go::Done(w.go("restore", "merged", How::Clear, Args { n: Some(added as u64), ..with.carried() }));
            };
            w.take_open(safe, open);
            w.handed = Handed::read(&w.shelf);
            w.hold = Default::default();
            let flow = if standing == Standing::Absent { "file" } else { "locked" };
            Go::Done(w.past_passcode(Args { n: Some(count), ..with.flow(flow) }))
        }))
    }

    pub(crate) fn placed_words(&self) -> Option<Vec<String>> {
        self.hold.fresh.as_ref().filter(|f| f.shown).map(|f| f.words.clone())
    }

    pub(crate) fn auto_lock_asked(&mut self, args: &Raw) -> Option<Go> {
        use eravon_literals::constants::IDLE_MINUTES;
        let mut next = crate::web::Prefs { auto_lock: bool_of(args, "on").unwrap_or(self.prefs.auto_lock), minutes: self.prefs.minutes, utc: self.prefs.utc };
        if let Some(m) = num_of(args, "mins") {
            next.minutes = u32::try_from(m).ok().filter(|m| IDLE_MINUTES.contains(m))?;
        }
        Some(Go::Save(vec![next.change()], Box::new(move |w, took| {
            if !took {
                return Go::Done(Reply::default().trouble(unstored()));
            }
            w.prefs = next;
            Go::Done(Reply::stay())
        })))
    }
}

pub(crate) fn told(r: Reply, took: Result<(), Trouble>) -> Reply {
    match took {
        Ok(()) => r,
        Err(t) => Reply { toast: false, ..r.trouble(t) },
    }
}

fn said_word(w: &str) -> String {
    w.trim().to_lowercase()
}
