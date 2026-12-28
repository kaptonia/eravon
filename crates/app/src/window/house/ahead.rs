use super::*;
use crate::house::ahead::{view, Fuel};
use crate::house::i18n::{get, Key as K};

pub(super) enum Ask {
    On(bool),
    Eth(String),
    Way(crate::house::flows::KeyView),
}

pub(super) fn fuel(ui: &mut egui::Ui, sh: &crate::shell::Shell, f: &Fuel, buyer: bool, live: bool) -> Option<Ask> {
    fuel_form(ui, sh, f, buyer, live, true)
}

fn fuel_form(ui: &mut egui::Ui, sh: &crate::shell::Shell, f: &Fuel, buyer: bool, live: bool, optional: bool) -> Option<Ask> {
    let lang = crate::lang::lang();
    let t = |k: K| get(lang, k).0;
    let v = view(f, buyer, lang);
    let mut ask = None;
    if !v.supported {
        if let Some(why) = &v.why {
            states::note_box(ui, why);
        }
        let way = crate::house::flows::eth_way_view(sh, lang, f.chain)?;
        if let Some(say) = &way.say {
            states::hint(ui, say);
        }
        return card_keys(ui, |ui| key::key(ui, &way.key.word, Role::Secondary, live).clicked()).then_some(Ask::Way(way.key));
    }
    let id = egui::Id::new(("ahead-cell", f.chain, buyer));
    let (mut text, of) = ui.data(|d| d.get_temp::<(String, String)>(id)).filter(|(_, of)| *of == v.cell).unwrap_or_else(|| (v.cell.clone(), v.cell.clone()));
    card::form(ui, |ui, form| {
        form.key(&format!("ahead-{}", f.chain));
        let via = if buyer { t(K::GlVia) } else { String::new() };
        if optional {
            form.row_with(ui, None, &t(K::AheadSwitch), &via, card::Value::None, |ui| {
                if eravon_ui::toggle::switch(ui, v.on, live).clicked() {
                    ask = Some(Ask::On(!v.on));
                }
            });
        }
        if v.on {
            let r = form.field(ui, &t(K::AheadCell), None, None, |ui, w| ui.add_enabled_ui(live, |ui| eravon_ui::input::field(ui, &mut text, "0", w, eravon_ui::input::Look { mono: true, bad: v.why.is_some(), ..Default::default() })).inner);
            if r.lost_focus() && text.trim() != of {
                ask = Some(Ask::Eth(text.trim().to_string()));
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, (text, of)));
    if v.on {
        let refs: Vec<(&str, kv::Val)> = v.rows.iter().map(|r| (r.label.as_str(), kv::Val::Text(r.value.clone()))).collect();
        kv::kv(ui, &refs);
        if let Some(w) = &v.why {
            states::hint_ex(ui, w, true);
        }
        for n in &v.notes {
            states::hint(ui, n);
        }
    }
    ask
}

pub(super) fn under(ui: &mut egui::Ui, sh: &crate::shell::Shell, chain: u64, live: bool, out: &mut Option<(u64, Ask)>) {
    let Some(f) = sh.desk.sh.seller.goods.as_ref().and_then(|g| g.fuel.iter().find(|f| f.chain == chain)) else { return };
    if let Some(a) = fuel(ui, sh, f, false, live) {
        *out = Some((chain, a));
    }
}

pub(super) fn common(ui: &mut egui::Ui, sh: &crate::shell::Shell) {
    if sh.desk.sh.seller.goods.as_ref().is_some_and(|g| g.fuel.iter().any(|f| f.on && f.supported())) {
        notes(ui, false);
    }
}

pub(super) fn notes(ui: &mut egui::Ui, buyer: bool) {
    for n in crate::house::ahead::common_notes(buyer, crate::lang::lang()) {
        states::hint(ui, &n);
    }
}

pub(super) fn progress(ui: &mut egui::Ui, sh: &crate::shell::Shell, posts: usize) {
    use std::sync::atomic::Ordering::SeqCst;
    let lang = crate::lang::lang();
    let Some(k) = crate::house::ahead::stage_word(sh.desk.ahead_stage.load(SeqCst), false) else { return };
    let n = sh.desk.ahead_done.load(SeqCst);
    let mut line = get(lang, k).0;
    if posts > 0 && k == K::AheadPosting {
        line = format!("{line} · {}", crate::house::i18n::filln(K::BundlePublishedN, &[&n.to_string(), &posts.to_string()]));
    }
    states::okline(ui, mark::Mark::Busy, &line);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
}

impl Win {
    pub(super) fn fuel_busy(&self) -> bool {
        self.shell.key_busy(crate::task::Kind::Goods, Step::PeGas)
    }

    pub(super) fn may_send(&self) -> bool {
        self.shell.desk.sh.seller.goods.as_ref().is_some_and(crate::house::seller::Goods::may_send) && !self.fuel_busy()
    }

    pub(super) fn step_gas_modal(&mut self, ctx: &egui::Context) {
        let Some(x) = crate::house::topup::shown(&self.shell).filter(|_| !self.shell.covered()) else { return };
        let buyer = self.shell.desk.seat() == crate::house::shell::Seat::Buyer;
        let t = |k: K| get(crate::lang::lang(), k).0;
        let sh = &self.shell;
        let (asked, go, back) = Self::sheet_with(ctx, "step-gas", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(K::AheadStepTitle), &x.say);
            let asked = x.fuel.as_ref().and_then(|f| {
                let a = fuel_form(ui, sh, f, buyer, !x.reading && !x.going, false);
                notes(ui, buyer);
                a
            });
            if let Some(w) = x.word.clone().or_else(|| x.fuel.is_none().then(|| t(K::MsgEvFeeReading))) {
                states::okline(ui, mark::Mark::Busy, &w);
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            }
            Self::sheet_keys(keys, &t(K::CfBack), Some((&t(K::AheadStepGo), Role::Primary, x.ready)));
            asked
        });
        if let (Some(a), Some(f)) = (asked, &x.fuel) {
            self.fuel_ask(Step::TgGas, f.chain, a);
        }
        if go {
            self.step(Step::TgGo, &[]);
        } else if back {
            self.step(Step::TgClose, &[]);
        }
    }

    pub(super) fn fuel_ask(&mut self, step: Step, chain: u64, ask: Ask) {
        let c = chain.to_string();
        match ask {
            Ask::On(on) => self.step(step, &[("chain", &c), ("on", if on { "true" } else { "false" })]),
            Ask::Eth(v) => self.step(step, &[("chain", &c), ("eth", &v)]),
            Ask::Way(k) => {
                let refs: Vec<(&str, &str)> = k.args.iter().map(|(n, x)| (*n, x.as_str())).collect();
                self.step(k.step, &refs);
            }
        }
    }
}
