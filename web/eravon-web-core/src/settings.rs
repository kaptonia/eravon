use crate::passcode;
use crate::safe::words_of;
use crate::own::{own, Own};
use crate::say::{list, maybe, num_of, obj, secret_of, str_of, text};
use crate::setup::told;
use crate::web::{unstored, Args, Asked, Go, How, Reply, Standing, Trouble, Web};
use eravon_literals::json::{Out, Raw};

impl Web {
    pub(crate) fn arrive_settings(&self, screen: &str) -> Option<(&'static str, &'static str)> {
        Some(match screen {
            "settings" => ("settings", if self.handed.is_some() && self.stale().is_some() { "stale" } else if self.orders_unfiled() > 0 { "stale" } else if self.handed.is_some() { "backed" } else { "normal" }),
            "set-security" => ("set-security", "normal"),
            "set-passcode" => ("set-passcode", "idle"),
            "set-words" => ("set-words", "ask"),
            "set-recovery" => ("set-recovery", "ask"),
            crate::notify::PAGE => (crate::notify::PAGE, self.notify_state()),
            "set-wipe" => ("set-wipe", self.set_wipe_state()),
            "set-move-app" => ("set-move-app", if self.orders_here().is_empty() { "no-orders" } else { "normal" }),
            _ => return None,
        })
    }

    fn set_wipe_state(&self) -> &'static str {
        if self.orders_unfiled() > 0 {
            "warn-stale"
        } else if !self.orders().is_empty() {
            "warn-open"
        } else {
            "ask"
        }
    }

    fn not_right(&mut self, screen: &'static str, wrong: &'static str, stay: &'static str, asked: Asked) -> Option<Reply> {
        let here = Args::default();
        match asked {
            Asked::Right(_) => None,
            Asked::Wrong(_) => Some(self.go(screen, wrong, How::Replace, here).failed()),
            Asked::Dead => Some(self.go("unlock", "dead", How::Clear, here).failed()),
            Asked::Not(t) => Some(self.go(screen, stay, How::Replace, here).trouble(t)),
        }
    }

    pub(crate) fn settings(&mut self, here: &str, name: &str, args: &Raw) -> Option<Go> {
        if self.standing() != Standing::Open {
            return None;
        }
        match (here, name) {
            ("set-move-app", "pack-save") => {
                let o = self.orders_here().get(usize::try_from(num_of(args, "n")?).ok()?)?;
                let (name, bytes) = (format!("eravon-order-{}.json", o.pack.instance.to_ascii_lowercase().trim_start_matches("0x").get(..8)?), o.bytes.as_bytes().to_vec());
                Some(Go::Give(name, bytes, Box::new(|w, took| {
                    let r = w.go("set-move-app", "normal", How::Replace, Args::default());
                    Go::Done(if took { r } else { r.trouble(Trouble::new("E_WEB_FILE", "the browser took no file")) })
                })))
            }
            (_, "Lock") => {
                self.close();
                let (to, sub) = self.arrive("unlock", "")?;
                Some(Go::Done(self.go(to, sub, How::Clear, Args::default())))
            }
            ("set-security", "SetAutoLock") => self.auto_lock_asked(args),
            ("set-passcode", "ChangePin") => {
                let (old, next, again) = (secret_of(args, "old"), secret_of(args, "next"), secret_of(args, "again"));
                if passcode::trouble(&next).is_some() {
                    return Some(Go::Done(self.go("set-passcode", "simple", How::Replace, Args::default()).failed()));
                }
                if next != again {
                    return Some(Go::Done(self.go("set-passcode", "mismatch", How::Replace, Args::default()).failed()));
                }
                self.set("set-passcode", "busy");
                Some(self.ask(old, move |w, asked| {
                    let asked = match asked {
                        Asked::Right(master) => master,
                        other => return Go::Done(w.not_right("set-passcode", "wrong", "idle", other).unwrap_or_default()),
                    };
                    Go::Then(Box::new(move |w| {
                        let stop = |w: &mut Web, t| Go::Done(w.go("set-passcode", "idle", How::Replace, Args::default()).trouble(t));
                        let made = w.fresh_key(&next).and_then(|(kdf, key)| {
                            let safe = w.safe.as_ref().ok_or_else(unstored)?;
                            Ok(safe.resealed(&w.host, &asked, kdf, key)?)
                        });
                        let (safe, open) = match made {
                            Ok(m) => m,
                            Err(t) => return stop(w, t),
                        };
                        Go::Save(vec![safe.change()], Box::new(move |w, took| {
                            if !took {
                                return stop(w, unstored());
                            }
                            w.take_open(safe, open);
                            Go::Done(w.go("set-passcode", "redownload", How::Replace, Args::default()))
                        }))
                    }))
                }))
            }
            ("set-passcode", "recovery-download") if self.at("set-passcode") == "redownload" => Some(self.hand_from_settings()),
            ("set-recovery", "recovery-download") => {
                if ["saved", "save-fail"].contains(&self.at("set-recovery")) {
                    return Some(Go::Done(self.go("set-recovery", "ask", How::Replace, Args::default())));
                }
                if str_of(args, "pin").is_none_or(|p| p.is_empty()) {
                    return Some(Go::Done(self.go("set-recovery", "wrong", How::Replace, Args::default()).failed()));
                }
                Some(self.ask(secret_of(args, "pin"), |w, asked| match w.not_right("set-recovery", "wrong", "ask", asked) {
                    Some(r) => Go::Done(r),
                    None => w.hand_from_settings(),
                }))
            }
            ("set-words", "RevealWords") => Some(self.ask(secret_of(args, "pin"), |w, asked| {
                let master = match asked {
                    Asked::Right(master) => master,
                    other => return Go::Done(w.not_right("set-words", "wrong", "ask", other).unwrap_or_default()),
                };
                w.hold.shown = w.safe.as_ref().and_then(|s| s.entropy(&master)).and_then(|e| words_of(&e));
                let ok = w.hold.shown.is_some();
                let r = w.go("set-words", if ok { "shown" } else { "ask" }, How::Replace, Args::default());
                Go::Done(if ok { r } else { r.trouble(Trouble::new("E_WEB_VAULT", "words")) })
            })),
            ("set-words", "HideWords") => {
                self.hold.shown = None;
                self.set("set-words", "ask");
                Some(Go::Done(Reply::back()))
            }
            ("set-wipe", "wipe") => {
                self.set("set-wipe", "busy");
                Some(self.ask(secret_of(args, "pin"), |w, asked| {
                    let sub = w.set_wipe_state();
                    match w.not_right("set-wipe", "wrong", sub, asked) {
                        Some(r) => Go::Done(r),
                        None => w.wiped("set-wipe", sub),
                    }
                }))
            }
            _ => None,
        }
    }

    pub(crate) fn move_fields(&self) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let marks = self.hand_marks();
        let handed = |o: &crate::book::Order| marks.iter().any(|m| m.chain == o.pack.chain_id && m.case.eq_ignore_ascii_case(&o.id));
        let rows = list(self.orders_here().iter().enumerate(), |(n, o)| obj(vec![("handed", Out::B(handed(o))), ("n", Out::N(n as u64)), ("name", text(crate::orders::title_said(&o.title(), l))), ("number", text(o.number()))]));
        let say = self.orders_here().iter().any(handed).then(|| own(Own::MoveHanded, l));
        vec![("move", obj(vec![("handed", maybe(say, text)), ("orders", Out::N(self.orders_here().len() as u64)), ("rows", rows)]))]
    }

    fn hand_from_settings(&mut self) -> Go {
        self.hand_file(Box::new(|w, took| {
            let r = w.go("set-recovery", if took.is_ok() { "saved" } else { "save-fail" }, How::Replace, Args::default());
            Go::Done(told(r, took))
        }))
    }
}
