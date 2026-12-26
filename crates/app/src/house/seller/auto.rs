use eravon_cli::deskops::autodeliver as ad;
use eravon_goods::goods::auto::{self, Mode, Settings, State};
use eravon_goods::goods::{self as g1};

use super::goods::Goods;
use super::{seam, Said};
use crate::house::i18n::{filln, Key as K};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given {
    pub instance: String,
    pub number: String,
    pub at: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pane {
    pub set: Settings,
    pub given: Vec<Given>,
    pub text: String,
    pub paste: String,
    pub typed: f64,
}

pub fn wanted(data: &str, addr: &str, id: &str) -> bool {
    let digital = g1::record(data, addr, id).ok().and_then(|r| g1::origin::Origin::of(&r)).is_some_and(|o| o.digital);
    digital && ad::view(data, addr, id).is_ok_and(|s| !s.ready())
}

fn given(data: &str, addr: &str, set: &Settings) -> Vec<Given> {
    let orders: Vec<(String, u64)> = match set.mode {
        Mode::Off => Vec::new(),
        Mode::Same => auto::plans(data, addr).unwrap_or_default().into_iter().filter(|p| p.group == set.group && p.state == State::Claimed).map(|p| (p.order, p.at)).collect(),
        Mode::Each => set.units.iter().filter(|u| !u.order.is_empty()).map(|u| (u.order.clone(), u.at)).collect(),
    };
    if orders.is_empty() {
        return Vec::new();
    }
    let known = eravon_watch::order::all(data, addr).unwrap_or_default();
    let mut out: Vec<Given> = orders
        .into_iter()
        .filter_map(|(id, at)| {
            let o = known.iter().find(|o| o.id == id)?;
            Some(Given { instance: o.instance.clone(), number: eravon_literals::constants::order_number(eravon_watch::poll::order_chain(data, addr, o), &o.instance), at })
        })
        .collect();
    out.sort_by(|a, b| b.at.cmp(&a.at));
    out
}

impl Pane {
    pub fn read(data: &str, addr: &str, id: &str) -> Option<Pane> {
        ad::view(data, addr, id).ok().map(|set| Pane { given: given(data, addr, &set), text: set.content.text.clone(), set, ..Pane::default() })
    }

    pub fn land(live: &mut Option<Pane>, from: &Option<Pane>, got: Option<Pane>) {
        let Some(got) = got else { return };
        let Some(l) = live.as_mut() else {
            *live = Some(got);
            return;
        };
        if from.as_ref().is_some_and(|f| *f == got) {
            return;
        }
        if l.text == l.set.content.text {
            l.text = got.text;
        }
        if from.as_ref().is_some_and(|f| f.paste == l.paste) {
            l.paste = got.paste;
        }
        (l.set, l.given) = (got.set, got.given);
    }

    pub fn unsaved(&self) -> bool {
        self.set.mode == Mode::Same && self.text != self.set.content.text
    }
}

impl Goods {
    pub fn auto_do(&mut self, data: &str, addr: &str, now: u64, k: &str, v: &str) {
        let Some(e) = self.edit.as_mut() else { return };
        let Some(id) = e.id.clone() else { return };
        let desk = ad::Desk { data, writer: seam::WRITER, me: addr, now };
        let mut told = None;
        let count = |x: &Settings| x.units.len();
        let was = e.auto.as_ref().map_or(0, |p| count(&p.set));
        let mut added = |r: Result<(Settings, usize), ad::Said>| {
            r.map(|(x, same)| {
                told = Some(filln(K::AutoSameN, &[&count(&x).saturating_sub(was).to_string(), &same.to_string()]));
                x
            })
        };
        let got = match k {
            "mode" => desk.mode(&id, Mode::of(v).unwrap_or_default()),
            "text" => desk.text(&id, v),
            "file" => ad::file(v).and_then(|f| desk.files(&id, vec![f], true)),
            "file-drop" => desk.drop_file(&id, v),
            "units" => added(desk.units(&id, ad::lines(v), true)),
            "units-file" => added(ad::file(v).and_then(|(_, b)| String::from_utf8(b).map_err(|_| (ad::E_AUTO_FILE.to_string(), v.to_string()))).and_then(|t| desk.units(&id, ad::lines(&t), true))),
            _ => added(ad::folder(v).and_then(|items| desk.units(&id, items, true))),
        };
        match got {
            Ok(set) => {
                let mut p = e.auto.take().unwrap_or_default();
                if k == "units" {
                    p.paste.clear();
                }
                if k != "text" && p.text == p.set.content.text {
                    p.text = set.content.text.clone();
                }
                p.given = given(data, addr, &set);
                p.set = set;
                e.auto = Some(p);
                e.orders_left = eravon_watch::limit::editing(data, addr, e.id.as_deref(), &e.draft);
                self.said = told.map(|s| Said::ok(&s));
            }
            Err((n, d)) => self.said = Some(Said::bad(&n, d)),
        }
    }
}
