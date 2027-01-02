use crate::safe::{opened, sealed};
use crate::say::{maybe, num_of, obj, str_of, text};
use crate::web::{unstored, Args, Go, How, Reply, Standing, Web};
use eravon_literals::json::{read_raw, write, Out, Raw};

pub const KEPT: &str = "notify";
pub const PAGE: &str = "set-notify";
const WITHIN: u64 = 3_600;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Came {
    on: bool,
    state: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Kept {
    on: bool,
    asked: Option<(String, u64)>,
}

#[derive(Debug, Default)]
pub struct Notify {
    came: Option<Came>,
    kept: Kept,
    leaves: bool,
    failed: bool,
}

fn came(entry: Option<&Raw>) -> Option<Came> {
    let n = entry?.get("notify").filter(|n| !n.is_null())?;
    Some(Came { on: str_of(n, "says").as_deref() == Some("on"), state: str_of(n, "state").unwrap_or_default() })
}

fn kept_of(b: &[u8]) -> Option<Kept> {
    let v = read_raw(b).ok()?;
    Some(Kept { on: crate::say::bool_of(&v, "on")?, asked: str_of(&v, "state").zip(num_of(&v, "at")) })
}

fn bytes_of(k: &Kept) -> Vec<u8> {
    write(&obj(vec![("at", maybe(k.asked.as_ref().map(|(_, t)| *t), Out::N)), ("on", Out::B(k.on)), ("state", maybe(k.asked.as_ref().map(|(s, _)| s.clone()), text))]))
}

impl Notify {
    pub(crate) fn comes(&mut self, entry: Option<&Raw>) {
        self.came = came(entry);
    }

    pub(crate) fn closes(&mut self) {
        *self = Notify { came: self.came.take(), ..Notify::default() };
    }
}

impl Web {
    fn notify_url(&self) -> Option<String> {
        self.site.as_ref().and_then(|s| s.notify.clone())
    }

    pub(crate) fn notify_known(&mut self) {
        let Some(open) = self.open.as_ref() else { return };
        self.notify.kept = self.shelf.get(KEPT).and_then(|b| opened(&open.master, b, KEPT)).and_then(|b| kept_of(&b)).unwrap_or_default();
        let Some(c) = self.notify.came.take() else { return };
        let now = self.secs();
        let asked = self.notify.kept.asked.take_if(|(s, at)| *s == c.state && now.saturating_sub(*at) <= WITHIN);
        match asked {
            Some(_) => {
                self.notify.kept.on |= c.on;
                self.notify.failed = !c.on;
                if let Ok(b) = self.notify_sealed(&self.notify.kept) {
                    self.stores(vec![(KEPT.to_string(), Some(b))]);
                }
            }
            None => self.notify.failed = !self.notify.kept.on,
        }
    }

    fn notify_sealed(&self, k: &Kept) -> Result<Vec<u8>, crate::web::Trouble> {
        let open = self.open.as_ref().ok_or_else(|| crate::web::Trouble::new("E_WEB_LOCKED", "locked"))?;
        sealed(&self.host, &open.master, &bytes_of(k), KEPT).map_err(Into::into)
    }

    pub(crate) fn notify_left(&mut self) {
        if self.here == PAGE {
            (self.notify.leaves, self.notify.failed) = (false, false);
        }
    }

    pub(crate) fn notify_word(&self) -> &'static str {
        match (self.notify_url(), self.notify.kept.on) {
            (None, _) => "none",
            (Some(_), true) => "on",
            (Some(_), false) => "off",
        }
    }

    pub(crate) fn notify_state(&self) -> &'static str {
        match self.notify_word() {
            "none" => "site-none",
            "on" => "bound",
            _ if self.notify.leaves => "binding",
            _ if self.notify.failed => "bind-fail",
            _ => "unbound",
        }
    }

    pub(crate) fn notify_on(&self) -> Out {
        Out::B(self.notify_word() == "on")
    }

    pub(crate) fn notify_fields(&self) -> Vec<(&'static str, Out)> {
        let bound = self.notify_url().map(|_| self.notify_on());
        vec![("shown", obj(vec![("notify", obj(vec![("bound", maybe(bound, |b| b))])), ("site", obj(vec![("notifyUrl", maybe(self.notify_url(), text))]))]))]
    }

    pub(crate) fn notifying(&mut self, here: &str, name: &str) -> Option<Go> {
        if here != PAGE || name != "notify-bind" || self.standing() != Standing::Open {
            return None;
        }
        let (url, me) = (self.notify_url()?, self.address()?.to_ascii_lowercase());
        let stay = |w: &mut Web| {
            let sub = w.notify_state();
            w.go(PAGE, sub, How::Replace, Args::default())
        };
        let Some(state) = (self.host.random)(16).map(|b| b.iter().map(|x| format!("{x:02x}")).collect::<String>()) else {
            return Some(Go::Done(stay(self).trouble(crate::safe::Lack::Random.into())));
        };
        let kept = Kept { on: false, asked: Some((state.clone(), self.secs())) };
        let b = match self.notify_sealed(&kept) {
            Ok(b) => b,
            Err(t) => return Some(Go::Done(stay(self).trouble(t))),
        };
        let back = crate::agent_pages::encoded(&format!("{}/", self.agents.origin));
        let to = format!("{url}{}address={me}&state={state}&back={back}", if url.contains('?') { '&' } else { '?' });
        Some(Go::Save(vec![(KEPT.to_string(), Some(b))], Box::new(move |w, took| {
            if !took {
                return Go::Done(stay(w).trouble(unstored()));
            }
            (w.notify.kept, w.notify.leaves, w.notify.failed) = (kept, true, false);
            Go::Done(Reply { leave: Some(to), ..stay(w) })
        })))
    }
}
