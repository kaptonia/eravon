use crate::say::{bool_of, fill, list, maybe, obj, say, str_of, text, Lang, Word};
use crate::web::{unstored, Args, Go, How, Reply, Trouble, Web};
use eravon_casepost::hidden::{Before, Of};
use eravon_literals::json::{Out, Raw};
use eravon_shipto::book::{Book, E_NAMED};
use eravon_shipto::{form, places, Address, Fault, Field, Label, Tongue};
use eravon_web_post::ship::Says;

#[derive(Clone, Debug, Default)]
pub struct Form {
    pub(crate) was: Option<String>,
    address: Address,
    default: bool,
    first: bool,
    tried: bool,
    taken: bool,
    said: Option<(String, String)>,
    turn: u64,
    from_send: bool,
    pub(crate) sent: Option<(String, String)>,
}

impl Says for Lang {
    fn tongue(&self) -> Tongue {
        match self {
            Lang::Zh => Tongue::Zh,
            Lang::En => Tongue::En,
            Lang::Es => Tongue::Es,
            Lang::Ar => Tongue::Ar,
            Lang::Fr => Tongue::Fr,
            Lang::Id => Tongue::Id,
        }
    }

    fn label(&self, l: Label) -> String {
        crate::labels::SAID[l as usize][*self as usize].to_string()
    }

    fn head(&self, again: bool) -> String {
        let one = say(Word::ShipOne, *self);
        if again { format!("{one}({})", say(Word::ShipUpdated, *self)) } else { one.to_string() }
    }

    fn before(&self, of: Of) -> Before {
        crate::chat::before(of, *self)
    }
}

fn why(f: &Fault, l: Lang) -> String {
    match f {
        Fault::Missing => say(Word::ShipRequired, l).into(),
        Fault::Form(eg) => fill(Word::ShipForm, l, &[eg]),
        Fault::Phone => say(Word::ShipBadPhone, l).into(),
        Fault::Region | Fault::Country => say(Word::ShipPick, l).into(),
        Fault::Long | Fault::Absent => say(Word::ErrESHIPTOFIELD, l).into(),
    }
}

fn typed(v: Option<&Raw>, was: &Address) -> Address {
    let Some(v) = v else { return was.clone() };
    let country = str_of(v, "country").unwrap_or_else(|| was.country.clone());
    let mut a = Address { dial: was.dial.clone(), whole: was.whole, ..Address::blank(&country) };
    if was.country != a.country || a.dial.is_empty() {
        a.dial = places::dial(&a.country).unwrap_or_default().to_string();
    }
    for f in Field::ALL.into_iter().filter(|f| !matches!(f, Field::Country | Field::Phone)) {
        *a.slot(f) = str_of(v, f.word()).unwrap_or_default();
    }
    a.typed(&str_of(v, "phone").unwrap_or_default());
    a
}

impl Web {
    pub(crate) fn ship_book(&self) -> Book {
        self.house().map(|h| h.ship_book()).unwrap_or_default()
    }

    pub(crate) fn arrive_ship(&self, screen: &str, asked: &str, with: &Args) -> Option<(&'static str, &'static str)> {
        let b = self.ship_book();
        Some(match screen {
            "ship-book" if b.rows.is_empty() => ("ship-book", "empty"),
            "ship-book" => ("ship-book", if b.auto { "auto-on" } else { "ok" }),
            "ship-form" if asked == "ship-form.delete-ask" && self.hold.form.was.is_some() => ("ship-form", "delete-ask"),
            "ship-form" => match with.i {
                Some(i) if usize::try_from(i).is_ok_and(|i| i < b.rows.len()) => ("ship-form", "edit"),
                Some(_) => ("ship-book", if b.rows.is_empty() { "empty" } else { "ok" }),
                None => ("ship-form", if b.rows.is_empty() { "new-first" } else { "new" }),
            },
            "ship-country" => ("ship-country", "ok"),
            "ship-region" => ("ship-region", "ok"),
            "ship-send" => ("ship-send", self.send_state(&b)),
            _ => return None,
        })
    }

    fn send_state(&self, b: &Book) -> &'static str {
        let ready = self.house().zip(self.order_at()).and_then(|(h, o)| Some((h.case(&o.at.case)?.members.judge_accepted(), h.ship_last(&o.at).ok()?.is_some())));
        match ready {
            _ if b.rows.is_empty() => "empty",
            _ if self.hold.form.sent.is_some() => "fail",
            None | Some((false, _)) => "not-ready",
            Some((true, true)) => "replaces",
            Some((true, false)) => "ok",
        }
    }

    pub(crate) fn settle_in(&mut self, screen: &str, with: &Args) {
        match screen {
            "ship-form" if self.at("ship-form") != "delete-ask" => {
                let picked = self.hold.form.turn > 0 && self.hold.form.was == self.was_of(with);
                if !picked {
                    self.fresh_form(with);
                }
            }
            "ship-book" => self.hold.form = Form::default(),
            "chat" | "chat-member" | "chat-delivery" | "chat-close" => self.hold.chat.open(with),
            "ship-send" => {
                self.hold.chat.open(with);
                self.hold.form.sent = None;
            }
            "set-station-add" => (self.hold.stations.kind, self.hold.stations.bad) = (with.kind.clone(), None),
            "restore-scan" => self.settle_restore(with),
            _ => {}
        }
        self.settle_door(screen);
        self.settle_orders(screen, with);
        self.settle_order(screen, with);
        self.settle_after(screen, with);
        self.settle_proof(screen, with);
        self.settle_reports(screen, with);
        self.settle_net(screen, with);
        self.settle_agents(screen);
    }

    fn was_of(&self, with: &Args) -> Option<String> {
        let b = self.ship_book();
        with.i.and_then(|i| usize::try_from(i).ok()).and_then(|i| b.rows.get(i).map(|k| k.address.label.clone()))
    }

    fn fresh_form(&mut self, with: &Args) {
        let b = self.ship_book();
        let was = self.was_of(with);
        let near = b.default_one().map_or_else(|| if self.lang == Lang::Zh { "CN".to_string() } else { "US".to_string() }, |k| k.address.country.clone());
        let k = was.as_deref().and_then(|l| b.named(l));
        self.hold.form = Form {
            address: k.map_or_else(|| Address::blank(&near), |k| k.address.clone()),
            default: k.map_or(b.rows.is_empty(), |k| k.default),
            first: b.rows.is_empty(),
            from_send: with.from.as_deref() == Some("send"),
            was,
            ..Form::default()
        };
    }

    pub(crate) fn shipping(&mut self, here: &str, name: &str, args: &Raw, with: &Args) -> Option<Go> {
        let h = self.house()?;
        match (here, name) {
            ("ship-book", "book-list") => {
                let sub = self.arrive_ship("ship-book", "", with)?.1;
                Some(Go::Done(self.go("ship-book", sub, How::Replace, Args::default())))
            }
            ("ship-book", "shipto-auto") => {
                let on = bool_of(args, "on")?;
                h.ship_auto(on);
                self.stored_then(move |w, ok| {
                    let r = w.go("ship-book", if on == ok { "auto-on" } else { "auto-off" }, How::Replace, Args::default());
                    if ok { r } else { r.trouble(unstored()) }
                })
            }
            ("ship-form", "shipto-add" | "shipto-edit") => {
                let f = &mut self.hold.form;
                f.address = typed(args.get("fields"), &f.address);
                f.default = bool_of(args, "default").unwrap_or(f.default) || f.first;
                (f.tried, f.taken, f.said) = (true, false, None);
                self.saves_form()
            }
            ("ship-form", "shipto-remove") => {
                let was = self.hold.form.was.clone()?;
                h.ship_remove(&was).ok()?;
                self.stored_then(|w, ok| {
                    if !ok {
                        return w.go("ship-form", "edit", How::Replace, Args::default()).trouble(unstored());
                    }
                    w.hold.form = Form::default();
                    let sub = if w.ship_book().rows.is_empty() { "empty" } else { "ok" };
                    w.go("ship-book", sub, How::Clear, Args::default())
                })
            }
            ("ship-country" | "ship-region", "shipto-pick") => {
                let (field, value) = (str_of(args, "field")?, str_of(args, "value")?);
                let f = &mut self.hold.form;
                f.address = typed(args.get("fields"), &f.address);
                f.default = bool_of(args, "default").unwrap_or(f.default);
                match field.as_str() {
                    "country" if places::dial(&value).is_some() => f.address.move_to(&value),
                    "region" => f.address.region = value,
                    _ => return None,
                }
                f.turn += 1;
                Some(Go::Done(Reply::back()))
            }
            ("ship-send", "shipto-send") => {
                self.hold.chat.open(with);
                let (c, label) = (self.order_at()?.at, str_of(args, "label")?);
                self.set("ship-send", "sending");
                self.wait(move |h, air| eravon_web_post::ship::send(air, h, c, label), |w, r| {
                    Go::Done(match r {
                        Ok(_) => w.go("chat", "ship-card", How::Replace, w.hold.chat.args()),
                        Err((n, d)) => {
                            w.hold.form.sent = Some(w.banner(&n));
                            let args = w.hold.chat.args();
                            Reply { toast: false, ..w.go("ship-send", "fail", How::Replace, args).trouble(Trouble::new(n, d)) }
                        }
                    })
                })
            }
            _ => None,
        }
    }

    fn stored_then(&mut self, then: impl FnOnce(&mut Web, bool) -> Reply + 'static) -> Option<Go> {
        use eravon_casepost::wire::Wire as _;
        self.wait(|_, air| async move { air.kept().await }, move |w, ok| Go::Done(then(w, ok)))
    }

    fn saves_form(&mut self) -> Option<Go> {
        let (h, f) = (self.house()?, self.hold.form.clone());
        let done = match &f.was {
            Some(was) => h.ship_edit(was, f.address.clone(), f.default),
            None => {
                let Some(b) = self.host.bytes::<8>() else {
                    return Some(Go::Done(self.go("ship-form", "save-fail", How::Replace, Args::default()).trouble(crate::safe::Lack::Random.into())));
                };
                h.ship_add(&b.iter().map(|b| format!("{b:02x}")).collect::<String>(), f.address.clone(), f.default)
            }
        };
        if let Err((n, _)) = done {
            self.hold.form.taken = n == E_NAMED;
            let sub = if n == E_NAMED { "named" } else { "bad" };
            return Some(Go::Done(self.go("ship-form", sub, How::Replace, Args::default()).failed()));
        }
        self.set("ship-form", "saving");
        self.stored_then(|w, ok| {
            if !ok {
                w.hold.form.said = Some((say(Word::FirstFailed, w.lang).into(), say(Word::FaultNextWorkerPanicked, w.lang).into()));
                return Reply { toast: false, ..w.go("ship-form", "save-fail", How::Replace, Args::default()).trouble(unstored()) };
            }
            let back = w.hold.form.from_send;
            w.hold.form = Form::default();
            if back { Reply::back() } else { w.go("ship-book", "ok", How::Clear, Args::default()) }
        })
    }

    pub(crate) fn ship_fields(&self, screen: &str) -> Vec<(&'static str, Out)> {
        let (b, l) = (self.ship_book(), self.lang);
        let f = &self.hold.form;
        let a = &f.address;
        match screen {
            "ship-book" => {
                let rows = list(&b.rows, |k| obj(vec![("default", Out::B(k.default)), ("label", text(k.address.label.clone())), ("name", text(k.address.name.clone())), ("town", text(k.address.town(l.tongue())))]));
                vec![("ship", obj(vec![("auto", Out::B(b.auto)), ("refused", Out::Null), ("rows", rows), ("said", Out::Null)]))]
            }
            "ship-form" => vec![("form", self.form_out())],
            "ship-country" => vec![
                ("countries", list(places::listed(l.tongue(), ""), |c| {
                    obj(vec![("code", text(c)), ("dial", text(places::dial(c).unwrap_or_default())), ("name", text(places::name(c, l.tongue()).unwrap_or(c))), ("names", list(Tongue::ALL, |t| text(places::name(c, t).unwrap_or(c))))])
                })),
                ("now", text(a.country.clone())),
            ],
            "ship-region" => vec![("label", text(l.label(form(&a.country).label(Field::Region)))), ("now", text(a.region.clone())), ("regions", list(places::regions(&a.country), |r| text(*r)))],
            _ => self.send_fields(&b),
        }
    }

    fn form_out(&self) -> Out {
        let (f, l) = (&self.hold.form, self.lang);
        let a = &f.address;
        let shape = form(&a.country);
        let mut fields = vec![Field::Label, Field::Country, Field::Name, Field::Phone];
        fields.extend(shape.fields);
        fields.extend([Field::Customs, Field::Note]);
        let cells = list(&fields, |x| {
            let pick = *x == Field::Country || (*x == Field::Region && !places::regions(&a.country).is_empty());
            obj(vec![("eg", text(if *x == Field::Postcode { shape.zip_eg } else { "" })), ("field", text(x.word())), ("label", text(l.label(shape.label(*x)))), ("pick", Out::B(pick)), ("required", Out::B(shape.required(*x)))])
        });
        let mut bad: Vec<(&'static str, Out)> = if f.tried { a.clone().tidy().faults().iter().map(|(x, e)| (x.word(), text(why(e, l)))).collect() } else { Vec::new() };
        if f.taken {
            bad.retain(|(k, _)| *k != "label");
            bad.push(("label", text(say(Word::ErrESHIPTONAMED, l))));
        }
        bad.sort_by(|a, b| a.0.cmp(b.0));
        let mut all: Vec<(&'static str, Out)> = Field::ALL.map(|x| (x.word(), text(a.get(x)))).to_vec();
        all.sort_by(|a, b| a.0.cmp(b.0));
        obj(vec![
            ("bad", obj(bad)),
            ("busy", Out::B(self.at("ship-form") == "saving")),
            ("cells", cells),
            ("countryName", text(places::name(&a.country, l.tongue()).unwrap_or(&a.country))),
            ("default", Out::B(f.default)),
            ("dial", text(a.dial.clone())),
            ("fields", obj(all)),
            ("first", Out::B(f.first)),
            ("heldDefault", Out::B(f.was.as_deref().and_then(|w| self.ship_book().named(w).map(|k| k.default)).unwrap_or(f.first))),
            ("said", maybe(f.said.clone(), |(h, n)| obj(vec![("head", text(h)), ("next", text(n))]))),
            ("town", text(a.town(l.tongue()))),
            ("turn", Out::N(f.turn)),
            ("was", maybe(f.was.clone(), text)),
        ])
    }

    fn send_fields(&self, b: &Book) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let (h, o) = (self.house(), self.order_at());
        let last = h.as_ref().zip(o.as_ref()).and_then(|(h, o)| h.ship_last_at(&o.at));
        let ready = h.as_ref().zip(o.as_ref()).and_then(|(h, o)| h.case(&o.at.case)).is_some_and(|c| c.members.judge_accepted());
        let rows = list(&b.rows, |k| obj(vec![("label", text(k.address.label.clone())), ("name", text(k.address.name.clone())), ("text", text(h.as_ref().map(|h| h.ship_text(&k.address, last.is_some())).unwrap_or_default())), ("town", text(k.address.town(l.tongue())))]));
        let sheet = obj(vec![
            ("pick", Out::N(b.rows.iter().position(|k| k.default).unwrap_or(0) as u64)),
            ("ready", Out::B(ready)),
            ("replaces", maybe(last, |at| text(fill(Word::ShipReplaces, l, &[&crate::when::minute(at)])))),
            ("rows", rows),
            ("seller", text(o.map(|o| o.seller).unwrap_or_default())),
            ("sellerOpen", Out::B(true)),
        ]);
        let said = maybe(self.hold.form.sent.clone(), |(h, n)| obj(vec![("head", text(h)), ("next", text(n))]));
        vec![("sent", obj(vec![("said", said)])), ("shown", obj(vec![("busy", Out::B(self.at("ship-send") == "sending")), ("shipSheet", sheet)]))]
    }
}
