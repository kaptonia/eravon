use super::*;
use crate::house::i18n::Key as K;
use crate::house::seller::auto::Pane;
use crate::platform::Pick;
use eravon_goods::goods::auto::{Mode, FILES_MAX, TEXT_MAX};

const IDLE: f64 = 0.6;

pub(super) enum Ask {
    Do(&'static str, String),
    Open(String),
}

fn paths(ui: &mut egui::Ui, salt: &'static str, label: &str, kind: Pick, on: bool) -> Option<String> {
    let asked = key::key(ui, label, Role::Secondary, on).clicked();
    path_answer(ui.ctx(), egui::Id::new(("goods-auto", salt)), asked, kind)
}

pub(super) fn section(ui: &mut egui::Ui, pane: Option<&mut Pane>, generation: u64) -> Option<Ask> {
    let lang = crate::lang::lang();
    let t = |k: K| crate::house::i18n::get(lang, k).0;
    let mut ask = None;
    let Some(p) = pane else {
        card::section(ui, &t(K::AutoTitle), "", |ui| {
            card::form(ui, |ui, f| f.info(ui, &t(K::AutoTitle), card::Show::Empty(&t(K::AutoSaveFirst))));
        });
        return None;
    };
    let foot = match p.set.mode {
        Mode::Off => String::new(),
        _ if !p.set.ready() => t(K::AutoNothing),
        _ => t(K::AutoSub),
    };
    card::section(ui, &t(K::AutoTitle), &foot, |ui| {
        card::card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = eravon_ui::metrics::S3;
            let modes = [Mode::Off, Mode::Same, Mode::Each];
            let off = capital(&t(K::Off));
            let words = [off, t(K::AutoSame), t(K::AutoEach)];
            let cells: Vec<eravon_ui::seg::Cell> = words.iter().map(|w| w.as_str().into()).collect();
            let at = modes.iter().position(|m| *m == p.set.mode).unwrap_or(0);
            if let Some(i) = eravon_ui::seg::seg(ui, "goods-auto-mode", &cells, at).filter(|i| *i != at) {
                ask = Some(Ask::Do("mode", modes[i].word().to_string()));
            }
            match p.set.mode {
                Mode::Off => {}
                Mode::Same => same(ui, p, &t, &mut ask),
                Mode::Each => each(ui, p, &t, &mut ask),
            }
        });
        if p.set.mode == Mode::Same && !p.set.content.files.is_empty() {
            ui.add_space(eravon_ui::metrics::S3);
            files(ui, p, &t, &mut ask);
        }
    });
    if p.set.mode != Mode::Off && !p.given.is_empty() {
        let title = format!("{} {}", t(K::AutoGiven), p.given.len());
        let heads = [t(K::OrdersColNo), t(K::WlColTime)];
        let cols = [table::col(&heads[0], eravon_ui::house::REST), table::col_r(&heads[1], table::Col::Px(eravon_ui::house::COL_WHEN)), table::CHEV];
        card::section(ui, &title, "", |ui| {
            let make = |i: usize| {
                let g = &p.given[i];
                table::Row { cells: vec![table::Cell::Mono(g.number.clone()), table::Cell::Mono(eravon_orders::when::minute(g.at)), table::Cell::Chev], click: true, gone: false, on: false }
            };
            if let Some(i) = table::table_with(ui, "goods-auto-given", table::Spec::new(&cols, generation).head(true), p.given.len(), make).clicked {
                ask = Some(Ask::Open(p.given[i].instance.clone()));
            }
        });
    }
    ask
}

fn capital(w: &str) -> String {
    let mut c = w.chars();
    c.next().map(|x| x.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn same(ui: &mut egui::Ui, p: &mut Pane, t: &dyn Fn(K) -> String, ask: &mut Option<Ask>) {
    let r = input::area_words(ui, &mut p.text, 6, &t(K::AutoText));
    let now = ui.input(|i| i.time);
    if r.changed() {
        p.typed = now;
    }
    let long = p.text.chars().count() > TEXT_MAX;
    if long {
        paint::text(ui, &t(K::AutoErrText), Type::Tiny, c(C::BadInk));
    } else if p.unsaved() {
        if !r.has_focus() || now - p.typed >= IDLE || ui.input(|i| i.pointer.any_pressed() || i.key_pressed(egui::Key::Escape)) {
            *ask = Some(Ask::Do("text", p.text.clone()));
        } else {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(IDLE));
        }
    }
    if let Some(path) = paths(ui, "file", &t(K::MsgAttach), Pick::File, p.set.content.files.len() < FILES_MAX) {
        *ask = Some(Ask::Do("file", path));
    }
}

fn files(ui: &mut egui::Ui, p: &Pane, t: &dyn Fn(K) -> String, ask: &mut Option<Ask>) {
    let remove = t(K::SetRemove);
    card::form(ui, |ui, f| {
        for x in &p.set.content.files {
            if f.act(ui, &eravon_ui::width::file_name(&x.name), &size_say(x.bytes), key::Key::new(&remove, Role::Secondary)).clicked() {
                *ask = Some(Ask::Do("file-drop", x.name.clone()));
            }
        }
    });
}

fn each(ui: &mut egui::Ui, p: &mut Pane, t: &dyn Fn(K) -> String, ask: &mut Option<Ask>) {
    let left = p.set.left();
    paint::text(ui, &crate::fill!(K::AutoLeftN; left.to_string()), Type::Card, c(if left == 0 && !p.set.units.is_empty() { C::WarnInk } else { C::Ink }));
    input::area_words(ui, &mut p.paste, 5, &t(K::AutoUnitsHint));
    keys_row(ui, |ui| {
        if key::key(ui, &t(K::ReadNetAdd), Role::Primary, !p.paste.trim().is_empty()).clicked() {
            *ask = Some(Ask::Do("units", p.paste.clone()));
        }
        if let Some(path) = paths(ui, "units-file", &t(K::AutoPickLines), Pick::File, true) {
            *ask = Some(Ask::Do("units-file", path));
        }
        if let Some(path) = paths(ui, "units-dir", &t(K::PickFolder), Pick::Folder, true) {
            *ask = Some(Ask::Do("units-dir", path));
        }
    });
}
