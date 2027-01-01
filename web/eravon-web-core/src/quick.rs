use crate::safe::buyer_of;
use crate::say::{arr_of, bool_of, obj, secret_of, str_of, text};
use crate::setup::unlock_sub;
use crate::shelf::Change;
use crate::web::{unstored, Args, Asked, Go, How, Reply, Standing, Trouble, Web};
use eravon_galeed::vault::Zeroizing;
use eravon_literals::json::{Out, Raw};
use zikaron_webunlock::{head, open, seal, Fresh, Head, INPUT, NONCE, SALT, SECRET};

pub const QUICK: &str = "quick";
const PRODUCT: &str = "eravon";

type Bytes32 = Zeroizing<[u8; SECRET]>;

fn hexed(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhexed(s: &str) -> Option<Vec<u8>> {
    let s = s.as_bytes();
    (s.len() % 2 == 0).then(|| s.chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()).collect::<Option<Vec<u8>>>()).flatten()
}

fn secret(args: &Raw) -> Option<Bytes32> {
    let all = arr_of(args, "secret");
    let mut out = Zeroizing::new([0u8; SECRET]);
    if all.len() != SECRET {
        return None;
    }
    for (to, n) in out.iter_mut().zip(all) {
        *to = u8::try_from(n.as_u64()?).ok()?;
    }
    Some(out)
}

pub(crate) fn dropped() -> Change {
    (QUICK.to_string(), None)
}

impl Web {
    fn sealed_quick(&self) -> Option<Head> {
        self.shelf.get(QUICK).and_then(|b| head(b).ok())
    }

    pub(crate) fn quick_ready(&self) -> bool {
        self.quick_can && self.standing() == Standing::Locked && self.sealed_quick().is_some()
    }

    pub(crate) fn quick_asks(&self) -> bool {
        self.quick_can && self.standing() == Standing::Open && self.sealed_quick().is_none()
    }

    pub(crate) fn quick_word(&self) -> &'static str {
        if !self.quick_can {
            "none"
        } else if self.sealed_quick().is_some() && self.standing() != Standing::Dead {
            "on"
        } else {
            "off"
        }
    }

    pub(crate) fn quick_sealed_out(&self) -> Out {
        let h = self.sealed_quick().filter(|_| self.quick_can && self.standing() != Standing::Dead);
        h.map_or(Out::Null, |h| obj(vec![("id", text(hexed(&h.credential))), ("salt", text(hexed(&h.input)))]))
    }

    fn made(&self, args: &Raw) -> Result<Change, Trouble> {
        let bad = |w: &str| Trouble::new("E_WEB_QUICK", w);
        let credential = str_of(args, "id").and_then(|s| unhexed(&s)).ok_or_else(|| bad("id"))?;
        let input: [u8; INPUT] = str_of(args, "salt").and_then(|s| unhexed(&s)).and_then(|b| b.try_into().ok()).ok_or_else(|| bad("salt"))?;
        let secret = secret(args).ok_or_else(|| bad("secret"))?;
        let master = self.open.as_ref().map(|o| o.master.clone()).ok_or_else(|| bad("locked"))?;
        let fresh = self.host.bytes::<SALT>().zip(self.host.bytes::<NONCE>()).map(|(salt, nonce)| Fresh { salt, nonce }).ok_or_else(|| bad("random"))?;
        let sealed = seal(PRODUCT, &secret, &Head { credential, input }, &fresh, &master[..]).map_err(|_| bad("form"))?;
        Ok((QUICK.to_string(), Some(sealed)))
    }

    fn opens_quick(&self, args: &Raw) -> Option<eravon_galeed::vault::Key> {
        let got = open(PRODUCT, &*secret(args)?, self.shelf.get(QUICK)?).ok()?;
        let mut master = Zeroizing::new([0u8; 32]);
        master.copy_from_slice(got.bytes().get(..32).filter(|_| got.bytes().len() == 32)?);
        let safe = self.safe.as_ref()?;
        safe.open(master.clone()).filter(|o| safe.entropy(&o.master).and_then(|e| buyer_of(&e)).is_some())?;
        Some(master)
    }

    fn drops_quick(&mut self, then: impl FnOnce(&mut Web, bool) -> Reply + 'static) -> Go {
        if self.shelf.get(QUICK).is_none() {
            return Go::Done(then(self, true));
        }
        Go::Save(vec![dropped()], Box::new(move |w, took| Go::Done(then(w, took))))
    }

    fn quick_next(&mut self, with: &Args) -> Reply {
        self.to_backup(with.clone())
    }

    pub(crate) fn quickly(&mut self, here: &str, name: &str, args: &Raw, with: &Args) -> Option<Go> {
        let with = with.carried();
        match (here, name) {
            ("quick-unlock", "QuickEnable") if self.quick_asks() => Some(Go::Done(self.go("quick-unlock", "busy", How::Replace, with))),
            ("quick-unlock", "QuickSkip" | "QuickNext") if self.standing() == Standing::Open => Some(Go::Done(self.quick_next(&with))),
            ("quick-unlock", "QuickRefused") => Some(Go::Done(self.go("quick-unlock", "fail", How::Replace, with).failed())),
            ("quick-unlock", "QuickMade") if self.at("quick-unlock") == "busy" && self.standing() == Standing::Open => Some(match self.made(args) {
                Err(t) => Go::Done(self.go("quick-unlock", "fail", How::Replace, with).trouble(t)),
                Ok(c) => Go::Save(vec![c], Box::new(move |w, took| {
                    let r = w.go("quick-unlock", if took { "done" } else { "fail" }, How::Replace, with);
                    Go::Done(if took { r } else { r.trouble(unstored()) })
                })),
            }),
            ("set-security", "SetQuick") if bool_of(args, "on") == Some(true) && self.quick_asks() => {
                self.hold.quick = false;
                Some(self.ask(secret_of(args, "pin"), |w, asked| {
                    w.hold.quick = matches!(asked, Asked::Right(_));
                    Go::Done(match asked {
                        Asked::Right(_) => Reply::stay(),
                        Asked::Wrong(_) => Reply::stay().failed(),
                        Asked::Dead => w.go("unlock", "dead", How::Clear, Args::default()).failed(),
                        Asked::Not(t) => Reply::stay().trouble(t),
                    })
                }))
            }
            ("set-security", "SetQuick" | "DropQuick") if self.standing() == Standing::Open => {
                self.hold.quick = false;
                Some(self.drops_quick(|_, took| if took { Reply::stay() } else { Reply::stay().trouble(unstored()) }))
            }
            ("set-security", "QuickMade") if std::mem::take(&mut self.hold.quick) && self.standing() == Standing::Open => Some(match self.made(args) {
                Err(t) => Go::Done(Reply::stay().trouble(t)),
                Ok(c) => Go::Save(vec![c], Box::new(|_, took| Go::Done(if took { Reply::stay() } else { Reply::stay().trouble(unstored()) }))),
            }),
            ("set-security", "QuickRefused") => {
                self.hold.quick = false;
                Some(Go::Done(Reply::stay().failed()))
            }
            ("unlock", "QuickUnlock") if self.quick_ready() => Some(Go::Done(self.go("unlock", "quick-busy", How::Replace, with))),
            ("unlock", "UsePin") if self.standing() == Standing::Locked => {
                let sub = unlock_sub(self);
                Some(Go::Done(self.go("unlock", sub, How::Replace, with)))
            }
            ("unlock", "QuickSecret") if self.quick_ready() && self.at("unlock") == "quick-busy" => match self.opens_quick(args) {
                Some(master) => Some(Go::Done(self.unlocked(Asked::Right(master), with))),
                None => Some(self.quick_gone(with)),
            },
            ("unlock", "QuickRefused") if self.standing() == Standing::Locked && self.at("unlock") == "quick-busy" => {
                if str_of(args, "why").as_deref() == Some("no-seal") {
                    return Some(self.quick_gone(with));
                }
                Some(Go::Done(self.go("unlock", "quick-fail", How::Replace, with).failed()))
            }
            _ => None,
        }
    }

    fn quick_gone(&mut self, with: Args) -> Go {
        self.drops_quick(move |w, _| w.go("unlock", "quick-gone", How::Replace, with).failed())
    }
}
