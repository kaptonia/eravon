use eravon_ui::egui;
use eravon_ui::icons::{self, Glyph};
use eravon_ui::page_marks::PageMark;
use eravon_ui::palette::{c, mix, C};
use eravon_ui::tokens::{Radius, Type};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Rect, Sense, Stroke};

fn stroke(width: f32, color: Color32) -> Stroke {
    Stroke { width, color }
}

pub const HEAD_H: f32 = 52.0;
pub const MIN_H: f32 = 360.0;
pub const SEEN_SECS: f64 = 1.4;
pub const CHIP_H: f32 = 30.0;
pub const AV_S: f32 = 22.0;
pub const AV_L: f32 = 28.0;
pub const LINES_H: f32 = 30.0;
pub const TOOL: f32 = 30.0;
pub const BUBBLE_R: f32 = 18.0;
pub const BUBBLE_TIP: f32 = 6.0;
pub const FILE_W: f32 = 300.0;
pub const FILE_TILE: f32 = 40.0;
pub const KEY_ROUND: f32 = 34.0;
pub const FIELD_MIN: f32 = 38.0;
pub const BAR_H: f32 = 60.0;
pub const PICK: f32 = 18.0;
pub const BADGE_H: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Buyer,
    Seller,
    Judge,
}

impl Seat {
    pub fn of(word: &str) -> Seat {
        match word {
            "seller" => Seat::Seller,
            "judge" => Seat::Judge,
            _ => Seat::Buyer,
        }
    }

    fn glyph(self) -> Glyph {
        match self {
            Seat::Buyer => Glyph::Person,
            Seat::Seller => Glyph::Kit,
            Seat::Judge => Glyph::House(PageMark::Scale),
        }
    }

    fn tile(self) -> (Color32, Color32) {
        match self {
            Seat::Buyer => (c(C::Tag), c(C::Ink2)),
            Seat::Seller => (c(C::AccentWash), c(C::Accent)),
            Seat::Judge => (c(C::PenWash), c(C::Pen)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberState {
    Ok,
    None,
    Closed,
    Down,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub seat: Seat,
    pub role: String,
    pub me: bool,
    pub who: String,
    pub named: bool,
    pub state: MemberState,
    pub state_says: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineCell {
    pub label: String,
    pub unread: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SysMark {
    None,
    Judge,
    Lock,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileState {
    Fetch,
    Saved,
    Sent,
    Bad(String),
    Moving(bool, String),
    Going(bool, u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    Text(String),
    File { name: String, size: String, state: FileState, caption: String },
    Evidence { title: String, sub: String, pill: String, ok: bool },
    Place(Place),
    Hidden { says: String, missing: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub title: String,
    pub rows: Vec<(String, String)>,
    pub copy_all: Option<String>,
    pub was: Option<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    pub tip: String,
    pub on: bool,
    pub ready: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub words: String,
    pub bad: bool,
    pub opens: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Msg {
    pub id: String,
    pub seq: u64,
    pub unread: bool,
    pub mine: bool,
    pub seat: Seat,
    pub role: String,
    pub who: String,
    pub named: bool,
    pub flag: Option<String>,
    pub at: String,
    pub body: Body,
    pub ticks: u8,
    pub sending: bool,
    pub said: Vec<Said>,
    pub pickable: bool,
    pub picked: bool,
    pub unseen: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Day(String),
    NewMark(String),
    System { id: String, text: String, warn: bool, mark: SysMark, seq: u64, unread: bool, said: Vec<Said> },
    Msg(Msg),
}

pub enum Foot<'a> {
    Compose { draft: &'a mut String, hint: &'a str, attach_tip: &'a str, send_tip: &'a str, attached: Option<(String, String)>, locate: Option<Tool>, hide: Option<Tool> },
    Bar { says: String, warn: bool, keys: Vec<(String, eravon_ui::button::Role, bool)> },
}

pub struct Block {
    pub title: String,
    pub sub: String,
    pub key: Option<String>,
    pub blue: bool,
    pub busy: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moves {
    pub entered: Option<(String, u64)>,
    pub ticked: Vec<(String, u64)>,
    pub stepped: Vec<(String, u64)>,
}

pub struct View<'a> {
    pub id: egui::Id,
    pub lines: Vec<LineCell>,
    pub line: usize,
    pub members: Vec<Member>,
    pub muted: Option<(bool, String)>,
    pub more_tip: Option<String>,
    pub items: Vec<Item>,
    pub picking: bool,
    pub block: Option<Block>,
    pub foot: Option<Foot<'a>>,
    pub empty: String,
    pub below: String,
    pub height: f32,
    pub moves: Moves,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hit {
    Line(usize),
    Member(usize),
    Mute,
    More(Rect),
    Fetch(String),
    Open(String),
    Pick(String),
    Said(String),
    CopyAll(String),
    CopyRow(String, usize),
    Attach,
    Locate,
    Hide,
    Unattach,
    Send,
    BarKey(usize),
    BlockKey,
    Seen(u64),
}

fn font(t: Type) -> FontId {
    t.font()
}

fn weighted(size: f32, family: FontFamily) -> FontId {
    FontId::new(size, family)
}

fn fx(ui: &egui::Ui, key: egui::Id, stamp: u64, dur: f32) -> Option<f32> {
    let now = eravon_ui::motion::now(ui.ctx());
    let t0 = ui.ctx().data_mut(|d| {
        let slot = d.get_temp_mut_or_insert_with(key, || (stamp, now));
        if slot.0 != stamp {
            *slot = (stamp, now);
        }
        slot.1
    });
    let p = if dur > 0.0 { ((now - t0) as f32 / dur).clamp(0.0, 1.0) } else { 1.0 };
    if p < 1.0 {
        ui.ctx().request_repaint();
        Some(p)
    } else {
        None
    }
}

fn reduced(ui: &egui::Ui) -> bool {
    eravon_ui::motion::reduced(ui.ctx())
}

fn shape_at(ui: &egui::Ui, layer: egui::LayerId) -> usize {
    ui.ctx().graphics_mut(|g| g.get_mut(layer).map(|l| l.next_idx().0).unwrap_or(0))
}

fn moved_from(ui: &egui::Ui, layer: egui::LayerId, start: usize, end: Option<usize>, tr: egui::emath::TSTransform) {
    ui.ctx().graphics_mut(|g| {
        if let Some(l) = g.get_mut(layer) {
            let end = end.unwrap_or(l.next_idx().0);
            for i in start..end {
                l.mutate_shape(egui::layers::ShapeIdx(i), |cs| cs.shape.transform(tr));
            }
        }
    });
}

fn scaled_about(at: egui::Pos2, k: f32, by: egui::Vec2) -> egui::emath::TSTransform {
    egui::emath::TSTransform { scaling: k, translation: at.to_vec2() * (1.0 - k) + by }
}

fn popped(ui: &egui::Ui, start: usize, at: egui::Pos2, p: Option<f32>, from: f32) {
    if let Some(p) = p.filter(|_| !reduced(ui)) {
        let k = from + (1.0 - from) * eravon_ui::motion::Curve::Spring.at(p);
        moved_from(ui, ui.layer_id(), start, None, scaled_about(at, k, egui::Vec2::ZERO));
    }
}

fn faded(p: Option<f32>) -> f32 {
    p.map_or(1.0, |p| eravon_ui::motion::Curve::Ease.at(p))
}

fn text_w(ui: &egui::Ui, s: &str, f: FontId) -> f32 {
    ui.painter().layout_no_wrap(s.to_string(), f, Color32::BLACK).size().x
}

fn paint_avatar(p: &egui::Painter, center: egui::Pos2, seat: Seat, large: bool) {
    let (bg, ink) = seat.tile();
    let s = if large { AV_L } else { AV_S };
    p.circle_filled(center, s / 2.0, bg);
    icons::glyph_at(p, seat.glyph(), center, if large { 15.0 } else { 12.0 }, ink);
}

fn badge_moving(ui: &egui::Ui, key: egui::Id, n: usize) -> Option<f32> {
    let was: Option<usize> = ui.ctx().data(|d| d.get_temp(key.with("n")));
    ui.ctx().data_mut(|d| d.insert_temp(key.with("n"), n));
    let started = ui.ctx().data(|d| d.get_temp::<(u64, f64)>(key)).is_some();
    match was {
        Some(w) if w != n => fx(ui, key, n as u64, eravon_ui::tokens::FAST),
        Some(_) if started => fx(ui, key, n as u64, eravon_ui::tokens::FAST),
        _ => None,
    }
}

fn badge_live(ui: &egui::Ui, key: egui::Id, p: &egui::Painter, left: f32, center_y: f32, n: usize, muted: bool) -> f32 {
    let moving = badge_moving(ui, key, n);
    let mut p = p.clone();
    if reduced(ui) {
        p.multiply_opacity(faded(moving));
    }
    let start = shape_at(ui, p.layer_id());
    let w = badge(ui, &p, left, center_y, n, muted);
    if let Some(m) = moving.filter(|_| !reduced(ui)) {
        let k = 0.8 + 0.2 * eravon_ui::motion::Curve::Spring.at(m);
        moved_from(ui, p.layer_id(), start, None, scaled_about(pos2(left + w / 2.0, center_y), k, egui::Vec2::ZERO));
    }
    w
}

pub fn badge(ui: &egui::Ui, p: &egui::Painter, left: f32, center_y: f32, n: usize, muted: bool) -> f32 {
    let g = p.layout_no_wrap(n.to_string(), weighted(Type::Micro.size(), eravon_ui::fonts::strong()), if muted { c(C::Ink2) } else { c(C::AccentInk) });
    let w = (g.size().x + 10.0).max(BADGE_H);
    let r = Rect::from_min_size(pos2(left, center_y - BADGE_H / 2.0), vec2(w, BADGE_H));
    p.rect_filled(r, CornerRadius::same(8), if muted { c(C::Tone) } else { c(C::AccentWash) });
    p.galley(pos2(r.center().x - g.size().x / 2.0, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    let _ = ui;
    w
}

fn line_switch(ui: &mut egui::Ui, id: egui::Id, cells: &[LineCell], at: usize, muted: bool) -> Option<usize> {
    let f = weighted(Type::Small.size(), FontFamily::Proportional);
    let widths: Vec<f32> = cells.iter().map(|x| text_w(ui, &x.label, f.clone()) + 24.0 + if x.unread > 0 { 6.0 + (text_w(ui, &x.unread.to_string(), font(Type::Micro)) + 10.0).max(BADGE_H) } else { 0.0 }).collect();
    let total = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, LINES_H), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(15), c(C::Tone));
    let inner = rect.shrink(2.0);
    let mut x = inner.left();
    let mut hit = None;
    for (i, cell) in cells.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, inner.top()), vec2(widths[i], inner.height()));
        x += widths[i];
        let on = i == at;
        let resp = ui.interact(r, id.with(("line", i)), Sense::click());
        if on {
            p.add(eravon_ui::material::drop(r, CornerRadius::same(13), 1.0, 2.0, eravon_ui::material::ink(15.0)));
            p.rect_filled(r, CornerRadius::same(13), c(C::Surface));
            p.add(eravon_ui::material::rim(r, CornerRadius::same(13), c(C::Ring)));
        }
        if resp.clicked() && !on {
            hit = Some(i);
        }
        let colour = if on || resp.hovered() { c(C::Ink) } else { c(C::Ink2) };
        let fam = if on { eravon_ui::fonts::strong() } else { FontFamily::Proportional };
        let g = p.layout_no_wrap(cell.label.clone(), weighted(Type::Small.size(), fam), colour);
        let gw = g.size().x;
        let bw = if cell.unread > 0 { 6.0 + (text_w(ui, &cell.unread.to_string(), font(Type::Micro)) + 10.0).max(BADGE_H) } else { 0.0 };
        let x0 = r.center().x - (gw + bw) / 2.0;
        p.galley(pos2(x0, r.center().y - g.size().y / 2.0), g, colour);
        if cell.unread > 0 {
            badge_live(ui, id.with(("badge", i)), &p, x0 + gw + 6.0, r.center().y, cell.unread, muted);
        }
    }
    hit
}

fn chip(ui: &mut egui::Ui, id: egui::Id, m: &Member) -> egui::Response {
    let role_f = weighted(Type::Small.size(), eravon_ui::fonts::medium());
    let who_f = if m.named { font(Type::Small) } else { FontId::new(12.0, FontFamily::Monospace) };
    let role_w = text_w(ui, &m.role, role_f.clone());
    let who_w = if m.me || m.who.is_empty() { 0.0 } else { 7.0 + text_w(ui, &m.who, who_f.clone()) };
    let mark_w = if m.state == MemberState::Ok || m.me { 0.0 } else { 7.0 + 9.0 };
    let w = 4.0 + AV_S + 7.0 + role_w + who_w + mark_w + 11.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, CHIP_H), if m.me { Sense::hover() } else { Sense::click() });
    let p = ui.painter();
    if m.me {
        p.rect_stroke(rect, CornerRadius::same(15), stroke(1.0, c(C::Line)), egui::StrokeKind::Inside);
    } else {
        p.rect_filled(rect, CornerRadius::same(15), if resp.hovered() { c(C::ToneHover) } else { c(C::Tone) });
    }
    let mut x = rect.left() + 4.0;
    paint_avatar(p, pos2(x + AV_S / 2.0, rect.center().y), m.seat, false);
    x += AV_S + 7.0;
    p.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, &m.role, role_f, c(C::Ink));
    x += role_w;
    if who_w > 0.0 {
        x += 7.0;
        p.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, &m.who, who_f, if m.named { c(C::Ink2) } else { c(C::Ink3) });
        x += who_w - 7.0;
    }
    if mark_w > 0.0 {
        let at = pos2(x + 7.0 + 4.5, rect.center().y);
        match m.state {
            MemberState::None => {
                p.circle_stroke(at, 3.75, stroke(1.5, c(C::Dash)));
            }
            MemberState::Down => {
                p.circle_filled(at, 4.5, c(C::Bad));
                p.line_segment([pos2(at.x - 2.5, at.y), pos2(at.x + 2.5, at.y)], stroke(1.5, Color32::WHITE));
            }
            _ => {
                p.circle_filled(at, 4.5, c(C::Warn));
                p.line_segment([pos2(at.x - 2.5, at.y), pos2(at.x + 2.5, at.y)], stroke(1.5, Color32::WHITE));
            }
        }
        let tip_r = Rect::from_center_size(at, vec2(12.0, 12.0));
        let _ = eravon_ui::layer::tip(ui.interact(tip_r, id.with("st"), Sense::hover()), &m.state_says);
    }
    resp
}

fn round_icon(ui: &mut egui::Ui, g: Glyph, on: bool, struck: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(TOOL, TOOL), Sense::click());
    let p = ui.painter();
    let bg = if on { c(C::AccentWash) } else if resp.hovered() { c(C::Tone) } else { Color32::TRANSPARENT };
    p.circle_filled(rect.center(), TOOL / 2.0, bg);
    let ink = if on { c(C::Accent) } else { c(C::Ink2) };
    icons::glyph_at(p, g, rect.center(), 16.0, ink);
    if struck {
        let k = rect.center();
        p.line_segment([pos2(k.x - 6.5, k.y - 6.5), pos2(k.x + 6.5, k.y + 6.5)], stroke(2.6, bg.max_or(c(C::Surface))));
        p.line_segment([pos2(k.x - 6.0, k.y - 6.0), pos2(k.x + 6.0, k.y + 6.0)], stroke(1.5, ink));
    }
    eravon_ui::layer::tip(resp, tip)
}

trait Opaque {
    fn max_or(self, other: Color32) -> Color32;
}

impl Opaque for Color32 {
    fn max_or(self, other: Color32) -> Color32 {
        if self.a() == 0 { other } else { self }
    }
}

fn head(ui: &mut egui::Ui, v: &View, hits: &mut Vec<Hit>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD_H), Sense::hover());
    ui.painter().line_segment([pos2(rect.left(), rect.bottom() - 0.5), pos2(rect.right(), rect.bottom() - 0.5)], stroke(1.0, c(C::Line2)));
    let inner = Rect::from_min_max(pos2(rect.left() + 14.0, rect.top()), pos2(rect.right() - 12.0, rect.bottom()));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.spacing_mut().item_spacing.x = 8.0;
    if !v.lines.is_empty() {
        if let Some(i) = line_switch(&mut child, v.id, &v.lines, v.line, v.muted.as_ref().is_some_and(|m| m.0)) {
            hits.push(Hit::Line(i));
        }
        child.add_space(4.0);
        let (r, _) = child.allocate_exact_size(vec2(1.0, 18.0), Sense::hover());
        child.painter().rect_filled(r, CornerRadius::ZERO, c(C::Line));
        child.add_space(4.0);
    }
    for (i, m) in v.members.iter().enumerate() {
        if chip(&mut child, v.id.with(("chip", i)), m).clicked() && !m.me {
            hits.push(Hit::Member(i));
        }
    }
    child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if let Some(t) = &v.more_tip {
            let r = round_icon(ui, Glyph::More, false, false, t);
            if r.clicked() {
                hits.push(Hit::More(r.rect));
            }
        }
        if let Some((on, t)) = &v.muted {
            if round_icon(ui, if *on { Glyph::House(PageMark::Bell) } else { Glyph::Watch }, *on, *on, t).clicked() {
                hits.push(Hit::Mute);
            }
        }
    });
}

fn day(ui: &mut egui::Ui, s: &str) {
    ui.add_space(18.0);
    ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(s).font(font(Type::Micro)).color(c(C::Ink3)));
    });
    ui.add_space(6.0);
}

fn new_mark(ui: &mut egui::Ui, s: &str, shown: Option<f32>) {
    ui.add_space(14.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
    let mut p = ui.painter().clone();
    p.multiply_opacity(faded(shown));
    let g = p.layout_no_wrap(s.to_string(), weighted(Type::Micro.size(), eravon_ui::fonts::strong()), c(C::AccentInk));
    let gw = g.size().x;
    let line = c(C::Accent).gamma_multiply(0.35);
    let cy = rect.center().y;
    p.line_segment([pos2(rect.left(), cy), pos2(rect.center().x - gw / 2.0 - 10.0, cy)], stroke(1.0, line));
    p.line_segment([pos2(rect.center().x + gw / 2.0 + 10.0, cy), pos2(rect.right(), cy)], stroke(1.0, line));
    p.galley(pos2(rect.center().x - gw / 2.0, cy - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    ui.add_space(2.0);
}

fn system(ui: &mut egui::Ui, id: egui::Id, item: (&str, &str), warn: bool, mark: SysMark, said: &[Said], hits: &mut Vec<Hit>) {
    let (of, s) = item;
    ui.add_space(10.0);
    let max = ui.available_width() * 0.8;
    let f = font(Type::Small);
    let ink = if warn { c(C::WarnInk) } else { c(C::Ink2) };
    let g = eravon_ui::paint::wrapped(ui, s, f, ink, Type::Small.line(), max - 24.0 - if mark == SysMark::None { 0.0 } else { 19.0 });
    let gw = g.size().x;
    let w = gw + 24.0 + if mark == SysMark::None { 0.0 } else { 19.0 };
    let h = g.size().y + 8.0;
    let full = ui.available_width();
    let (row, _) = ui.allocate_exact_size(vec2(full, h), Sense::hover());
    let r = Rect::from_center_size(row.center(), vec2(w, h));
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(12), if warn { c(C::WarnWash) } else { c(C::Tone) });
    let mut x = r.left() + 12.0;
    if mark != SysMark::None {
        let g2 = if mark == SysMark::Lock { Glyph::Lock } else { Glyph::House(PageMark::Scale) };
        icons::glyph_at(p, g2, pos2(x + 6.5, r.top() + 4.0 + Type::Small.line() / 2.0), 13.0, if warn { c(C::Warn) } else { c(C::Ink3) });
        x += 19.0;
    }
    p.galley(pos2(x, r.top() + 4.0), g, Color32::PLACEHOLDER);
    if !said.is_empty() {
        ui.add_space(4.0);
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
        said_words(ui, id, of, said, row.center().x - (said_width(ui, said) + 5.0) / 2.0, row.center().y, hits);
    }
    ui.add_space(4.0);
}

fn said_width(ui: &egui::Ui, said: &[Said]) -> f32 {
    let f = font(Type::Tiny);
    said.iter().enumerate().map(|(i, s)| 5.0 + text_w(ui, &s.words, f.clone()) + if i > 0 { text_w(ui, "·", f.clone()) + 5.0 } else { 0.0 }).sum()
}

fn said_words(ui: &egui::Ui, id: egui::Id, of: &str, said: &[Said], left: f32, cy: f32, hits: &mut Vec<Hit>) {
    let (p, f, mut x) = (ui.painter().clone(), font(Type::Tiny), left);
    for (i, s) in said.iter().enumerate() {
        if i > 0 {
            x += 5.0;
            x = p.text(pos2(x, cy), Align2::LEFT_CENTER, "·", f.clone(), c(C::Ink3)).right();
        }
        x += 5.0;
        let ink = if s.bad { c(C::BadInk) } else { c(C::WarnInk) };
        let r = p.text(pos2(x, cy), Align2::LEFT_CENTER, &s.words, f.clone(), ink);
        if s.opens {
            let resp = ui.interact(r, id.with(("said", i)), Sense::click());
            if resp.hovered() {
                p.line_segment([pos2(r.left(), r.bottom()), pos2(r.right(), r.bottom())], stroke(1.0, ink));
            }
            if resp.clicked() {
                hits.push(Hit::Said(of.to_string()));
            }
        }
        x = r.right();
    }
}

fn ticks(p: &egui::Painter, left: f32, cy: f32, n: u8) -> f32 {
    let w = if n >= 2 { TICKS_W } else { TICK_W };
    let s = stroke(1.6, c(C::Ok));
    let top = cy - 7.0;
    let path = |dx: f32| vec![pos2(left + dx + 2.6, top + 7.4), pos2(left + dx + 5.4, top + 10.0), pos2(left + dx + 10.6, top + 4.4)];
    p.add(egui::Shape::line(path(0.0), s));
    if n >= 2 {
        p.add(egui::Shape::line(path(5.0), s));
    }
    w
}

const TICK_W: f32 = 14.0;
const TICKS_W: f32 = 19.0;

fn on_its_way(ui: &egui::Ui, p: &egui::Painter, left: f32, cy: f32) -> f32 {
    let bar = Rect::from_min_size(pos2(left, cy - 1.25), vec2(TICK_W, 2.5));
    eravon_ui::mark::track(ui.ctx(), p, bar, c(C::Line), c(C::Ink3));
    TICK_W
}

fn meta_row(ui: &mut egui::Ui, id: egui::Id, m: &Msg, tick: Option<f32>, hits: &mut Vec<Hit>) {
    let f = FontId::new(12.0, FontFamily::Monospace);
    let words: Vec<(egui::Galley, bool)> = Vec::new();
    let _ = words;
    let at_w = text_w(ui, &m.at, f.clone());
    let mut w = at_w + m.unseen.as_ref().map_or(0.0, |s| unseen_w(ui, s) + 8.0);
    let mark_w = if m.sending { TICK_W } else if m.ticks > 0 { if m.ticks >= 2 { TICKS_W } else { TICK_W } } else { 0.0 };
    if mark_w > 0.0 {
        w += 5.0 + mark_w;
    }
    w += said_width(ui, &m.said);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    let p = ui.painter().clone();
    let mut x = if m.mine { row.right() - 2.0 - w } else { row.left() + 2.0 };
    let cy = row.center().y;
    if let Some(s) = &m.unseen {
        x = unseen(&p, x, cy, s) + 8.0;
    }
    p.text(pos2(x, cy), Align2::LEFT_CENTER, &m.at, f, c(C::Ink3));
    x += at_w;
    if m.sending {
        x += 5.0;
        x += on_its_way(ui, &p, x, cy);
    } else if m.ticks > 0 {
        x += 5.0;
        let mut tp = p.clone();
        if reduced(ui) {
            tp.multiply_opacity(faded(tick));
        }
        let start = shape_at(ui, tp.layer_id());
        let w = ticks(&tp, x, cy, m.ticks);
        popped(ui, start, pos2(x + w / 2.0, cy), tick, 0.6);
        x += w;
    }
    said_words(ui, id, &m.id, &m.said, x, cy, hits);
}

fn bubble(ui: &mut egui::Ui, text: &str, mine: bool, max_w: f32, picked: bool) -> egui::Response {
    let ink = if mine { Color32::WHITE } else { c(C::Ink) };
    let g = eravon_ui::paint::wrapped(ui, text, font(Type::Body), ink, Type::Body.line(), max_w - 28.0);
    let size = vec2(g.size().x + 28.0, g.size().y + 16.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    let r = BUBBLE_R as u8;
    let tip = BUBBLE_TIP as u8;
    let corners = if mine { CornerRadius { nw: r, ne: r, sw: r, se: tip } } else { CornerRadius { nw: tip, ne: r, sw: r, se: r } };
    if mine {
        p.add(eravon_ui::material::drop(rect, corners, 1.0, 2.0, eravon_ui::material::ink(18.0)));
        p.rect_filled(rect, corners, c(C::Accent));
        p.line_segment([pos2(rect.left() + 10.0, rect.bottom() - 0.5), pos2(rect.right() - 10.0, rect.bottom() - 0.5)], stroke(1.0, Color32::from_black_alpha(26)));
    } else {
        p.rect_filled(rect, corners, c(C::Tone));
    }
    if picked {
        p.rect_stroke(rect.expand(2.0), corners, stroke(2.0, c(C::Focus)), egui::StrokeKind::Inside);
    }
    p.galley(pos2(rect.left() + 14.0, rect.top() + 8.0), g, Color32::PLACEHOLDER);
    resp
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileMark {
    File,
    Ring(bool, u8),
    Working,
}

pub fn tile_mark(state: &FileState) -> TileMark {
    match state {
        FileState::Going(up, n) => TileMark::Ring(*up, *n),
        FileState::Moving(..) => TileMark::Working,
        _ => TileMark::File,
    }
}

const RING_R: f32 = 13.0;
const RING_W: f32 = 2.0;

fn ring(p: &egui::Painter, at: egui::Pos2, n: u8) {
    p.circle_stroke(at, RING_R, Stroke::new(RING_W, c(C::AccentWash)));
    let share = f32::from(n.min(100)) / 100.0;
    if share <= 0.0 {
        return;
    }
    let steps = ((48.0 * share).ceil() as usize).max(2);
    let from = -std::f32::consts::FRAC_PI_2;
    let pts: Vec<egui::Pos2> = (0..=steps)
        .map(|i| {
            let a = from + std::f32::consts::TAU * share * i as f32 / steps as f32;
            pos2(at.x + RING_R * a.cos(), at.y + RING_R * a.sin())
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(RING_W, c(C::Accent))));
}

fn arrow(p: &egui::Painter, at: egui::Pos2, up: bool, colour: Color32) {
    let s: f32 = if up { -1.0 } else { 1.0 };
    let w = Stroke::new(1.75_f32, colour);
    p.line_segment([pos2(at.x, at.y - 5.5 * s), pos2(at.x, at.y + 5.5 * s)], w);
    p.add(egui::Shape::line(vec![pos2(at.x - 4.0, at.y + 1.5 * s), pos2(at.x, at.y + 5.5 * s), pos2(at.x + 4.0, at.y + 1.5 * s)], w));
}

fn file_card(ui: &mut egui::Ui, id: egui::Id, m: &Msg, name: &str, size: &str, state: &FileState, hits: &mut Vec<Hit>) {
    let (rect, resp) = ui.allocate_exact_size(vec2(FILE_W, FILE_TILE + 20.0), Sense::click());
    let p = ui.painter().clone();
    let cr = CornerRadius::same(14);
    p.add(eravon_ui::material::drop(rect, cr, 4.0, 12.0, c(C::KeyDrop2)));
    p.add(eravon_ui::material::drop(rect, cr, 1.0, 2.0, c(C::KeyDrop2)));
    p.rect_filled(rect, cr, c(C::Surface));
    p.add(eravon_ui::material::rim(rect, cr, c(C::Ring)));
    if m.picked {
        p.rect_stroke(rect.expand(2.0), cr, stroke(2.0, c(C::Focus)), egui::StrokeKind::Inside);
    }
    let tile = Rect::from_min_size(pos2(rect.left() + 12.0, rect.center().y - FILE_TILE / 2.0), vec2(FILE_TILE, FILE_TILE));
    p.rect_filled(tile, CornerRadius::same(12), c(C::Tone));
    match tile_mark(state) {
        TileMark::File => icons::glyph_at(&p, Glyph::File, tile.center(), 20.0, c(C::Ink2)),
        TileMark::Ring(up, n) => {
            ring(&p, tile.center(), n);
            arrow(&p, tile.center(), up, c(C::Accent));
        }
        TileMark::Working => {
            let bar = Rect::from_center_size(tile.center(), eravon_ui::mark::TRACK);
            eravon_ui::mark::track(ui.ctx(), &p, bar, eravon_ui::palette::mix(c(C::Tone), c(C::Accent), 0.28), c(C::Accent));
        }
    }
    let trail = matches!(state, FileState::Fetch) && !m.mine;
    let text_l = tile.right() + 12.0;
    let text_r = rect.right() - 12.0 - if trail { 32.0 + 12.0 } else { 0.0 };
    let name_f = weighted(Type::Body.size(), eravon_ui::fonts::medium());
    let shown = eravon_ui::width::elide_to(ui, name, name_f.clone(), text_r - text_l);
    p.text(pos2(text_l, rect.center().y - 10.5), Align2::LEFT_CENTER, shown, name_f, c(C::Ink));
    let sub_f = font(Type::MonoSub);
    let sub_f = FontId::new(sub_f.size, FontFamily::Proportional);
    let (sub, ok): (String, bool) = match state {
        FileState::Saved => (size.to_string(), !m.mine),
        FileState::Bad(why) => (why.clone(), false),
        FileState::Moving(_, said) => (said.clone(), false),
        FileState::Going(_, n) => (crate::fill!(crate::house::i18n::Key::MsgMovedShare; n.to_string(), size.to_string()), false),
        _ => (size.to_string(), false),
    };
    let sub_ink = if matches!(state, FileState::Bad(_)) { c(C::BadInk) } else { c(C::Ink2) };
    let mut sx = text_l;
    let sy = rect.center().y + 10.5;
    if ok {
        eravon_ui::mark::paint_mark(ui.ctx(), &p, pos2(sx + 7.0, sy), eravon_ui::mark::Mark::Ok, 14.0);
        sx += 19.0;
    }
    p.text(pos2(sx, sy), Align2::LEFT_CENTER, sub, sub_f, sub_ink);
    match state {
        FileState::Going(..) => ui.ctx().request_repaint(),
        FileState::Moving(..) => ui.ctx().request_repaint_after(crate::task::RING_EVERY),
        _ => {}
    }
    if m.pickable {
        if resp.clicked() {
            hits.push(Hit::Pick(m.id.clone()));
        }
    } else if trail {
        let k = Rect::from_center_size(pos2(rect.right() - 12.0 - 16.0, rect.center().y), vec2(32.0, 32.0));
        let kr = ui.interact(k, id.with("dl"), Sense::click());
        p.circle_filled(k.center(), 16.0, if kr.hovered() { c(C::AccentWash) } else { c(C::Tone) });
        icons::glyph_at(&p, Glyph::Down, k.center(), 16.0, c(C::AccentInk));
        if kr.clicked() {
            hits.push(Hit::Fetch(m.id.clone()));
        }
    } else if resp.clicked() && matches!(state, FileState::Saved) {
        hits.push(Hit::Open(m.id.clone()));
    }
}

fn evidence_card(ui: &mut egui::Ui, m: &Msg, title: &str, sub: &str, pill: &str, ok: bool, step: Option<f32>) {
    let (rect, _) = ui.allocate_exact_size(vec2(320.0, FILE_TILE + 20.0), Sense::hover());
    let p = ui.painter().clone();
    let cr = CornerRadius::same(14);
    p.add(eravon_ui::material::drop(rect, cr, 4.0, 12.0, c(C::KeyDrop2)));
    p.rect_filled(rect, cr, c(C::Surface));
    p.add(eravon_ui::material::rim(rect, cr, c(C::Ring)));
    if m.picked {
        p.rect_stroke(rect.expand(2.0), cr, stroke(2.0, c(C::Focus)), egui::StrokeKind::Inside);
    }
    let tile = Rect::from_min_size(pos2(rect.left() + 12.0, rect.center().y - FILE_TILE / 2.0), vec2(FILE_TILE, FILE_TILE));
    p.rect_filled(tile, CornerRadius::same(12), c(C::PenWash));
    icons::glyph_at(&p, Glyph::House(PageMark::Scale), tile.center(), 20.0, c(C::Pen));
    let l = tile.right() + 12.0;
    p.text(pos2(l, rect.center().y - 10.5), Align2::LEFT_CENTER, title, weighted(Type::Body.size(), eravon_ui::fonts::medium()), c(C::Ink));
    let sub_r = p.text(pos2(l, rect.center().y + 10.5), Align2::LEFT_CENTER, sub, FontId::new(12.5, FontFamily::Proportional), c(C::Ink2));
    let tone = if ok { eravon_ui::palette::Tone::Ok } else { eravon_ui::palette::Tone::Blue };
    let w = eravon_ui::mark::pill_w(ui, pill, false);
    let pr = Rect::from_min_size(pos2(sub_r.right() + 8.0, rect.center().y + 10.5 - 10.0), vec2(w, 20.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(pr));
    child.multiply_opacity(faded(step));
    let start = shape_at(&child, child.layer_id());
    let _ = eravon_ui::mark::pill(&mut child, pill, tone);
    if ok {
        popped(&child, start, pr.center(), step, 0.6);
    }
}

fn unseen_w(ui: &egui::Ui, s: &str) -> f32 {
    17.0 + text_w(ui, s, font(Type::Tiny))
}

fn unseen(p: &egui::Painter, left: f32, cy: f32, s: &str) -> f32 {
    paint_eye_off(p, pos2(left + 6.5, cy), 13.0, c(C::Ink3));
    p.text(pos2(left + 17.0, cy), Align2::LEFT_CENTER, s, font(Type::Tiny), c(C::Ink3)).right()
}

fn stand_in(ui: &mut egui::Ui, says: &str, missing: Option<&str>, width: f32) {
    let said = eravon_ui::paint::wrapped(ui, says, font(Type::Body), c(C::Ink2), Type::Body.line(), width - 28.0 - 25.0);
    let gone = missing.map(|w| ui.painter().layout_no_wrap(w.to_string(), font(Type::Small), c(C::WarnInk)));
    let beside = gone.as_ref().map_or(0.0, |g| 9.0 + g.size().x);
    let one_row = 25.0 + said.size().x + beside <= width - 28.0;
    let extra = if one_row { 0.0 } else { gone.as_ref().map_or(0.0, |g| g.size().y + 2.0) };
    let w = 28.0 + 25.0 + if one_row { said.size().x + beside } else { said.size().x.max(beside - 9.0) };
    let (r, _) = ui.allocate_exact_size(vec2(w, said.size().y + 18.0 + extra), Sense::hover());
    let p = ui.painter();
    p.rect_stroke(r, CornerRadius::same(14), stroke(1.0, c(C::Dash)), egui::StrokeKind::Inside);
    let line = r.top() + 9.0 + Type::Body.line() / 2.0;
    paint_eye_off(p, pos2(r.left() + 14.0 + 8.0, line), 16.0, c(C::Ink3));
    let at = pos2(r.left() + 14.0 + 25.0, r.top() + 9.0);
    let (sw, sh) = (said.size().x, said.size().y);
    p.galley(at, said, Color32::PLACEHOLDER);
    if let Some(g) = gone {
        let to = if one_row { pos2(at.x + sw + 9.0, line - g.size().y / 2.0) } else { pos2(at.x, at.y + sh + 2.0) };
        p.galley(to, g, Color32::PLACEHOLDER);
    }
}

pub const PLACE_W: f32 = 400.0;
pub const PLACE_WAS_W: f32 = 320.0;
const PLACE_TILE: f32 = 30.0;
const PLACE_NAME_W: f32 = 120.0;

fn place_card(ui: &mut egui::Ui, id: egui::Id, m: &Msg, x: &Place, width: f32, hits: &mut Vec<Hit>) {
    let w = width.min(if x.was.is_some() { PLACE_WAS_W } else { PLACE_W });
    let f = FontId::new(14.0, FontFamily::Proportional);
    let line_h = 20.0;
    let name_w = x.rows.iter().map(|(k, _)| text_w(ui, k, f.clone())).fold(0.0, f32::max).min(PLACE_NAME_W).ceil();
    let value_w = w - 28.0 - name_w - 16.0 - if x.copy_all.is_some() { 24.0 } else { 0.0 };
    let laid: Vec<_> = x.rows.iter().filter(|_| x.was.is_none()).map(|(k, v)| (eravon_ui::paint::wrapped(ui, k, f.clone(), c(C::Ink2), line_h, name_w), eravon_ui::paint::wrapped(ui, v, f.clone(), c(C::Ink), line_h, value_w))).collect();
    let line = x.was.as_ref().map(|(line, _)| eravon_ui::paint::wrapped(ui, line, font(Type::Small), c(C::Ink2), Type::Small.line(), w - 14.0 - 54.0));
    let body: f32 = laid.iter().map(|(k, v)| k.size().y.max(v.size().y) + 5.0).sum::<f32>() - if laid.is_empty() { 0.0 } else { 5.0 };
    let h = 12.0 + PLACE_TILE + line.as_ref().map_or(10.0 + body + 14.0, |g| 4.0 + g.size().y + 12.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), if m.pickable { Sense::click() } else { Sense::hover() });
    let p = ui.painter().clone();
    let cr = CornerRadius::same(14);
    p.add(eravon_ui::material::drop(rect, cr, 4.0, 12.0, c(C::KeyDrop2)));
    p.add(eravon_ui::material::drop(rect, cr, 1.0, 2.0, c(C::KeyDrop2)));
    p.rect_filled(rect, cr, c(C::Surface));
    p.add(eravon_ui::material::rim(rect, cr, c(C::Ring)));
    if m.picked {
        p.rect_stroke(rect.expand(2.0), cr, stroke(2.0, c(C::Focus)), egui::StrokeKind::Inside);
    }
    let was = x.was.is_some();
    let tile = Rect::from_min_size(pos2(rect.left() + 14.0, rect.top() + 12.0), vec2(PLACE_TILE, PLACE_TILE));
    p.rect_filled(tile, CornerRadius::same(9), if was { c(C::Tone) } else { c(C::AccentWash) });
    paint_pin(&p, tile.center(), 17.0, if was { c(C::Ink3) } else { c(C::Accent) });
    let (fam, ink) = if was { (eravon_ui::fonts::medium(), c(C::Ink2)) } else { (eravon_ui::fonts::strong(), c(C::Ink)) };
    let title = p.text(pos2(tile.right() + 10.0, tile.center().y), Align2::LEFT_CENTER, &x.title, weighted(Type::Body.size(), fam), ink);
    if let (Some((_, replaced)), Some(g)) = (&x.was, line) {
        let pr = Rect::from_min_size(pos2(title.right() + 10.0, tile.center().y - 10.0), vec2(eravon_ui::mark::pill_w(ui, replaced, false), 20.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(pr));
        let _ = eravon_ui::mark::pill(&mut child, replaced, eravon_ui::palette::Tone::Grey);
        p.galley(pos2(tile.right() + 10.0, tile.bottom() + 4.0), g, Color32::PLACEHOLDER);
    }
    let copies = x.copy_all.is_some() && !m.pickable;
    if let Some(k) = x.copy_all.as_ref().filter(|_| copies && !was) {
        let kf = weighted(Type::Small.size(), eravon_ui::fonts::medium());
        let kr = Rect::from_min_size(pos2(rect.right() - 14.0 - text_w(ui, k, kf.clone()) - 24.0, tile.center().y - 14.0), vec2(text_w(ui, k, kf.clone()) + 24.0, 28.0));
        let resp = ui.interact(kr, id.with("all"), Sense::click());
        p.rect_filled(kr, CornerRadius::same(14), if resp.hovered() { c(C::ToneHover) } else { c(C::Tone) });
        p.text(kr.center(), Align2::CENTER_CENTER, k, kf, c(C::Ink));
        if resp.clicked() {
            hits.push(Hit::CopyAll(m.id.clone()));
        }
    }
    let mut y = tile.bottom() + 10.0;
    for (i, (k, v)) in laid.into_iter().enumerate() {
        let row_h = k.size().y.max(v.size().y);
        p.galley(pos2(rect.left() + 14.0, y), k, Color32::PLACEHOLDER);
        p.galley(pos2(rect.left() + 14.0 + name_w + 16.0, y), v, Color32::PLACEHOLDER);
        if copies {
            let kr = Rect::from_center_size(pos2(rect.right() - 14.0 - 9.0, y + line_h / 2.0), vec2(20.0, 20.0));
            let resp = ui.interact(kr, id.with(("copy", i)), Sense::click());
            if resp.hovered() {
                p.circle_filled(kr.center(), 11.0, c(C::Tone));
            }
            icons::glyph_at(&p, Glyph::Copy, kr.center(), 14.0, c(C::Ink3));
            if resp.clicked() {
                hits.push(Hit::CopyRow(m.id.clone(), i));
            }
        }
        y += row_h + 5.0;
    }
    if m.pickable && resp.clicked() {
        hits.push(Hit::Pick(m.id.clone()));
    }
}

fn message(ui: &mut egui::Ui, id: egui::Id, m: &Msg, picking: bool, fxs: (Option<f32>, Option<f32>), hits: &mut Vec<Hit>) {
    let (tick, step) = fxs;
    ui.add_space(10.0);
    let full = ui.available_width();
    let pick_w = if picking && m.pickable { PICK + 10.0 } else { 0.0 };
    let max = if m.mine { full * 0.68 } else { full * 0.74 };
    let row_top = ui.cursor().top();
    let mut clicked = false;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if pick_w > 0.0 {
            let (r, resp) = ui.allocate_exact_size(vec2(PICK, PICK + if m.mine { 9.0 } else { 26.0 }), Sense::click());
            let center = pos2(r.center().x, r.bottom() - PICK / 2.0);
            let p = ui.painter();
            if m.picked {
                p.circle_filled(center, PICK / 2.0, c(C::Accent));
                p.add(egui::Shape::line(vec![pos2(center.x - 3.8, center.y + 0.2), pos2(center.x - 1.2, center.y + 2.6), pos2(center.x + 3.8, center.y - 2.6)], stroke(1.8, Color32::WHITE)));
            } else {
                p.circle_stroke(center, PICK / 2.0 - 0.75, stroke(1.5, c(C::Dash)));
            }
            clicked |= resp.clicked();
        }
        if m.mine {
            let lead = ui.available_width() - max;
            if lead > 0.0 {
                ui.add_space(lead);
            }
        } else {
            let (r, _) = ui.allocate_exact_size(vec2(AV_L, AV_L + 20.0), Sense::hover());
            paint_avatar(ui.painter(), pos2(r.center().x, r.top() + 20.0 + AV_L / 2.0), m.seat, true);
        }
        let width = if m.mine { max } else { max - AV_L - 10.0 };
        ui.allocate_ui_with_layout(vec2(width, 0.0), egui::Layout::top_down(if m.mine { egui::Align::Max } else { egui::Align::Min }), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if !m.mine {
                let (r, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
                let p = ui.painter();
                let mut x = r.left() + 2.0;
                let role = p.text(pos2(x, r.center().y), Align2::LEFT_CENTER, &m.role, weighted(Type::Small.size(), eravon_ui::fonts::strong()), c(C::Ink));
                x = role.right() + 8.0;
                if !m.who.is_empty() {
                    let f = if m.named { font(Type::Small) } else { FontId::new(12.0, FontFamily::Monospace) };
                    let w = p.text(pos2(x, r.center().y), Align2::LEFT_CENTER, &m.who, f, if m.named { c(C::Ink2) } else { c(C::Ink3) });
                    x = w.right() + 8.0;
                }
                if let Some(flag) = &m.flag {
                    let g = p.layout_no_wrap(flag.clone(), font(Type::Micro), c(C::WarnInk));
                    let fr = Rect::from_min_size(pos2(x, r.center().y - 8.0), vec2(g.size().x + 12.0, 16.0));
                    p.rect_filled(fr, CornerRadius::same(8), c(C::WarnWash));
                    p.galley(pos2(fr.left() + 6.0, fr.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
                    x = fr.right() + 8.0;
                }
                let at = p.text(pos2(x, r.center().y), Align2::LEFT_CENTER, &m.at, FontId::new(12.0, FontFamily::Monospace), c(C::Ink3));
                if let Some(s) = &m.unseen {
                    unseen(p, at.right() + 8.0, r.center().y, s);
                }
            }
            match &m.body {
                Body::Text(s) => {
                    clicked |= bubble(ui, s, m.mine, width, m.picked).clicked();
                }
                Body::File { name, size, state, caption } => {
                    file_card(ui, id.with(("file", &m.id)), m, name, size, state, hits);
                    if !caption.is_empty() {
                        clicked |= bubble(ui, caption, m.mine, width, m.picked).clicked();
                    }
                }
                Body::Evidence { title, sub, pill, ok } => evidence_card(ui, m, title, sub, pill, *ok, step),
                Body::Place(x) => place_card(ui, id.with(("place", &m.id)), m, x, width, hits),
                Body::Hidden { says, missing } => stand_in(ui, says, missing.as_deref(), width),
            }
            if m.mine {
                meta_row(ui, id.with(("meta", &m.id)), m, tick, hits);
            }
        });
    });
    let row = Rect::from_min_max(pos2(ui.max_rect().left(), row_top), pos2(ui.max_rect().right(), ui.cursor().top()));
    if picking && m.pickable && clicked {
        hits.push(Hit::Pick(m.id.clone()));
    }
    if m.unread && !m.mine && !picking {
        seen_after(ui, id.with(("seen", &m.id)), row, m.seq, hits);
    }
}

fn seen_after(ui: &egui::Ui, key: egui::Id, row: Rect, seq: u64, hits: &mut Vec<Hit>) {
    let now = ui.input(|i| i.time);
    if ui.clip_rect().contains_rect(row) && ui.ctx().input(|i| i.focused) {
        let since: f64 = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(key, || now));
        if now - since >= SEEN_SECS {
            hits.push(Hit::Seen(seq));
        } else {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(SEEN_SECS - (now - since)));
        }
    } else {
        ui.ctx().data_mut(|d| d.remove_temp::<f64>(key));
    }
}

type Painted = fn(&egui::Painter, egui::Pos2, f32, Color32);

fn round_tool(ui: &mut egui::Ui, id: egui::Id, h: f32, t: &Tool, paint: Painted) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(KEY_ROUND, h), Sense::hover());
    let resp = ui.interact(r, id, if t.ready { Sense::click() } else { Sense::hover() });
    let at = pos2(r.center().x, r.bottom() - 2.0 - KEY_ROUND / 2.0);
    if t.ready && t.on {
        ui.painter().circle_filled(at, KEY_ROUND / 2.0, c(C::AccentWash));
    } else if t.ready && resp.hovered() {
        ui.painter().circle_filled(at, KEY_ROUND / 2.0, c(C::Tone));
    }
    let ink = if t.ready && t.on { c(C::Accent) } else { c(C::Ink2) };
    paint(ui.painter(), at, 17.0, if t.ready { ink } else { ink.gamma_multiply(0.35) });
    eravon_ui::layer::tip(resp, &t.tip).clicked() && t.ready
}

struct Tools<'a> {
    attach_tip: &'a str,
    send_tip: &'a str,
    locate: Option<Tool>,
    hide: Option<Tool>,
}

fn compose(ui: &mut egui::Ui, id: egui::Id, draft: &mut String, hint: &str, tools: Tools<'_>, attached: &Option<(String, String)>, hits: &mut Vec<Hit>) {
    let Tools { attach_tip, send_tip, locate, hide } = tools;
    let (top, _) = ui.allocate_exact_size(vec2(ui.available_width(), 0.0), Sense::hover());
    ui.painter().line_segment([pos2(top.left(), top.top() + 0.5), pos2(top.right(), top.top() + 0.5)], stroke(1.0, c(C::Line2)));
    egui::Frame::NONE.inner_margin(egui::Margin { left: 12, right: 12, top: 10, bottom: 12 }).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        if let Some((name, size)) = attached {
            ui.horizontal(|ui| {
                ui.add_space(42.0);
                let nf = font(Type::Small);
                let zf = FontId::new(12.0, FontFamily::Monospace);
                let w = 10.0 + 14.0 + 7.0 + text_w(ui, name, nf.clone()) + 7.0 + text_w(ui, size, zf.clone()) + 7.0 + 20.0 + 5.0;
                let (r, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
                let p = ui.painter().clone();
                p.rect_filled(r, CornerRadius::same(15), c(C::Tone));
                let mut x = r.left() + 10.0;
                icons::glyph_at(&p, Glyph::File, pos2(x + 7.0, r.center().y), 14.0, c(C::Ink2));
                x += 21.0;
                let n = p.text(pos2(x, r.center().y), Align2::LEFT_CENTER, name, nf, c(C::Ink));
                let z = p.text(pos2(n.right() + 7.0, r.center().y), Align2::LEFT_CENTER, size, zf, c(C::Ink3));
                let xr = Rect::from_center_size(pos2(z.right() + 7.0 + 10.0, r.center().y), vec2(20.0, 20.0));
                let xh = ui.interact(xr, id.with("unattach"), Sense::click());
                if xh.hovered() {
                    p.circle_filled(xr.center(), 10.0, c(C::ToneHover));
                }
                icons::glyph_at(&p, Glyph::No, xr.center(), 12.0, c(C::Ink2));
                if xh.clicked() {
                    hits.push(Hit::Unattach);
                }
            });
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let line_h = Type::Body.line();
            let keys = 2 + usize::from(locate.is_some()) + usize::from(hide.is_some());
            let field_w = ui.available_width() - keys as f32 * (KEY_ROUND + 8.0);
            let text_h = {
                let g = eravon_ui::paint::wrapped(ui, if draft.is_empty() { " " } else { draft.as_str() }, font(Type::Body), c(C::Ink), line_h, field_w - 28.0);
                g.size().y.clamp(line_h, line_h * 4.0)
            };
            let field_h = (text_h + 16.0).max(FIELD_MIN);
            let (ar, ah) = ui.allocate_exact_size(vec2(KEY_ROUND, field_h), Sense::click());
            let ac = pos2(ar.center().x, ar.bottom() - 2.0 - KEY_ROUND / 2.0);
            if ah.hovered() {
                ui.painter().circle_filled(ac, KEY_ROUND / 2.0, c(C::Tone));
            }
            paint_clip(ui.painter(), ac, c(C::Ink2));
            if eravon_ui::layer::tip(ah, attach_tip).clicked() {
                hits.push(Hit::Attach);
            }
            if locate.as_ref().is_some_and(|t| round_tool(ui, id.with("locate"), field_h, t, paint_pin)) {
                hits.push(Hit::Locate);
            }
            if hide.as_ref().is_some_and(|t| round_tool(ui, id.with("hide"), field_h, t, paint_eye_off)) {
                hits.push(Hit::Hide);
            }
            let (fr, _) = ui.allocate_exact_size(vec2(field_w, field_h), Sense::hover());
            let edit_id = id.with("draft");
            let focused = ui.ctx().memory(|m| m.has_focus(edit_id));
            let p = ui.painter().clone();
            if focused {
                p.rect_filled(fr, CornerRadius::same(19), c(C::Surface));
                p.rect_stroke(fr.expand(3.0), CornerRadius::same(22), stroke(3.0, c(C::Focus)), egui::StrokeKind::Inside);
                p.rect_stroke(fr, CornerRadius::same(19), stroke(1.5, mix(c(C::Focus), c(C::Accent), 0.6)), egui::StrokeKind::Inside);
            } else {
                let hover = ui.rect_contains_pointer(fr);
                p.rect_filled(fr, CornerRadius::same(19), if hover { c(C::ToneHover) } else { c(C::Tone) });
            }
            let inner = fr.shrink2(vec2(14.0, 8.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            let edit = egui::TextEdit::multiline(draft).id(edit_id).frame(egui::Frame::NONE).font(font(Type::Body)).desired_rows(1).desired_width(inner.width()).hint_text(egui::RichText::new(hint).color(c(C::Ink3))).margin(egui::Margin::ZERO);
            let out = child.add(edit);
            let enter = out.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
            let ready = !draft.trim().is_empty() || attached.is_some();
            let (sr, _) = ui.allocate_exact_size(vec2(KEY_ROUND, field_h), Sense::hover());
            let sh = ui.interact(sr, id.with("send"), if ready { Sense::click() } else { Sense::hover() });
            let sc = pos2(sr.center().x, sr.bottom() - 2.0 - KEY_ROUND / 2.0);
            let k = if ready { 1.0 } else { 0.84 };
            let fill = if ready { if sh.hovered() { c(C::AccentPress) } else { c(C::Accent) } } else { c(C::Accent).gamma_multiply(0.32) };
            p.circle_filled(sc, KEY_ROUND / 2.0 * k, fill);
            icons::glyph_at(&p, Glyph::Fwd, sc, 16.0 * k, if ready { Color32::WHITE } else { Color32::WHITE.gamma_multiply(0.7) });
            if (eravon_ui::layer::tip(sh, send_tip).clicked() || enter) && ready {
                if enter && draft.ends_with('\n') {
                    draft.pop();
                }
                ui.ctx().data_mut(|d| d.insert_temp(id.with(STREAM_JUMP), true));
                hits.push(Hit::Send);
            }
        });
    });
}

const STREAM_JUMP: &str = "stream-jump";
const STREAM_FOOT: f32 = 12.0;

fn paint_clip(p: &egui::Painter, at: egui::Pos2, ink: Color32) {
    let s = stroke(1.6, ink);
    let k = 17.0 / 24.0;
    let pt = |x: f32, y: f32| pos2(at.x + (x - 12.0) * k, at.y + (y - 12.0) * k);
    let mut pts = Vec::new();
    pts.push(pt(16.5, 6.0));
    pts.push(pt(16.5, 17.5));
    for i in 0..=12 {
        let a = std::f32::consts::PI * (i as f32) / 12.0;
        pts.push(pt(12.0 + 4.5 * a.cos(), 17.5 + 4.5 * a.sin()));
    }
    pts.push(pt(7.5, 5.5));
    for i in 0..=12 {
        let a = std::f32::consts::PI + std::f32::consts::PI * (i as f32) / 12.0;
        pts.push(pt(10.5 + 3.0 * a.cos(), 5.5 + 3.0 * a.sin()));
    }
    pts.push(pt(13.5, 16.0));
    p.add(egui::Shape::line(pts, s));
}

type At = (f32, f32);

fn bent(from: At, a: At, b: At, to: At) -> impl Iterator<Item = At> {
    (0..=10u8).map(move |i| {
        let t = f32::from(i) / 10.0;
        let u = 1.0 - t;
        let one = |f: f32, a: f32, b: f32, z: f32| u * u * u * f + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * z;
        (one(from.0, a.0, b.0, to.0), one(from.1, a.1, b.1, to.1))
    })
}

fn turn(at: At, r: f32, from: f32, sweep: f32) -> impl Iterator<Item = At> {
    (0..=16u8).map(move |i| {
        let a = (from + sweep * f32::from(i) / 16.0).to_radians();
        (at.0 + r * a.cos(), at.1 + r * a.sin())
    })
}

fn drawn(p: &egui::Painter, at: egui::Pos2, size: f32, ink: Color32, pts: impl Iterator<Item = At>) {
    let k = size / 24.0;
    p.add(egui::Shape::line(pts.map(|(x, y)| pos2(at.x + (x - 12.0) * k, at.y + (y - 12.0) * k)).collect(), icons::pen(size, ink)));
}

pub fn paint_pin(p: &egui::Painter, at: egui::Pos2, size: f32, ink: Color32) {
    drawn(p, at, size, ink, bent((12.0, 21.0), (12.0, 21.0), (5.5, 15.4), (5.5, 10.0)).chain(turn((12.0, 10.0), 6.5, 180.0, 180.0)).chain(bent((18.5, 10.0), (18.5, 15.4), (12.0, 21.0), (12.0, 21.0))));
    drawn(p, at, size, ink, turn((12.0, 10.0), 2.4, 0.0, 360.0));
}

pub fn paint_eye_off(p: &egui::Painter, at: egui::Pos2, size: f32, ink: Color32) {
    drawn(p, at, size, ink, [(4.0, 4.0), (20.0, 20.0)].into_iter());
    drawn(p, at, size, ink, std::iter::once((9.9, 5.6)).chain(bent((12.0, 5.4), (17.0, 5.4), (20.4, 9.6), (21.5, 12.0))).chain(bent((21.5, 12.0), (20.9, 13.4), (19.9, 14.8), (18.5, 16.0))));
    drawn(p, at, size, ink, bent((6.4, 7.5), (4.7, 8.7), (3.3, 10.3), (2.5, 12.0)).chain(bent((2.5, 12.0), (3.6, 14.4), (7.0, 18.6), (12.0, 18.6))).chain(bent((12.0, 18.6), (13.7, 18.6), (15.3, 18.2), (16.6, 17.4))));
    drawn(p, at, size, ink, bent((10.0, 10.0), (8.4, 11.6), (8.8, 13.6), (10.0, 14.2)).chain(bent((10.0, 14.2), (11.2, 15.3), (12.9, 15.2), (14.0, 14.0))));
}

fn bar(ui: &mut egui::Ui, id: egui::Id, says: &str, warn: bool, keys: &[(String, eravon_ui::button::Role, bool)], hits: &mut Vec<Hit>) {
    let (top, _) = ui.allocate_exact_size(vec2(ui.available_width(), 0.0), Sense::hover());
    ui.painter().line_segment([pos2(top.left(), top.top() + 0.5), pos2(top.right(), top.top() + 0.5)], stroke(1.0, c(C::Line2)));
    egui::Frame::NONE.inner_margin(egui::Margin { left: 18, right: 12, top: 10, bottom: 12 }).show(ui, |ui| {
        ui.set_min_height(BAR_H - 22.0);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (leave, act) = keys.split_at(keys.len().saturating_sub(1));
            for (i, (k, role, on)) in leave.iter().enumerate() {
                if eravon_ui::button::key(ui, k, *role, *on).clicked() {
                    hits.push(Hit::BarKey(i));
                }
            }
            if warn {
                let _ = eravon_ui::mark::mark(ui, eravon_ui::mark::Mark::Warn);
            }
            ui.label(egui::RichText::new(says).font(font(Type::Note)).color(c(C::Ink2)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (k, role, on) in act {
                    if eravon_ui::button::key(ui, k, *role, *on).clicked() {
                        hits.push(Hit::BarKey(leave.len()));
                    }
                }
            });
        });
    });
    let _ = id;
}

fn block(ui: &mut egui::Ui, b: &Block, hits: &mut Vec<Hit>) {
    let h = ui.available_height();
    ui.allocate_ui_with_layout(vec2(ui.available_width(), h), egui::Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
        ui.vertical_centered(|ui| {
            ui.set_max_width(400.0);
            ui.add_space((h / 2.0 - 110.0).max(12.0));
            let (r, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
            let (bg, ink) = if b.blue { (c(C::AccentWash), c(C::Accent)) } else { (c(C::Tone), c(C::Ink2)) };
            ui.painter().rect_filled(r, CornerRadius::same(16), bg);
            paint_chat(ui.painter(), r.center(), ink);
            ui.add_space(14.0);
            ui.label(egui::RichText::new(&b.title).font(font(Type::Sheet)).color(c(C::Ink)));
            ui.add_space(8.0);
            ui.label(egui::RichText::new(&b.sub).font(font(Type::Note)).color(c(C::Ink2)));
            if let Some(k) = &b.key {
                ui.add_space(18.0);
                if eravon_ui::button::key(ui, k, eravon_ui::button::Role::Primary, !b.busy).clicked() && !b.busy {
                    hits.push(Hit::BlockKey);
                }
            }
        });
    });
}

fn paint_chat(p: &egui::Painter, at: egui::Pos2, ink: Color32) {
    paint_chat_sized(p, at, ink, 26.0);
}

fn paint_chat_sized(p: &egui::Painter, at: egui::Pos2, ink: Color32, size: f32) {
    let k = size / 24.0;
    let pt = |x: f32, y: f32| pos2(at.x + (x - 12.0) * k, at.y + (y - 12.0) * k);
    let s = stroke(1.8, ink);
    let mut pts = vec![pt(7.0, 19.0), pt(4.0, 20.5), pt(5.0, 17.0)];
    for i in 0..=24 {
        let a = std::f32::consts::PI * 0.8 + std::f32::consts::TAU * 0.86 * (i as f32) / 24.0;
        pts.push(pt(12.0 + 8.0 * a.cos(), 11.5 + 7.5 * a.sin()));
    }
    pts.push(pt(7.0, 19.0));
    p.add(egui::Shape::line(pts, s));
}

fn below_pill(ui: &egui::Ui, stream: Rect, words: &str, id: egui::Id, n: usize) -> bool {
    let f = weighted(Type::Small.size(), eravon_ui::fonts::medium());
    let w = 10.0 + 13.0 + 6.0 + text_w(ui, words, f.clone()) + 13.0;
    let r = Rect::from_min_size(pos2(stream.center().x - w / 2.0, stream.bottom() - 12.0 - 30.0), vec2(w, 30.0));
    let layer = egui::LayerId::new(egui::Order::Foreground, id);
    let mut p = ui.ctx().layer_painter(layer).with_clip_rect(stream);
    let shown = fx(ui, id.with("pop"), n as u64, eravon_ui::tokens::FAST);
    if reduced(ui) {
        p.multiply_opacity(faded(shown));
    }
    let start = shape_at(ui, layer);
    let cr = CornerRadius::same(15);
    p.add(eravon_ui::material::drop(r, cr, 4.0, 12.0, eravon_ui::material::ink(18.0)));
    p.rect_filled(r, cr, c(C::Glass));
    p.add(eravon_ui::material::rim(r, cr, c(C::Ring)));
    icons::glyph_at(&p, Glyph::Down, pos2(r.left() + 10.0 + 6.5, r.center().y), 13.0, c(C::AccentInk));
    p.text(pos2(r.left() + 10.0 + 13.0 + 6.0, r.center().y), Align2::LEFT_CENTER, words, f, c(C::AccentInk));
    if let Some(m) = shown.filter(|_| !reduced(ui)) {
        let k = 0.85 + 0.15 * eravon_ui::motion::Curve::Spring.at(m);
        moved_from(ui, layer, start, None, scaled_about(pos2(r.center().x, r.bottom()), k, egui::Vec2::ZERO));
    }
    let resp = ui.interact(r, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.clicked()
}

pub fn room(ui: &egui::Ui, foot: f32) -> f32 {
    let page = ui.stack().iter().find(|s| s.kind() == Some(egui::UiKind::ScrollArea)).map_or(ui.clip_rect(), |s| s.max_rect);
    let left = page.bottom() - ui.cursor().top() - foot;
    if left.is_finite() { left.max(MIN_H) } else { MIN_H }
}

pub fn card(ui: &mut egui::Ui, v: View) -> Vec<Hit> {
    let mut hits = Vec::new();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), v.height.max(MIN_H)), Sense::hover());
    let _ = ui.interact(rect, v.id.with("card"), Sense::hover());
    let p = ui.painter().clone();
    let cr = Radius::Card.egui();
    p.add(eravon_ui::material::drop(rect, cr, 1.0, 3.0, c(C::KeyDrop2)));
    p.rect_filled(rect, cr, c(C::Surface));
    p.add(eravon_ui::material::rim(rect, cr, c(C::Ring)));
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    ui.set_clip_rect(rect);
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    head(&mut ui, &v, &mut hits);
    if let Some(b) = &v.block {
        block(&mut ui, b, &mut hits);
        return hits;
    }
    let foot_h = match &v.foot {
        Some(Foot::Compose { draft, attached, .. }) => {
            let lines = draft.lines().count().clamp(1, 4) as f32;
            10.0 + 12.0 + (lines * Type::Body.line() + 16.0).max(FIELD_MIN) + if attached.is_some() { 38.0 } else { 0.0 }
        }
        Some(Foot::Bar { .. }) => BAR_H,
        None => 0.0,
    };
    let stream_h = (ui.available_height() - foot_h).max(120.0);
    let picking = v.picking;
    let used_id = v.id.with("stream-used");
    let seen_id = v.id.with("stream-seen");
    let jump_id = v.id.with(STREAM_JUMP);
    let last_used: f32 = ui.ctx().data(|d| d.get_temp(used_id)).unwrap_or(0.0);
    let bottom_id = v.id.with("stream-bottom");
    let was_bottom: bool = ui.ctx().data(|d| d.get_temp(bottom_id)).unwrap_or(true);
    let mut entering_now = false;
    let own_id = v.id.with("stream-own");
    let own = v.moves.entered.as_ref().filter(|(id, _)| v.items.iter().any(|it| matches!(it, Item::Msg(m) if m.mine && m.id == *id))).map(|(_, stamp)| *stamp);
    let own_new = own.is_some() && ui.ctx().data(|d| d.get_temp::<u64>(own_id)) != own;
    if let Some(stamp) = own {
        ui.ctx().data_mut(|d| d.insert_temp(own_id, stamp));
    }
    let jump = ui.ctx().data_mut(|d| d.remove_temp::<bool>(jump_id)).unwrap_or(false) || own_new;
    let incoming = v.items.iter().filter(|it| matches!(it, Item::Msg(m) if !m.mine)).count();
    let mut stream_rect = Rect::NOTHING;
    let mut at_bottom = true;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), stream_h), egui::Layout::top_down(egui::Align::Min), |ui| {
        stream_rect = ui.max_rect();
        let out = eravon_ui::scroll::nested(ui, egui::ScrollArea::vertical().id_salt(v.id.with("stream")).auto_shrink([false, false]).stick_to_bottom(true), |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin { left: 20, right: 20, top: 14, bottom: STREAM_FOOT as i8 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                if v.items.is_empty() {
                    ui.add_space((stream_h / 2.0 - 30.0).max(0.0));
                    ui.vertical_centered(|ui| ui.label(egui::RichText::new(&v.empty).font(font(Type::Note)).color(c(C::Ink3))));
                    return;
                }
                ui.add_space((stream_h - 26.0 - last_used).max(0.0));
                let top = ui.cursor().top();
                let first_shape = shape_at(ui, ui.layer_id());
                let slow = reduced(ui);
                for (k, it) in v.items.iter().enumerate() {
                    match it {
                        Item::Day(s) => day(ui, s),
                        Item::NewMark(s) => {
                            let after = v.items[k..].iter().find_map(|x| if let Item::Msg(m) = x { Some(m.id.as_str()) } else { None }).unwrap_or_default();
                            let stamp = after.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
                            new_mark(ui, s, fx(ui, v.id.with("fx-new"), stamp, eravon_ui::tokens::FAST));
                        }
                        Item::System { id, text, warn, mark, seq, unread, said } => {
                            let top = ui.cursor().top();
                            system(ui, v.id.with(("sys", id)), (id, text), *warn, *mark, said, &mut hits);
                            let row = Rect::from_min_max(pos2(ui.max_rect().left(), top), pos2(ui.max_rect().right(), ui.cursor().top()));
                            if *unread && !picking {
                                seen_after(ui, v.id.with(("seen-sys", *seq)), row, *seq, &mut hits);
                            }
                        }
                        Item::Msg(m) => {
                            let stamp_of = |xs: &[(String, u64)]| xs.iter().rev().find(|(id, _)| *id == m.id).map(|(_, s)| *s);
                            let tick = stamp_of(&v.moves.ticked).and_then(|s| fx(ui, v.id.with(("fx-tick", &m.id)), s, eravon_ui::tokens::FAST));
                            let step = stamp_of(&v.moves.stepped).and_then(|s| fx(ui, v.id.with(("fx-step", &m.id)), s, eravon_ui::tokens::FAST));
                            let entering = v.moves.entered.as_ref().filter(|(id, _)| *id == m.id).and_then(|(_, s)| fx(ui, v.id.with("fx-in"), *s, if slow { eravon_ui::tokens::FAST } else { eravon_ui::tokens::MID }).map(|p| (*s, p)));
                            let start = shape_at(ui, ui.layer_id());
                            let row_top = ui.cursor().top();
                            ui.scope(|ui| {
                                if let Some((_, p)) = entering {
                                    ui.multiply_opacity(eravon_ui::motion::Curve::Ease.at(if slow || !m.mine { p } else { (p * 1.6).min(1.0) }));
                                }
                                message(ui, v.id, m, picking, (tick, step), &mut hits);
                            });
                            if entering.is_some() {
                                entering_now = true;
                            }
                            if let Some((stamp, p)) = entering.filter(|_| !slow) {
                                let row = Rect::from_min_max(pos2(ui.max_rect().left(), row_top), pos2(ui.max_rect().right(), ui.cursor().top()));
                                let tr = if m.mine {
                                    let e = eravon_ui::motion::Curve::Spring.at(p);
                                    scaled_about(row.right_bottom(), 0.85 + 0.15 * e, vec2(0.0, 8.0 * (1.0 - e)))
                                } else {
                                    let e = eravon_ui::motion::Curve::Ease.at(p);
                                    scaled_about(row.left_bottom(), 0.96 + 0.04 * e, vec2(-14.0 * (1.0 - e), 0.0))
                                };
                                moved_from(ui, ui.layer_id(), start, None, tr);
                                if was_bottom {
                                    let first_top: f32 = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(v.id.with(("fx-in-top", stamp)), || row_top));
                                    let want = row.height() * (1.0 - eravon_ui::motion::Curve::Ease.at(p));
                                    let real = first_top - row_top;
                                    moved_from(ui, ui.layer_id(), first_shape, Some(start), scaled_about(egui::Pos2::ZERO, 1.0, vec2(0.0, want - row.height() + real)));
                                }
                            }
                        }
                    }
                }
                if jump {
                    let end = Rect::from_min_size(ui.cursor().min + vec2(0.0, STREAM_FOOT), egui::Vec2::ZERO);
                    if slow {
                        ui.scroll_to_rect(end, Some(egui::Align::Max));
                    } else {
                        ui.scroll_to_rect_animation(end, Some(egui::Align::Max), egui::style::ScrollAnimation::duration(eravon_ui::tokens::SLOW));
                    }
                }
                let used = ui.cursor().top() - top;
                if (used - last_used).abs() > 0.5 {
                    ui.ctx().data_mut(|d| d.insert_temp(used_id, used));
                    ui.ctx().request_repaint();
                }
            });
        });
        at_bottom = out.state.offset.y + out.inner_rect.height() >= out.content_size.y - 4.0;
    });
    if !entering_now {
        ui.ctx().data_mut(|d| d.insert_temp(bottom_id, at_bottom));
    }
    let seen: usize = ui.ctx().data(|d| d.get_temp(seen_id)).unwrap_or(incoming);
    if at_bottom || seen > incoming {
        ui.ctx().data_mut(|d| d.insert_temp(seen_id, incoming));
    } else if incoming > seen {
        if below_pill(&ui, stream_rect, &v.below.replace("{0}", &(incoming - seen).to_string()), v.id.with("below"), incoming - seen) {
            ui.ctx().data_mut(|d| d.insert_temp(jump_id, true));
        }
    }
    match v.foot {
        Some(Foot::Compose { draft, hint, attach_tip, send_tip, attached, locate, hide }) => compose(&mut ui, v.id, draft, hint, Tools { attach_tip, send_tip, locate, hide }, &attached, &mut hits),
        Some(Foot::Bar { says, warn, keys }) => bar(&mut ui, v.id, &says, warn, &keys, &mut hits),
        None => {}
    }
    hits
}

#[cfg(test)]
pub fn order_of(items: &[Item]) -> Vec<&'static str> {
    items
        .iter()
        .map(|it| match it {
            Item::Day(_) => "day",
            Item::NewMark(_) => "new",
            Item::System { .. } => "system",
            Item::Msg(m) if m.mine => "right",
            Item::Msg(_) => "left",
        })
        .collect()
}

pub struct Dated {
    pub day: String,
    pub item: Item,
}

pub fn arrange(rows: Vec<Dated>, first_new: Option<&str>, new_word: &str) -> Vec<Item> {
    let mut out = Vec::new();
    let mut last_day: Option<String> = None;
    for d in rows {
        if last_day.as_deref() != Some(d.day.as_str()) {
            out.push(Item::Day(d.day.clone()));
            last_day = Some(d.day);
        }
        let here = match (&d.item, first_new) {
            (Item::Msg(m), Some(f)) => m.id == f,
            (Item::System { seq, .. }, Some(f)) => format!("sys-{seq}") == f,
            _ => false,
        };
        if here {
            out.push(Item::NewMark(new_word.to_string()));
        }
        out.push(d.item);
    }
    out
}

pub fn first_unread(rows: &[Dated]) -> Option<String> {
    rows.iter().find_map(|d| match &d.item {
        Item::Msg(m) if m.unread && !m.mine => Some(m.id.clone()),
        Item::System { seq, unread: true, .. } => Some(format!("sys-{seq}")),
        _ => None,
    })
}

pub fn last_tab_right(ui: &egui::Ui, left: f32, labels: &[&str]) -> f32 {
    use eravon_ui::tokens::{self, Type};
    let font = egui::FontId::new(Type::Body.size(), eravon_ui::fonts::strong());
    let widths: Vec<f32> = labels.iter().map(|l| ui.painter().layout_no_wrap(l.to_string(), font.clone(), egui::Color32::BLACK).size().x + 2.0).collect();
    let gaps = widths.len().saturating_sub(1) as f32 * tokens::S5;
    left + widths.iter().sum::<f32>() + gaps
}

pub fn badge_in(ui: &mut egui::Ui, n: usize, muted: bool) -> egui::Response {
    let g = ui.painter().layout_no_wrap(n.to_string(), weighted(Type::Micro.size(), eravon_ui::fonts::strong()), Color32::BLACK);
    let w = (g.size().x + 10.0).max(BADGE_H);
    let (r, resp) = ui.allocate_exact_size(vec2(w, BADGE_H), Sense::hover());
    let p = ui.painter().clone();
    badge(ui, &p, r.left(), r.center().y, n, muted);
    resp
}

pub fn lead_at(ctx: &egui::Context, row: Rect) -> egui::Pos2 {
    let pad = if eravon_ui::sheet::inside(ctx) { 0.0 } else { eravon_ui::tokens::FORM_PAD_X };
    pos2(row.left() + pad + 14.0, row.center().y)
}

pub fn lead_tile(p: &egui::Painter, at: egui::Pos2) {
    let r = Rect::from_center_size(at, vec2(32.0, 32.0));
    p.rect_filled(r, CornerRadius::same(10), c(C::AccentWash));
    paint_chat_sized(p, at, c(C::Accent), 17.0);
}

pub fn lead_small_avatar(p: &egui::Painter, at: egui::Pos2, seat: Seat) {
    p.circle_filled(at, 14.0, c(C::Surface));
    paint_avatar(p, at, seat, false);
}

pub fn ticks_in(ui: &mut egui::Ui, n: u8) {
    let (r, _) = ui.allocate_exact_size(vec2(if n >= 2 { 19.0 } else { 14.0 }, 16.0), Sense::hover());
    ticks(ui.painter(), r.left(), r.center().y, n);
}

pub fn lead_avatar(p: &egui::Painter, at: egui::Pos2, seat: Seat) {
    paint_avatar(p, at, seat, true);
}

pub fn tabs_with_unread(ui: &mut egui::Ui, salt: &str, labels: &[&str], at: usize, unread: usize, muted: bool) -> Option<usize> {
    let left = ui.cursor().left();
    let top = ui.cursor().top();
    let hit = eravon_ui::seg::tabs(ui, salt, labels, at);
    if unread > 0 {
        let x = last_tab_right(ui, left, labels) + 6.0;
        let p = ui.painter().clone();
        badge_live(ui, egui::Id::new(("eravon-tab-badge", salt)), &p, x, top + 6.0 + 3.0 + BADGE_H / 2.0, unread, muted);
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(id: &str, mine: bool) -> Item {
        Item::Msg(Msg { id: id.into(), seq: 0, unread: false, mine, seat: if mine { Seat::Buyer } else { Seat::Seller }, role: String::new(), who: String::new(), named: false, flag: None, at: "10:00".into(), body: Body::Text(id.into()), ticks: 1, sending: false, said: Vec::new(), pickable: true, picked: false, unseen: None })
    }

    fn host_page<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R> {
        eravon_ui::scroll::page(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), add)
    }

    fn flat(s: &egui::Shape, out: &mut Vec<egui::epaint::RectShape>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|x| flat(x, out)),
            egui::Shape::Rect(r) => out.push(r.clone()),
            _ => {}
        }
    }

    #[test]
    fn what_is_on_its_way_shows_the_small_track_and_a_letter_that_lands_does_not_move_its_row() {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let texts = |shapes: &[egui::epaint::ClippedShape]| {
            fn walk(s: &egui::Shape, out: &mut Vec<(String, f32)>) {
                match s {
                    egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, out)),
                    egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.pos.x)),
                    _ => {}
                }
            }
            let mut v = Vec::new();
            shapes.iter().for_each(|s| walk(&s.shape, &mut v));
            v
        };
        let mut at = 1.0;
        let mut draw = |sending: bool, ticks: u8, body: Body| {
            at += 0.3;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(820.0, 640.0))), time: Some(at), ..Default::default() };
            let mut hits = Vec::new();
            let Item::Msg(m) = msg("b", true) else { unreachable!() };
            let m = Msg { sending, ticks, body, ..m };
            ctx.run_ui(input, |ui| match &m.body {
                Body::File { name, size, state, .. } => file_card(ui, egui::Id::new("file"), &m, name, size, state, &mut hits),
                _ => meta_row(ui, egui::Id::new("meta"), &m, None, &mut hits),
            })
            .shapes
        };
        let bars = |shapes: &[egui::epaint::ClippedShape], fill: Color32| {
            let mut v = Vec::new();
            shapes.iter().for_each(|s| flat(&s.shape, &mut v));
            v.into_iter().filter(|r| r.fill == fill && r.rect.height() < 4.0).map(|r| r.rect).collect::<Vec<_>>()
        };
        let time = |shapes: &[egui::epaint::ClippedShape]| texts(shapes).into_iter().find(|t| t.0 == "10:00").expect("the time is drawn").1;
        let word = || Body::Text("b".into());
        let (going, landed) = (draw(true, 0, word()), draw(false, 1, word()));
        assert_eq!(time(&going), time(&landed), "victim: one who sends a letter and sees its row jump the moment it lands");
        assert_eq!(bars(&going, c(C::Line)).iter().map(|r| r.width()).collect::<Vec<_>>(), [TICK_W], "a letter on its way");
        assert!(bars(&landed, c(C::Line)).is_empty(), "and none once it has landed");
        let file = |state: FileState| Body::File { name: "a.zip".into(), size: String::new(), state, caption: String::new() };
        let track = eravon_ui::palette::mix(c(C::Tone), c(C::Accent), 0.28);
        let sizes = |shapes: &[egui::epaint::ClippedShape]| bars(shapes, track).iter().map(|r| r.size()).collect::<Vec<_>>();
        assert_eq!(sizes(&draw(false, 0, file(FileState::Moving(true, "...".into())))), [eravon_ui::mark::TRACK], "a file whose share is not known yet");
        assert!(sizes(&draw(false, 0, file(FileState::Going(true, 40)))).is_empty(), "a known share keeps its ring");
    }

    #[test]
    fn the_card_keeps_its_height_however_far_the_page_is_scrolled() {
        const PAD: f32 = 24.0;
        let laid = |foot: f32, window: f32, head: f32| {
            let ctx = egui::Context::default();
            let _ = eravon_ui::skin::dress(&ctx);
            (0..8)
                .map(|i| {
                    let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(820.0, window))), time: Some(1.0 + f64::from(i) * 0.5), ..Default::default() };
                    if i > 1 {
                        input.events = vec![egui::Event::PointerMoved(pos2(400.0, 20.0)), egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -4_000.0), phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::default() }];
                    }
                    let mut got = (0.0, 0.0, 0.0);
                    let _ = ctx.run_ui(input, |ui| {
                        let out = host_page(ui, |ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            ui.add_space(head);
                            let h = ui.vertical(|ui| room(ui, foot)).inner;
                            ui.allocate_exact_size(vec2(200.0, h), Sense::hover());
                            ui.add_space(PAD);
                            h
                        });
                        got = (out.inner, (out.content_size.y - out.inner_rect.height()).max(0.0), out.state.offset.y);
                    });
                    got
                })
                .collect::<Vec<(f32, f32, f32)>>()
        };
        for (what, foot, window, head, over) in [("no room asked for under it", 0.0, 800.0, 120.0, PAD), ("the page's own", PAD, 800.0, 120.0, 0.0), ("a window lower than the card", PAD, 300.0, 120.0, 120.0 + MIN_H + PAD - 300.0)] {
            let seen = laid(foot, window, head);
            let last = seen[seen.len() - 1];
            assert!(seen[2..].iter().all(|s| (s.0 - last.0).abs() < 0.5 && (s.1 - last.1).abs() < 0.5), "victim: a reader who scrolls the page and never meets its end, {what}: {seen:?}");
            assert!((last.1 - over).abs() < 1.0 && (last.1 - last.2).abs() < 0.5, "{what}: the page goes {} past the window, {over} looked for: {seen:?}", last.1);
        }
        assert_eq!(laid(PAD, 800.0, 120.0)[7].1, 0.0, "victim: a reader whose whole page moves under the letters");
    }

    #[test]
    fn the_card_opened_from_a_tab_scrolled_down_is_as_high_as_from_its_top() {
        const PAD: f32 = 24.0;
        let laid = |window: f32, before: usize| {
            let ctx = egui::Context::default();
            let _ = eravon_ui::skin::dress(&ctx);
            (0..before + 8)
                .map(|i| {
                    let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(820.0, window))), time: Some(1.0 + i as f64 * 0.5), ..Default::default() };
                    if i < before && i > 1 {
                        input.events = vec![egui::Event::PointerMoved(pos2(400.0, 20.0)), egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -600.0), phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::default() }];
                    }
                    let mut got = (0.0, 0.0, 0.0);
                    let _ = ctx.run_ui(input, |ui| {
                        let out = host_page(ui, |ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            ui.add_space(120.0);
                            let h = if i < before { 3_000.0 } else { ui.vertical(|ui| room(ui, PAD)).inner };
                            ui.allocate_exact_size(vec2(200.0, h), Sense::hover());
                            ui.add_space(PAD);
                            h
                        });
                        got = (out.inner, (out.content_size.y - out.inner_rect.height()).max(0.0), out.state.offset.y);
                    });
                    got
                })
                .collect::<Vec<(f32, f32, f32)>>()
        };
        for window in [800.0, 300.0] {
            let (top, down) = (laid(window, 0), laid(window, 5));
            assert!(down[4].2 > 400.0, "the other tab was scrolled down: {down:?}");
            let still = top[7];
            assert!(down[5..].iter().all(|s| (s.0 - still.0).abs() < 0.5 && (s.1 - still.1).abs() < 0.5), "victim: a reader who comes from a tab he had scrolled and finds the letters under the window's edge: {still:?} and {:?}", &down[5..]);
        }
    }

    #[test]
    fn a_letter_just_sent_is_scrolled_into_sight_with_the_line_under_it() {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let mut at = 0.0;
        let mut seen = |n: usize, entered: Option<u64>, events: Vec<egui::Event>, frames: usize| {
            let mut out = Vec::new();
            for k in 0..frames {
                at += 0.05;
                let mut draft = String::new();
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(820.0, 480.0))), time: Some(at), predicted_dt: 0.05, events: if k == 0 { events.clone() } else { Vec::new() }, ..Default::default() };
                let letter = |i: usize| {
                    let Item::Msg(m) = msg(&format!("line {i}"), true) else { unreachable!() };
                    Item::Msg(Msg { seq: i as u64, at: format!("09:{i:02}"), pickable: false, ..m })
                };
                let shown = ctx.run_ui(input, |ui| {
                    let foot = Some(Foot::Compose { draft: &mut draft, hint: "", attach_tip: "", send_tip: "", attached: None, locate: None, hide: None });
                    let view = View { id: egui::Id::new("chat-sent"), lines: Vec::new(), line: 0, members: Vec::new(), muted: None, more_tip: None, items: (0..n).map(letter).collect(), picking: false, block: None, foot, empty: String::new(), below: "{0}".into(), height: 480.0, moves: Moves { entered: entered.map(|s| (format!("line {}", n - 1), s)), ..Moves::default() } };
                    let _ = card(ui, view);
                });
                out = shown.shapes.iter().filter_map(|c| match &c.shape { egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect(), c.clip_rect)), _ => None }).collect::<Vec<_>>();
            }
            out
        };
        let _ = seen(12, None, Vec::new(), 10);
        let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, 300.0), phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::NONE };
        let up = seen(12, None, vec![egui::Event::PointerMoved(pos2(400.0, 200.0)), wheel], 20);
        assert!(!up.iter().any(|(w, r, clip)| w == "09:11" && clip.contains_rect(*r)), "the one reading further up has left the end");
        for (n, stamp) in [(13, 1), (14, 2), (15, 3)] {
            let now = seen(n, Some(stamp), Vec::new(), 40);
            for words in [format!("line {}", n - 1), format!("09:{:02}", n - 1)] {
                let (_, r, clip) = now.iter().find(|(w, _, _)| *w == words).expect("drawn");
                assert!(clip.contains_rect(*r), "victim: one who sends a letter and sees neither it nor whether it was delivered: {words} at {r:?} in {clip:?}");
            }
        }
    }

    #[test]
    fn letters_from_others_sit_left_after_the_avatar_mine_sit_right_and_the_input_row_holds_the_card_bottom() {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let mut draft = String::new();
        let mut frame = Rect::NOTHING;
        let mut shapes = Vec::new();
        let id = egui::Id::new("chat-test");
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(820.0, 640.0))), ..Default::default() };
            let out = ctx.run_ui(input, |ui| {
                frame = ui.available_rect_before_wrap();
                let rows = vec![
                    Dated { day: "12 月 7 日".into(), item: msg("a", false) },
                    Dated { day: "12 月 7 日".into(), item: msg("b", true) },
                ];
                let view = View {
                    id,
                    lines: vec![LineCell { label: "全体".into(), unread: 2 }, LineCell { label: "判官".into(), unread: 0 }],
                    line: 0,
                    members: Vec::new(),
                    muted: Some((false, "静音".into())),
                    more_tip: Some("更多".into()),
                    items: arrange(rows, None, "新消息"),
                    picking: false,
                    block: None,
                    foot: Some(Foot::Compose { draft: &mut draft, hint: "发消息", attach_tip: "添加文件", send_tip: "发送", attached: None, locate: None, hide: None }),
                    empty: String::new(),
                    below: "{0} 条新消息".into(),
                    height: frame.height(),
                    moves: Moves::default(),
                };
                let _ = card(ui, view);
            });
            shapes = out.shapes;
        }
        let mut rects = Vec::new();
        for s in &shapes {
            flat(&s.shape, &mut rects);
        }
        let mine: Vec<&egui::epaint::RectShape> = rects.iter().filter(|r| r.fill == c(C::Accent) && r.corner_radius.se == BUBBLE_TIP as u8).collect();
        let theirs: Vec<&egui::epaint::RectShape> = rects.iter().filter(|r| r.fill == c(C::Tone) && r.corner_radius.nw == BUBBLE_TIP as u8).collect();
        assert_eq!((mine.len(), theirs.len()), (1, 1), "victim: a member who cannot tell whose letter is whose; bubbles drawn: mine {}, theirs {}", mine.len(), theirs.len());
        let right_gap = frame.right() - mine[0].rect.right();
        assert!((18.0..=34.0).contains(&right_gap), "victim: a member whose own letters do not hug the right side: gap {right_gap}");
        let left_gap = theirs[0].rect.left() - frame.left();
        assert!((20.0 + AV_L + 10.0 - 1.0..=20.0 + AV_L + 10.0 + 4.0).contains(&left_gap), "victim: a member whose others' letters do not sit after the avatar on the left: gap {left_gap}");
        let field = rects.iter().find(|r| r.fill == c(C::Tone) && r.corner_radius.nw == 19).expect("the input field was laid");
        let under = frame.bottom() - field.rect.bottom();
        assert!((11.0..=13.0).contains(&under), "victim: a member whose input row floats above the card bottom: {under} left under it");
        assert!(ctx.read_response(id.with("draft")).is_some(), "the input field takes typing");
    }

    #[test]
    fn the_stream_has_a_day_pill_per_day_and_the_new_line_before_the_first_unread_letter_from_others() {
        let rows = vec![
            Dated { day: "12 月 7 日".into(), item: msg("a", false) },
            Dated { day: "12 月 7 日".into(), item: msg("b", true) },
            Dated { day: "今天".into(), item: Item::System { text: "判官已加入".into(), warn: false, mark: SysMark::Judge, seq: 0, unread: false, id: String::new(), said: Vec::new() } },
            Dated { day: "今天".into(), item: msg("c", false) },
            Dated { day: "今天".into(), item: msg("d", true) },
            Dated { day: "今天".into(), item: msg("e", false) },
        ];
        let items = arrange(rows, Some("c"), "新消息");
        assert_eq!(order_of(&items), vec!["day", "left", "right", "day", "system", "new", "left", "right", "left"], "victim: one who opens an order with two new letters and cannot see where the new ones begin");
        assert!(matches!(&items[3], Item::Day(d) if d == "今天"));
        let none = arrange(vec![Dated { day: "今天".into(), item: msg("a", false) }], None, "新消息");
        assert_eq!(order_of(&none), vec!["day", "left"], "nothing unread: no new line");
    }

    fn bubble_of(ctx: &egui::Context, moves: Moves, reduced: bool, time: f64) -> (Vec<egui::epaint::RectShape>, f32) {
        eravon_ui::motion::set_reduced(ctx, reduced);
        let mut draft = String::new();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(820.0, 640.0))), time: Some(time), ..Default::default() };
        let out = ctx.run_ui(input, |ui| {
            let rows = vec![Dated { day: "今天".into(), item: msg("a", false) }, Dated { day: "今天".into(), item: msg("b", true) }];
            let view = View {
                id: egui::Id::new("chat-motion"),
                lines: Vec::new(),
                line: 0,
                members: Vec::new(),
                muted: None,
                more_tip: None,
                items: arrange(rows, None, "新消息"),
                picking: false,
                block: None,
                foot: Some(Foot::Compose { draft: &mut draft, hint: "", attach_tip: "", send_tip: "", attached: None, locate: None, hide: None }),
                empty: String::new(),
                below: "{0}".into(),
                height: 600.0,
                moves: moves.clone(),
            };
            let _ = card(ui, view);
        });
        let mut rects = Vec::new();
        for s in &out.shapes {
            flat(&s.shape, &mut rects);
        }
        let mine: Vec<egui::epaint::RectShape> = rects.into_iter().filter(|r| r.corner_radius.se == BUBBLE_TIP as u8 && r.corner_radius.nw == BUBBLE_R as u8).collect();
        let w = mine.first().map_or(0.0, |r| r.rect.width());
        (mine, w)
    }

    #[test]
    fn the_letter_just_sent_springs_from_its_corner_only_while_its_entry_is_new_and_fades_alone_when_motion_is_reduced() {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let (_, still) = bubble_of(&ctx, Moves::default(), false, 1.0);
        let (_, still2) = bubble_of(&ctx, Moves::default(), false, 2.0);
        assert!(still > 0.0 && (still - still2).abs() < 0.01, "with no entry the bubble is drawn at its size");
        let moves = Moves { entered: Some(("b".into(), 1)), ..Moves::default() };
        let (_, first) = bubble_of(&ctx, moves.clone(), false, 3.0);
        assert!(first < still * 0.9, "victim: one whose sent letter lands with no motion at all: drawn {first} against {still}");
        let (_, settled) = bubble_of(&ctx, moves.clone(), false, 4.0);
        let (_, settled2) = bubble_of(&ctx, moves, false, 5.0);
        assert!((settled - still).abs() < 0.5 && (settled2 - still).abs() < 0.5, "an entry plays once and then stays at rest: {settled}, {settled2} against {still}");
        let _ = bubble_of(&ctx, Moves { entered: Some(("b".into(), 2)), ..Moves::default() }, true, 6.0);
        let (calm_rects, calm) = bubble_of(&ctx, Moves { entered: Some(("b".into(), 2)), ..Moves::default() }, true, 6.0 + f64::from(eravon_ui::tokens::FAST) / 2.0);
        assert!((calm - still).abs() < 0.5, "victim: one who asked the system for less motion and still sees the bubble scale: {calm} against {still}");
        assert!(calm_rects.iter().all(|r| r.fill.a() < c(C::Accent).a()), "with less motion the entry only fades in");
    }

    #[test]
    fn the_unread_count_sits_after_the_right_edge_the_kit_draws_for_the_last_tab() {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let labels = ["概况", "交付", "记录", "费用", "消息"];
        let mut seen = None;
        for _ in 0..2 {
            let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                let left = ui.cursor().left();
                let base = ui.id().with(("eravon-tabs", "t"));
                let _ = eravon_ui::seg::tabs(ui, "t", &labels, 0);
                let drawn = ui.ctx().read_response(base.with(labels.len() - 1)).map(|r| r.rect.right());
                seen = Some((super::last_tab_right(ui, left, &labels), drawn));
            });
        }
        let (host, kit) = seen.expect("a frame ran");
        let kit = kit.expect("the kit laid the last tab");
        assert!((host - kit).abs() < 0.5, "victim: a member whose unread count is drawn over the last tab's word: host {host}, kit {kit}");
    }

    #[test]
    fn the_two_keys_by_the_clip_answer_only_when_ready_and_a_card_names_the_row_copied() {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let size = vec2(820.0, 640.0);
        let tool = |ready: bool| Some(Tool { tip: String::new(), on: false, ready });
        let mut at = 0.0;
        let mut press = |spot: egui::Pos2, keys: [Option<Tool>; 2], body: Body| {
            let mut draft = String::new();
            let mut hits = Vec::new();
            for down in [None, None, Some(true), Some(false)] {
                at += 0.1;
                let mut events = vec![egui::Event::PointerMoved(spot)];
                events.extend(down.map(|pressed| egui::Event::PointerButton { pos: spot, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }));
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)), time: Some(at), events, ..Default::default() };
                let [locate, hide] = keys.clone();
                let Item::Msg(m) = msg("a", false) else { unreachable!() };
                let _ = ctx.run_ui(input, |ui| {
                    let view = View {
                        id: egui::Id::new("chat-tools"),
                        lines: Vec::new(),
                        line: 0,
                        members: Vec::new(),
                        muted: None,
                        more_tip: None,
                        items: vec![Item::Msg(Msg { pickable: false, body: body.clone(), ..m.clone() })],
                        picking: false,
                        block: None,
                        foot: Some(Foot::Compose { draft: &mut draft, hint: "", attach_tip: "", send_tip: "", attached: None, locate: locate.clone(), hide: hide.clone() }),
                        empty: String::new(),
                        below: "{0}".into(),
                        height: size.y,
                        moves: Moves::default(),
                    };
                    hits.extend(card(ui, view).into_iter().filter(|h| !matches!(h, Hit::Seen(_))));
                });
            }
            hits
        };
        let words = || Body::Text("a".into());
        let key = |n: f32| pos2(8.0 + 12.0 + n * (KEY_ROUND + 8.0) + KEY_ROUND / 2.0, size.y - 8.0 - 12.0 - 2.0 - KEY_ROUND / 2.0);
        assert_eq!(press(key(1.0), [tool(true), tool(true)], words()), [Hit::Locate]);
        assert_eq!(press(key(2.0), [tool(true), tool(true)], words()), [Hit::Hide]);
        assert_eq!(press(key(1.0), [None, tool(true)], words()), [Hit::Hide], "a seat with no address key has the hide key next to the clip");
        assert!(press(key(1.0), [tool(false), tool(false)], words()).is_empty() && press(key(2.0), [tool(false), tool(false)], words()).is_empty(), "victim: a buyer who presses a grey key before any judge has accepted");
        let place = |copy: bool| Body::Place(Place { title: "收货地址".into(), rows: vec![("收货人".into(), "林小满".into()), ("手机号".into(), "+86 138 0013 8000".into())], copy_all: copy.then(|| "复制全部".into()), was: None });
        let mut found = Vec::new();
        for y in 0..70 {
            let spot = pos2(8.0 + 20.0 + AV_L + 10.0 + PLACE_W - 14.0 - 9.0, size.y - 60.0 - f32::from(y as u8) * 6.0);
            found.extend(press(spot, [None, None], place(true)));
            assert!(press(spot, [None, None], place(false)).iter().all(|h| !matches!(h, Hit::CopyRow(..) | Hit::CopyAll(_))), "the buyer's own card has nothing to copy");
        }
        for want in [Hit::CopyAll("a".into()), Hit::CopyRow("a".into(), 0), Hit::CopyRow("a".into(), 1)] {
            assert!(found.contains(&want), "victim: a seller who cannot copy one line of the address into a courier form: {want:?} not among {found:?}");
        }
    }
}
