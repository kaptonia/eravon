use super::*;
use crate::house::action::Action as Step;
use crate::house::i18n::{t, Key};
use crate::house::post::ship::{Go, Stand, State};
use crate::house::shipto::{country, Form, Sheet};
use eravon_shipto::{places, Field};
use eravon_ui::icons::{self, Glyph};
use eravon_ui::motion::{self, Curve};
use eravon_ui::{card, menu, pick, table};
use egui::{pos2, vec2, Rect};

const GRID: usize = 6;
const GRID_GAP: f32 = 14.0;
const ROW_GAP: f32 = 20.0;
const TEXT_H: f32 = 264.0;
const ROWS_H: f32 = 280.0;
const COUNTRY_W: f32 = 320.0;

pub(super) fn cells_of(form: &Form) -> Vec<(Field, usize)> {
    let mut out = vec![(Field::Label, 3), (Field::Country, 3), (Field::Name, 3), (Field::Phone, 3)];
    let mut run: Vec<Field> = Vec::new();
    let flush = |run: &mut Vec<Field>, out: &mut Vec<(Field, usize)>| {
        let n = run.len().clamp(1, 3);
        out.extend(run.drain(..).map(|f| (f, GRID / n)));
    };
    for f in eravon_shipto::form(&form.address.country).fields {
        if matches!(f, Field::Line1 | Field::Line2) {
            flush(&mut run, &mut out);
            out.push((*f, GRID));
        } else {
            run.push(*f);
        }
    }
    if run.len() > 1 {
        flush(&mut run, &mut out);
    }
    run.extend([Field::Customs, Field::Note]);
    flush(&mut run, &mut out);
    out
}

fn chooser(ui: &mut egui::Ui, text: &str, faint: bool, bad: bool, w: f32) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(vec2(w, tk::INPUT_H), egui::Sense::hover());
    let resp = ui.interact(rect, ui.id().with("eravon-choose"), egui::Sense::click());
    let p = ui.painter();
    let fill = c(if resp.hovered() { C::ToneHover } else { C::Tone });
    let edge = if bad { egui::Stroke::new(1.5_f32, c(C::Bad)) } else if resp.has_focus() { egui::Stroke::new(1.5_f32, c(C::Accent)) } else { egui::Stroke::NONE };
    p.rect(rect, egui::CornerRadius::same(10), fill, edge, egui::StrokeKind::Inside);
    let font = egui::FontId::new(14.0, egui::FontFamily::Proportional);
    let shown = eravon_ui::width::elide_to(ui, text, font.clone(), w - 44.0);
    p.text(pos2(rect.left() + 12.0, rect.center().y), egui::Align2::LEFT_CENTER, shown, font, if faint { c(C::Ink3) } else { c(C::Ink) });
    icons::glyph_at(p, Glyph::Down, pos2(rect.right() - 18.0, rect.center().y), 14.0, c(C::Ink2));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn dialled(ui: &mut egui::Ui, dial: &str, text: &mut String, bad: bool, w: f32) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(vec2(w, tk::INPUT_H), egui::Sense::hover());
    let slot = ui.painter().add(egui::Shape::Noop);
    let font = egui::FontId::new(14.0, egui::FontFamily::Proportional);
    let shown = if dial.is_empty() { "+".to_string() } else { format!("+{dial}") };
    let end = ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), egui::Align2::LEFT_CENTER, shown, font.clone(), c(C::Ink2)).right() + 10.0;
    ui.painter().vline(end, (rect.top() + 9.0)..=(rect.bottom() - 9.0), egui::Stroke::new(1.0_f32, c(C::Line)));
    let edit = Rect::from_min_max(pos2(end + 10.0, rect.top()), pos2(rect.right() - 8.0, rect.bottom()));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(edit).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let id = ui.id().with("eravon-dialled");
    let resp = eravon_ui::compose::around(&mut child, id, text, |ui, text| {
        ui.add(egui::TextEdit::singleline(text).id(id).char_limit(eravon_shipto::TEXT_MAX).frame(egui::Frame::NONE).font(font.clone()).text_color(c(C::Ink)).desired_width(edit.width()))
    });
    let (fill, edge) = match (resp.has_focus(), bad) {
        (_, true) => (C::Tone, egui::Stroke::new(1.5_f32, c(C::Bad))),
        (true, _) => (C::Surface, egui::Stroke::new(1.5_f32, c(C::Accent))),
        _ => (if resp.hovered() { C::ToneHover } else { C::Tone }, egui::Stroke::NONE),
    };
    ui.painter().set(slot, egui::epaint::RectShape::new(rect, egui::CornerRadius::same(10), c(fill), edge, egui::StrokeKind::Inside));
    resp
}

fn field_in(ui: &mut egui::Ui, form: &mut Form, f: Field) {
    let label = crate::house::shipto::label(eravon_shipto::form(&form.address.country).label(f));
    let why = form.why(f);
    let optional = t(Key::DeliverOptional);
    let needed = eravon_shipto::form(&form.address.country).required(f);
    let told = why.as_deref().map(|w| (w, true));
    eravon_ui::fields::stack(ui, |ui, st| {
        st.field(ui, &label, (!needed && why.is_none()).then_some(optional.as_str()), told, |ui, w| match f {
            Field::Country => {
                let shown = country(&form.address.country);
                let (words, faint) = if form.address.country.is_empty() { (t(Key::ShipPick), true) } else { (shown, false) };
                country_pick(ui, form, &words, faint, why.is_some(), w);
            }
            Field::Region if !places::regions(&form.address.country).is_empty() => {
                let (words, faint) = if form.address.region.is_empty() { (t(Key::ShipPick), true) } else { (form.address.region.clone(), false) };
                region_pick(ui, form, &words, faint, why.is_some(), w);
            }
            Field::Phone => {
                let dial = form.address.dial.clone();
                if dialled(ui, &dial, &mut form.address.phone, why.is_some(), w).changed() {
                    let typed = form.address.phone.clone();
                    form.address.typed(&typed);
                }
            }
            _ => {
                let hint = if f == Field::Postcode { eravon_shipto::form(&form.address.country).zip_eg } else { "" };
                let had = form.address.get(f).to_string();
                let r = eravon_ui::fields::line(ui, form.address.slot(f), hint, w, eravon_ui::fields::Look { bad: why.is_some(), ..Default::default() });
                if r.changed() {
                    if form.address.get(f).chars().count() > eravon_shipto::TEXT_MAX {
                        *form.address.slot(f) = had;
                    }
                    if f == Field::Label {
                        form.said = None;
                    }
                }
            }
        })
    });
}

fn stay(ui: &egui::Ui, id: egui::Id, anchor: Rect) {
    if menu::is_open(ui.ctx(), id) && eravon_ui::layer::follow(ui, id, anchor) {
        menu::set(ui.ctx(), id, false);
    }
}

fn country_pick(ui: &mut egui::Ui, form: &mut Form, words: &str, faint: bool, bad: bool, w: f32) {
    let id = ui.id().with("eravon-ship-country");
    let r = chooser(ui, words, faint, bad, w);
    if r.clicked() {
        menu::toggle(ui.ctx(), id);
    }
    if menu::is_open(ui.ctx(), id) {
        let tongue = crate::house::shipto::tongue();
        let codes = places::listed(tongue, "");
        let names: Vec<(String, String)> = codes.iter().map(|x| (country(x), places::dial(x).map(|d| format!("+{d}")).unwrap_or_default())).collect();
        let items: Vec<menu::Item> = codes.iter().zip(&names).map(|(x, (n, d))| menu::Item::Row(menu::Row { label: n, trail: d, check: Some(*x == form.address.country), ..Default::default() })).collect();
        let (hint, empty) = (t(Key::ShipSearchCountry), t(Key::OrdersNoHit));
        let spec = pick::Spec { hint: &hint, empty: &empty, w: COUNTRY_W, dates: None };
        let hits: std::cell::RefCell<Option<(String, Vec<&'static str>)>> = std::cell::RefCell::new(None);
        let keep = |i: usize, q: &str, _: &str, _: &str| {
            let mut h = hits.borrow_mut();
            if h.as_ref().is_none_or(|(was, _)| was != q) {
                *h = Some((q.to_string(), places::listed(tongue, q)));
            }
            h.as_ref().is_some_and(|(_, v)| v.contains(&codes[i]))
        };
        if let Some(i) = pick::show_from(ui.ctx(), Some(ui.layer_id()), id, r.rect, ui.clip_rect(), true, &spec, &items, &keep) {
            form.address.move_to(codes[i]);
            r.request_focus();
        }
    }
    stay(ui, id, r.rect);
}

fn region_pick(ui: &mut egui::Ui, form: &mut Form, words: &str, faint: bool, bad: bool, w: f32) {
    let id = ui.id().with(("eravon-ship-region", form.address.country.as_str()));
    let r = chooser(ui, words, faint, bad, w);
    if r.clicked() {
        menu::toggle(ui.ctx(), id);
    }
    if menu::is_open(ui.ctx(), id) {
        let all = places::regions(&form.address.country);
        let items: Vec<menu::Item> = all.iter().map(|x| menu::Item::Row(menu::Row { label: x, check: Some(*x == form.address.region), ..Default::default() })).collect();
        let (hint, empty) = (t(Key::OrdersSearch), t(Key::OrdersNoHit));
        let spec = pick::Spec { hint: &hint, empty: &empty, w: COUNTRY_W, dates: None };
        let keep = |i: usize, q: &str, _: &str, _: &str| all[i].to_lowercase().contains(&q.trim().to_lowercase());
        if let Some(i) = pick::show_from(ui.ctx(), Some(ui.layer_id()), id, r.rect, ui.clip_rect(), true, &spec, &items, &keep) {
            form.address.region = all[i].to_string();
            r.request_focus();
        }
    }
    stay(ui, id, r.rect);
}

type Seen = (u64, Vec<Field>);

pub(super) fn form_grid(ui: &mut egui::Ui, form: &mut Form) {
    let grid = egui::Id::new("eravon-ship-grid");
    let (ctx, pass) = (ui.ctx().clone(), ui.ctx().cumulative_pass_nr());
    let before: Option<Seen> = ctx.data(|d| d.get_temp::<Seen>(grid)).filter(|(p, _)| p + 1 >= pass);
    let cells = cells_of(form);
    let full = ui.available_width();
    let col = (full - GRID_GAP * (GRID as f32 - 1.0)) / GRID as f32;
    let start = ui.cursor().min;
    let (mut x, mut y, mut used, mut tall) = (0.0_f32, 0.0_f32, 0usize, 0.0_f32);
    for (f, span) in &cells {
        if used + span > GRID {
            (x, y, used, tall) = (0.0, y + tall + ROW_GAP, 0, 0.0);
        }
        let w = col * *span as f32 + GRID_GAP * (*span as f32 - 1.0);
        let id = grid.with(f.word());
        let stayed = before.as_ref().is_some_and(|(_, v)| v.contains(f));
        if !stayed {
            motion::snap(&ctx, id.with("x"), x);
            motion::snap(&ctx, id.with("y"), y);
            motion::snap(&ctx, id.with("w"), w);
        }
        let gx = motion::glide(&ctx, id.with("x"), x, tk::MID, Curve::Ease);
        let gy = motion::glide(&ctx, id.with("y"), y, tk::MID, Curve::Ease);
        let gw = motion::glide(&ctx, id.with("w"), w, tk::MID, Curve::Ease);
        let came = before.is_some() && !stayed;
        if came || before.is_none() {
            motion::snap(&ctx, id.with("a"), if came { 0.0 } else { 1.0 });
        }
        let alpha = motion::glide(&ctx, id.with("a"), 1.0, tk::MID, Curve::Ease);
        let rect = Rect::from_min_size(pos2(start.x + gx, start.y + gy), vec2(gw, f32::INFINITY));
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("eravon-ship-cell", f.word())).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_width(gw);
        child.multiply_opacity(alpha);
        field_in(&mut child, form, *f);
        tall = tall.max(child.min_rect().height());
        x += w + GRID_GAP;
        used += span;
    }
    ui.allocate_exact_size(vec2(full, y + tall), egui::Sense::hover());
    ctx.data_mut(|d| d.insert_temp(grid, (pass, cells.iter().map(|(f, _)| *f).collect::<Vec<Field>>())));
}

fn letter(ui: &mut egui::Ui, text: &str) {
    let mut job = egui::text::LayoutJob::default();
    let font = egui::FontId::new(14.0, egui::FontFamily::Proportional);
    for (i, line) in text.lines().enumerate() {
        let (name, value) = if i == 0 { ("", line) } else { line.split_once(": ").map_or(("", line), |(n, _)| line.split_at(n.len() + 2)) };
        for (s, ink) in [(name, C::Ink2), (value, C::Ink)] {
            job.append(s, 0.0, egui::TextFormat { font_id: font.clone(), color: c(ink), line_height: Some(22.0), ..Default::default() });
        }
        job.append("\n", 0.0, egui::TextFormat { font_id: font.clone(), line_height: Some(22.0), ..Default::default() });
    }
    job.wrap.max_width = ui.available_width();
    ui.add(egui::Label::new(job).wrap().selectable(true));
}

pub(super) fn send_body(ui: &mut egui::Ui, s: &mut Sheet, seller: (&str, bool)) -> bool {
    let mut add = false;
    let rows_h = ((s.rows.len() + 1) as f32 * 56.0).min(ROWS_H);
    eravon_ui::scroll::nested(ui, egui::ScrollArea::vertical().id_salt("eravon-ship-rows").max_height(rows_h).auto_shrink([false, true]), |ui| {
        card::form(ui, |ui, f| {
            for i in 0..s.rows.len() {
                let r = &s.rows[i];
                let words = |ui: &mut egui::Ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add_space(8.0);
                        paint::text(ui, &r.label, Type::Body, c(C::Ink));
                        paint::text(ui, &format!("{} · {}", r.name, r.town), Type::Small, c(C::Ink2));
                    });
                };
                if f.choice(ui, true, i == s.pick, words, |_| ()).0.clicked() {
                    s.pick = i;
                }
            }
            add = f.add_row(ui, &t(Key::ShipAdd)).clicked();
        })
    });
    if let Some(p) = s.picked() {
        ui.add_space(tk::S4);
        paint::text(ui, &t(Key::DataContent), Type::Note, c(C::Ink2));
        ui.add_space(tk::S2);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), TEXT_H), egui::Sense::hover());
        ui.painter().rect_filled(rect, egui::CornerRadius::same(10), c(C::Tone));
        let inner = rect.shrink2(vec2(14.0, 10.0));
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt("eravon-ship-text").max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        eravon_ui::scroll::nested(&mut child, egui::ScrollArea::vertical().id_salt("eravon-ship-text-rows").max_height(inner.height()).auto_shrink([false, false]), |ui| letter(ui, &p.text));
        ui.add_space(tk::S4);
        paint::text(ui, &t(Key::MsgAgentTo), Type::Note, c(C::Ink2));
        ui.add_space(tk::S2);
        card::form(ui, |ui, f| {
            let (name, open) = seller;
            let title = if name.is_empty() { t(Key::IdSeatAuthor) } else { format!("{} · {name}", t(Key::IdSeatAuthor)) };
            if open { f.info(ui, &title, card::Show::Text("")) } else { f.info(ui, &title, card::Show::Mark(eravon_ui::mark::Mark::Warn, &t(Key::MsgStateNone))) };
            f.info(ui, &t(Key::PlCands), card::Show::Empty(&t(Key::ShipNoRead)));
        });
    }
    add
}

impl Win {
    pub(super) fn ship_here(&self) -> bool {
        self.shell.desk.seat() == Seat::Buyer
    }

    pub(super) fn book_tabs(&mut self, ui: &mut egui::Ui) {
        let (a, b) = (t(Key::ShipTabChain), crate::house::shipto::tab_word());
        let cells = [eravon_ui::seg::Cell { text: &a, count: None }, eravon_ui::seg::Cell { text: &b, count: None }];
        if let Some(i) = eravon_ui::seg::seg(ui, "book-tabs", &cells, usize::from(self.shell.desk.ship.tab)) {
            self.shell.desk.ship.tab = i == 1;
        }
        ui.add_space(eravon_ui::metrics::CARD_GAP);
    }

    pub(super) fn ship_page(&mut self, ui: &mut egui::Ui) {
        let Some(got) = self.own_book().and_then(|b| b.ship) else {
            Self::home_skeleton(ui, 0);
            return;
        };
        let b = match got {
            Ok(b) => b,
            Err((n, d)) => {
                states::err_box(ui, "shipto", &crate::house::refusal::line(crate::lang::lang(), &n, &d), "", &t(Key::U3RawError), &crate::house::shown::said::raw_of(&n, &d));
                return;
            }
        };
        let flipped = card::form(ui, |ui, f| f.switch(ui, &t(Key::ShipAuto), &t(Key::ShipAutoSub), b.auto, true));
        if flipped {
            self.step(Step::ShipAuto, &[("on", if b.auto { "false" } else { "true" })]);
        }
        ui.add_space(eravon_ui::metrics::CARD_GAP);
        let heads = [t(Key::BookColName), t(Key::ShipFieldName), t(Key::Address)];
        let pill = table::Col::Auto { min: 0.0, max: 120.0 };
        let cols = [table::col(&heads[0], eravon_ui::house::REST), table::col("", pill), table::col(&heads[1], eravon_ui::house::REST), table::col(&heads[2], eravon_ui::house::REST), table::CHEV];
        let make = |i: usize| {
            let k = &b.rows[i];
            let mark = if k.default { table::Cell::Pill(t(Key::ShipDefault), eravon_ui::palette::Tone::Grey) } else { table::Cell::Empty };
            table::Row { cells: vec![table::Cell::Text(k.address.label.clone()), mark, table::Cell::Text(k.address.name.clone()), table::Cell::Text(crate::house::shipto::town(k)), table::Cell::Chev], click: true, gone: false, on: false }
        };
        let empty = t(Key::HomeNone);
        if let Some(i) = table::table_with(ui, "shipto", table::Spec::new(&cols, self.shell.desk.rows_gen).head(!b.rows.is_empty()).empty(&empty), b.rows.len(), make).clicked {
            let label = b.rows[i].address.label.clone();
            crate::house::exec::shipto::form_start(&mut self.shell, Some(&label), None);
        }
    }

    pub(super) fn ship_add_key(&mut self, ui: &mut egui::Ui) {
        if key::key(ui, &t(Key::ShipAdd), Role::Primary, true).clicked() {
            crate::house::exec::shipto::form_start(&mut self.shell, None, None);
        }
    }

    pub(super) fn ship_form_page(&mut self, ui: &mut egui::Ui) {
        let Some(mut form) = self.shell.desk.ship.form.clone() else { return };
        card::card_pad(ui, vec2(24.0, 22.0), |ui| form_grid(ui, &mut form));
        ui.add_space(eravon_ui::metrics::CARD_GAP);
        let flipped = card::form(ui, |ui, f| f.switch(ui, &t(Key::ShipSetDefault), "", form.default, !form.held_default));
        if flipped {
            form.default = !form.default;
        }
        let (mut save, mut drop) = (false, false);
        let was = form.was.clone();
        let leave = Self::page_foot(ui, (&t(Key::CfBack), Role::Secondary, true), |ui| {
            save = key::key(ui, &t(Key::ReadNetSave), Role::Primary, true).clicked();
            if was.is_some() {
                drop = key::key(ui, &t(Key::SetRemove), Role::Danger, true).clicked();
            }
            ui.add_space(tk::S3);
            eravon_ui::house::foot_line(ui, &t(Key::ShipOnlyHere), false);
        });
        if leave {
            self.ship_form_leave(form.for_order);
            return;
        }
        if save {
            form.tried = true;
            form.said = None;
        }
        let good = form.address.clone().tidy().faults().is_empty();
        self.shell.desk.ship.form = Some(form.clone());
        if save && good {
            let args = form.args();
            let refs: Vec<(&str, &str)> = args.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            self.step(if form.was.is_some() { Step::ShipEdit } else { Step::ShipAdd }, &refs);
        }
        if drop {
            self.shell.desk.ship.delete = form.was;
        }
    }

    fn ship_form_leave(&mut self, for_order: Option<String>) {
        self.shell.desk.ship.form = None;
        self.shell.desk.ship.delete = None;
        if let Some(i) = for_order {
            self.step(Step::ShipOpen, &[("instance", &i)]);
        }
    }

    pub(super) fn ship_sheets(&mut self, ctx: &egui::Context) {
        if let Some(label) = self.shell.desk.ship.delete.clone() {
            let rows = self.shell.desk.ship.form.as_ref().map(|f| (f.address.name.clone(), f.address.town(crate::house::shipto::tongue()))).unwrap_or_default();
            let (_, go, back) = Self::sheet_with(ctx, "ship-delete", eravon_ui::metrics::MODAL_W, |ui, keys| {
                Self::sheet_head(ui, &t(Key::ShipDeleteTitle), &t(Key::GoodsDeleteSub));
                kv::kv(ui, &[(&t(Key::BookColName), kv::Val::Text(label.clone())), (&t(Key::ShipFieldName), kv::Val::Text(rows.0.clone())), (&t(Key::Address), kv::Val::Text(rows.1.clone()))]);
                Self::sheet_keys(keys, &t(Key::CfBack), Some((&t(Key::SetRemove), Role::Danger, true)));
            });
            if go {
                self.step(Step::ShipRemove, &[("label", &label)]);
            }
            if back {
                self.shell.desk.ship.delete = None;
            }
            return;
        }
        if self.shell.desk.ship.form.is_some() {
            return;
        }
        let Some(mut s) = self.shell.desk.ship.sheet.clone() else { return };
        let (name, open, ready) = crate::house::shipto::seller_on(&self.shell, &s.instance);
        let sub = s.replaces_at.map(crate::house::shipto::replaces).unwrap_or_default();
        let (mut add, empty) = (false, s.rows.is_empty());
        let (_, hit, back) = Self::sheet_pick_as(ctx, eravon_ui::sheet::Spec::new("ship-send", eravon_ui::metrics::MODAL_WIDE_W), |ui, keys| {
            Self::sheet_head(ui, &t(Key::ShipSend), &sub);
            if empty {
                states::hint(ui, &t(Key::HomeNone));
                Self::sheet_keys(keys, &t(Key::CfBack), Some((&t(Key::ShipAdd), Role::Primary, true)));
            } else {
                add = send_body(ui, &mut s, (&name, open));
                Self::sheet_keys(keys, &t(Key::CfBack), Some((&t(Key::MsgSend), Role::Primary, ready)));
            }
        });
        self.shell.desk.ship.sheet = Some(s.clone());
        if back {
            self.step(Step::ShipClose, &[]);
            return;
        }
        if add || (empty && hit == Some(0)) {
            crate::house::exec::shipto::form_start(&mut self.shell, None, Some(s.instance.clone()));
            return;
        }
        if let (Some(0), Some(r)) = (hit, s.picked()) {
            let label = r.label.clone();
            self.step(Step::ShipSend, &[("instance", &s.instance), ("label", &label), ("send", "true")]);
            self.step(Step::ShipClose, &[]);
        }
    }

    pub(super) fn ship_go(&mut self, ctx: &egui::Context, instance: &str, s: &Stand) {
        match s.go {
            Go::No => {}
            Go::Book => {
                self.shell.desk.ship.want = true;
                self.go(Place::View(crate::nav::View::Addrbook, 0), eravon_ui::motion::now(ctx));
            }
            Go::Send => {
                self.step(Step::ShipOpen, &[("instance", instance)]);
            }
            Go::Messages => {
                self.step(Step::BoTab, &[("v", "messages")]);
            }
        }
    }

    pub(super) fn ship_row(ui: &mut egui::Ui, f: &mut card::Form, s: &Stand) -> bool {
        use eravon_ui::mark::Mark;
        let title = t(Key::ShipOne);
        let words = crate::house::shipto::stand_words(s);
        let show = match s.state {
            State::Later => {
                f.info(ui, &title, card::Show::Empty(&words));
                return false;
            }
            State::Auto => card::Show::Text(&words),
            State::Hold => card::Show::Mark(Mark::Warn, &words),
            State::NotSent if s.asked => card::Show::Mark(Mark::Warn, &words),
            State::NotSent => card::Show::Empty(&words),
            State::Sending => card::Show::Mark(Mark::Busy, &words),
            State::Sent => card::Show::Mark(Mark::Ok, &words),
            State::Elsewhere => card::Show::Text(&words),
            State::Failed => card::Show::Mark(Mark::Bad, &words),
        };
        f.go_show(ui, &title, show).clicked()
    }
}
