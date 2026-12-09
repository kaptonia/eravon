use super::pdf::{mm, rgb, Doc, Face, Fonts, Op, Rgb, PAGE_H};

pub fn ink() -> Rgb {
    rgb(0x1c1b19)
}
pub fn ink2() -> Rgb {
    rgb(0x6b675f)
}
pub fn ink3() -> Rgb {
    rgb(0x9c978e)
}
pub fn accent() -> Rgb {
    rgb(0x2e5b47)
}
fn pager() -> Rgb {
    rgb(0x8f8a81)
}

fn top() -> f32 {
    mm(24.0)
}
fn bottom() -> f32 {
    PAGE_H - mm(22.0)
}
pub fn left() -> f32 {
    mm(20.0)
}
pub fn width() -> f32 {
    mm(170.0)
}
pub fn label_w() -> f32 {
    mm(40.0)
}

pub const BODY: f32 = 9.4;
pub const BODY_LH: f32 = 9.4 * 1.58;
pub const MONO: f32 = 7.7;
pub const HASH: f32 = 7.3;
pub const SMALL: f32 = 8.0;

#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub face: Face,
    pub size: f32,
    pub ink: Rgb,
    pub spacing: f32,
}

impl Style {
    pub fn body() -> Style {
        Style { face: Face::Regular, size: BODY, ink: ink(), spacing: 0.0 }
    }
    pub fn label() -> Style {
        Style { ink: ink2(), ..Style::body() }
    }
    pub fn mono() -> Style {
        Style { face: Face::Mono, size: MONO, ink: ink(), spacing: 0.0 }
    }
    pub fn hash() -> Style {
        Style { face: Face::Mono, size: HASH, ink: ink3(), spacing: 0.0 }
    }
    pub fn faint() -> Style {
        Style { face: Face::Regular, size: SMALL, ink: ink3(), spacing: 0.0 }
    }
    pub fn ok() -> Style {
        Style { face: Face::Medium, ink: accent(), ..Style::body() }
    }
}

#[derive(Clone, Debug)]
pub enum Bit {
    Text(String, Style),
    Check(Rgb, f32),
}

#[derive(Clone, Debug)]
pub struct Para {
    pub bits: Vec<Bit>,
    pub lh: f32,
}

impl Para {
    pub fn of(text: &str, st: Style) -> Para {
        Para { bits: vec![Bit::Text(text.to_string(), st)], lh: (st.size * 1.58).max(BODY_LH * st.size / BODY) }
    }
    pub fn body(text: &str) -> Para {
        Para::of(text, Style::body())
    }
    pub fn mono(text: &str) -> Para {
        Para { bits: vec![Bit::Text(text.to_string(), Style::mono())], lh: BODY_LH }
    }
    pub fn faint(text: &str) -> Para {
        Para { bits: vec![Bit::Text(text.to_string(), Style::faint())], lh: SMALL * 1.5 }
    }
    pub fn checked(text: &str) -> Para {
        Para { bits: vec![Bit::Check(accent(), mm(2.6)), Bit::Text(text.to_string(), Style::ok())], lh: BODY_LH }
    }
    pub fn with(mut self, b: Bit) -> Para {
        self.bits.push(b);
        self
    }
}

#[derive(Clone, Debug, Default)]
pub struct Cell {
    pub paras: Vec<Para>,
    pub right: bool,
}

impl Cell {
    pub fn of(p: Para) -> Cell {
        Cell { paras: vec![p], right: false }
    }
    pub fn text(s: &str) -> Cell {
        Cell::of(Para::body(s))
    }
    pub fn label(s: &str) -> Cell {
        Cell::of(Para::of(s, Style::label()))
    }
    pub fn mono(s: &str) -> Cell {
        Cell::of(Para::mono(s))
    }
    pub fn figure(s: &str) -> Cell {
        Cell { paras: vec![Para::body(s)], right: true }
    }
    pub fn empty() -> Cell {
        Cell::default()
    }
    pub fn note(mut self, s: &str) -> Cell {
        self.paras.push(Para::faint(s));
        self
    }
    pub fn right(mut self) -> Cell {
        self.right = true;
        self
    }
    pub fn strong(mut self) -> Cell {
        for p in &mut self.paras {
            for b in &mut p.bits {
                if let Bit::Text(_, st) = b {
                    st.face = Face::Strong;
                    st.ink = ink();
                }
            }
        }
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Plain,
    Total,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub cells: Vec<Cell>,
    pub kind: Kind,
    pub hash: Option<String>,
}

impl Row {
    pub fn of(cells: Vec<Cell>) -> Row {
        Row { cells, kind: Kind::Plain, hash: None }
    }
    pub fn total(cells: Vec<Cell>) -> Row {
        Row { cells, kind: Kind::Total, hash: None }
    }
    pub fn hashed(mut self, h: &str) -> Row {
        self.hash = Some(h.to_string());
        self
    }
}

#[derive(Clone, Debug)]
enum Piece {
    Text(String, Style, f32),
    Space(f32),
    Check(Rgb, f32),
}

impl Piece {
    fn w(&self) -> f32 {
        match self {
            Piece::Text(_, _, w) | Piece::Space(w) => *w,
            Piece::Check(_, s) => *s + mm(0.8),
        }
    }
}

fn numeric(t: &str) -> bool {
    t.bytes().any(|b| b.is_ascii_digit()) && t.bytes().all(|b| b.is_ascii_digit() || matches!(b, b',' | b'.' | b'-' | b'+'))
}

fn breaks_alone(c: char) -> bool {
    matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x20000..=0x2FFFF)
}

pub struct Flow {
    pub doc: Doc,
    pub y: f32,
    fresh: bool,
}

impl Flow {
    pub fn new() -> Result<Flow, String> {
        Ok(Flow { doc: Doc::new(Fonts::load()?), y: top(), fresh: true })
    }

    fn at(&self) -> usize {
        self.doc.pages.len() - 1
    }

    pub fn ensure(&mut self, h: f32) -> bool {
        if self.y + h > bottom() && !self.fresh {
            self.doc.new_page();
            self.y = top();
            self.fresh = true;
            return true;
        }
        false
    }

    pub fn gap(&mut self, h: f32) {
        if !self.fresh {
            self.y += h;
        }
    }

    fn mark(&mut self) {
        self.fresh = false;
    }

    pub fn text(&mut self, st: Style, x: f32, baseline: f32, s: &str) -> f32 {
        let p = self.at();
        self.doc.text_on(p, st.face, st.size, st.spacing, x, baseline, st.ink, s)
    }

    pub fn measure(&self, st: Style, s: &str) -> f32 {
        self.doc.width(st.face, st.size, st.spacing, s)
    }

    pub fn rule(&mut self, x1: f32, x2: f32, w: f32, hex: u32) {
        let p = self.at();
        let y = self.y;
        self.doc.pages[p].ops.push(Op::Line { x1, y1: y, x2, y2: y, width: w, ink: rgb(hex) });
    }

    fn pieces(&self, p: &Para) -> Vec<Piece> {
        let mut out = Vec::new();
        for b in &p.bits {
            match b {
                Bit::Check(c, s) => out.push(Piece::Check(*c, *s)),
                Bit::Text(t, st) => {
                    let mut word = String::new();
                    let flush = |word: &mut String, out: &mut Vec<Piece>| {
                        if !word.is_empty() {
                            let w = self.measure(*st, word);
                            out.push(Piece::Text(std::mem::take(word), *st, w));
                        }
                    };
                    for c in t.chars() {
                        if c == ' ' {
                            flush(&mut word, &mut out);
                            out.push(Piece::Space(self.measure(*st, " ")));
                        } else if breaks_alone(c) {
                            flush(&mut word, &mut out);
                            let s = c.to_string();
                            let w = self.measure(*st, &s);
                            out.push(Piece::Text(s, *st, w));
                        } else {
                            word.push(c);
                        }
                    }
                    flush(&mut word, &mut out);
                }
            }
        }
        out
    }

    fn split_long(&self, t: &str, st: Style, room: f32) -> Vec<Piece> {
        let mut out = Vec::new();
        let mut cur = String::new();
        for c in t.chars() {
            let mut next = cur.clone();
            next.push(c);
            if !cur.is_empty() && self.measure(st, &next) > room {
                let w = self.measure(st, &cur);
                out.push(Piece::Text(std::mem::take(&mut cur), st, w));
                cur.push(c);
            } else {
                cur = next;
            }
        }
        if !cur.is_empty() {
            let w = self.measure(st, &cur);
            out.push(Piece::Text(cur, st, w));
        }
        out
    }

    fn lines(&self, p: &Para, room: f32) -> Vec<Vec<Piece>> {
        let mut lines: Vec<Vec<Piece>> = vec![Vec::new()];
        let mut used = 0.0f32;
        let mut queue: std::collections::VecDeque<Piece> = self.pieces(p).into();
        while let Some(pc) = queue.pop_front() {
            let w = pc.w();
            let line = lines.last_mut().expect("至少一行");
            if matches!(pc, Piece::Space(..)) && line.is_empty() {
                continue;
            }
            if used + w <= room + 0.01 {
                used += w;
                line.push(pc);
                continue;
            }
            if !line.is_empty() {
                while matches!(line.last(), Some(Piece::Space(..))) {
                    line.pop();
                }
                lines.push(Vec::new());
                used = 0.0;
                if matches!(pc, Piece::Space(..)) {
                    continue;
                }
            }
            if let Piece::Text(t, st, _) = &pc {
                if w > room && !numeric(t) {
                    let parts = self.split_long(t, *st, room);
                    if parts.len() > 1 {
                        for part in parts.into_iter().rev() {
                            queue.push_front(part);
                        }
                        continue;
                    }
                }
            }
            used = w;
            lines.last_mut().expect("刚推").push(pc);
        }
        if let Some(l) = lines.last_mut() {
            while matches!(l.last(), Some(Piece::Space(..))) {
                l.pop();
            }
        }
        lines
    }

    fn line_w(l: &[Piece]) -> f32 {
        l.iter().map(Piece::w).sum()
    }

    fn draw_line(&mut self, l: &[Piece], x: f32, top: f32, lh: f32) {
        let mut at = x;
        for pc in l {
            match pc {
                Piece::Text(t, st, w) => {
                    let base = top + lh / 2.0 + st.size * 0.35;
                    self.text(*st, at, base, t);
                    at += *w;
                }
                Piece::Space(w) => at += *w,
                Piece::Check(c, s) => {
                    let p = self.at();
                    self.doc.pages[p].ops.push(Op::Check { x: at, y: top + lh / 2.0 - *s * 0.55, size: *s, ink: *c });
                    at += pc.w();
                }
            }
        }
    }

    pub fn cell_h(&self, c: &Cell, room: f32) -> f32 {
        c.paras.iter().map(|p| self.lines(p, room).len() as f32 * p.lh).sum()
    }

    fn draw_cell(&mut self, c: &Cell, x: f32, room: f32, top: f32) {
        let mut y = top;
        for p in &c.paras {
            for l in self.lines(p, room) {
                let lx = if c.right { x + room - Self::line_w(&l) } else { x };
                self.draw_line(&l, lx, y, p.lh);
                y += p.lh;
            }
        }
    }

    pub fn para(&mut self, p: &Para, x: f32, room: f32) {
        for l in self.lines(p, room) {
            self.ensure(p.lh);
            let y = self.y;
            self.draw_line(&l, x, y, p.lh);
            self.y += p.lh;
            self.mark();
        }
    }

    pub fn prose(&mut self, text: &str, size: f32, lh: f32, gap: f32) {
        let st = Style { size, ..Style::body() };
        let mut first = true;
        for part in text.split('\n') {
            let part = part.trim_end();
            if part.is_empty() {
                continue;
            }
            if !first {
                self.gap(gap);
            }
            first = false;
            self.para(&Para { bits: vec![Bit::Text(part.to_string(), st)], lh }, left(), width());
        }
    }

    pub fn note(&mut self, s: &str) {
        self.gap(mm(2.4));
        self.para(&Para::faint(s), left(), width());
    }

    pub fn masthead(&mut self, title: &str, meta: &[String]) {
        let brand = Style { face: Face::MonoBold, size: 30.0, ink: ink(), spacing: -0.3 };
        self.text(brand, left(), self.y + 24.0, crate::app_name::APP_NAME);
        self.y += 30.0 + mm(3.6);
        let dt = Style { face: Face::Strong, size: 15.0, ink: ink(), spacing: 15.0 * 0.14 };
        self.text(dt, left(), self.y + 15.0, title);
        self.y += 15.0 * 1.4 + mm(4.0);
        let st = Style { size: 8.8, ink: ink2(), ..Style::body() };
        let mut x = left();
        for m in meta.iter().filter(|m| !m.is_empty()) {
            let w = self.text(st, x, self.y + 9.0, m);
            x += w + mm(6.0);
        }
        self.y += 8.8 * 1.58;
        self.mark();
    }

    pub fn section(&mut self, no: usize, title: &str, first: bool) {
        self.gap(mm(if first { 9.0 } else { 13.0 }));
        let lh = 12.0 * 1.3;
        let h = lh + mm(2.2) + mm(30.0);
        if self.ensure(h) {
            self.y += mm(2.0);
        }
        let n = Style { face: Face::MonoBold, size: 8.4, ink: accent(), spacing: 0.17 };
        let num = format!("{no:02}");
        let base = self.y + lh / 2.0 + 12.0 * 0.35;
        let w = self.text(n, left(), base, &num);
        let t = Style { face: Face::Strong, size: 12.0, ink: ink(), spacing: 12.0 * 0.04 };
        self.text(t, left() + w + mm(3.2), base, title);
        self.y += lh + mm(2.2);
        self.rule(left(), left() + width(), 0.5, 0xb9b3a9);
        self.mark();
    }

    pub fn sub(&mut self, title: &str) {
        self.gap(mm(6.0));
        let lh = 9.0 * 1.58;
        self.ensure(lh + mm(12.0));
        let st = Style { face: Face::Strong, size: 9.0, ink: ink(), spacing: 9.0 * 0.06 };
        let base = self.y + lh / 2.0 + 9.0 * 0.35;
        self.text(st, left(), base, title);
        self.y += lh;
        self.mark();
    }

    pub fn list(&mut self, items: &[String]) {
        self.gap(mm(2.4));
        let n = Style { face: Face::MonoBold, size: 7.6, ink: accent(), spacing: 0.0 };
        for (i, it) in items.iter().enumerate() {
            let p = Para::body(it);
            let lines = self.lines(&p, width() - mm(6.0));
            self.ensure(p.lh);
            let base = self.y + p.lh / 2.0 + 7.6 * 0.35;
            self.text(n, left(), base, &format!("{:02}", i + 1));
            for l in lines {
                self.ensure(p.lh);
                let y = self.y;
                self.draw_line(&l, left() + mm(6.0), y, p.lh);
                self.y += p.lh;
            }
            self.y += mm(1.6);
            self.mark();
        }
    }

    fn widths(cols: &[f32]) -> Vec<f32> {
        let fixed: f32 = cols.iter().filter(|w| **w > 0.0).sum();
        let rest = cols.iter().filter(|w| **w <= 0.0).count().max(1) as f32;
        cols.iter().map(|w| if *w > 0.0 { *w } else { ((width() - fixed) / rest).max(mm(10.0)) }).collect()
    }

    fn head_cells(ws: &[f32], head: &[(String, bool)]) -> Vec<(Cell, f32)> {
        let st = Style { face: Face::Medium, size: 7.6, ink: ink3(), spacing: 7.6 * 0.04 };
        head.iter()
            .enumerate()
            .map(|(i, (t, right))| {
                let room = ws.get(i).copied().unwrap_or(0.0) - if i + 1 < ws.len() { mm(3.0) } else { 0.0 };
                (Cell { paras: vec![Para { bits: vec![Bit::Text(t.clone(), st)], lh: 7.6 * 1.58 }], right: *right }, room.max(1.0))
            })
            .collect()
    }

    fn head_h(&self, ws: &[f32], head: &[(String, bool)]) -> f32 {
        let body = Self::head_cells(ws, head).iter().map(|(c, room)| self.cell_h(c, *room)).fold(7.6 * 1.58, f32::max);
        mm(2.6) + body + mm(1.6)
    }

    fn head_row(&mut self, ws: &[f32], head: &[(String, bool)]) {
        let h = self.head_h(ws, head);
        let top = self.y + mm(2.6);
        let mut x = left();
        for (i, (c, room)) in Self::head_cells(ws, head).iter().enumerate() {
            self.draw_cell(c, x, *room, top);
            x += ws.get(i).copied().unwrap_or(0.0);
        }
        self.y += h;
        self.rule(left(), left() + width(), 0.35, 0xd6d1c8);
        self.mark();
    }

    fn widest_number(&self, c: &Cell) -> f32 {
        c.paras.iter().flat_map(|p| self.pieces(p)).filter_map(|pc| match pc {
            Piece::Text(t, _, w) if numeric(&t) => Some(w),
            _ => None,
        }).fold(0.0, f32::max)
    }

    fn fitted(&self, cols: &[f32], rows: &[Row]) -> Vec<f32> {
        let mut ws = Self::widths(cols);
        let n = ws.len();
        for i in 0..n {
            let pad = if i + 1 < n { mm(3.0) } else { 0.0 };
            let short = rows.iter().filter_map(|r| r.cells.get(i)).map(|c| self.widest_number(c)).fold(0.0, f32::max) + pad - ws[i];
            if short <= 0.0 {
                continue;
            }
            let flex: Vec<usize> = (0..n).filter(|j| *j != i && cols[*j] <= 0.0).collect();
            let give: Vec<usize> = if flex.is_empty() { (0..n).filter(|j| *j != i).collect() } else { flex };
            let spare: f32 = give.iter().map(|j| (ws[*j] - mm(10.0)).max(0.0)).sum();
            let take = short.min(spare);
            if take <= 0.0 {
                continue;
            }
            for j in &give {
                let s = (ws[*j] - mm(10.0)).max(0.0);
                ws[*j] -= take * s / spare;
            }
            ws[i] += take;
        }
        ws
    }

    pub fn table(&mut self, cols: &[f32], head: Option<&[(String, bool)]>, rows: &[Row]) {
        let ws = self.fitted(cols, rows);
        let room = |i: usize| ws[i] - if i + 1 < ws.len() { mm(3.0) } else { 0.0 };
        if let Some(h) = head {
            let hh = self.head_h(&ws, h);
            self.ensure(hh + mm(12.0));
            self.head_row(&ws, h);
        }
        for r in rows {
            let pad_top = if r.kind == Kind::Total { mm(2.4) } else { mm(2.0) };
            let pad_bot = if r.hash.is_some() { mm(0.4) } else { mm(2.0) };
            let body: f32 = r.cells.iter().take(ws.len()).enumerate().map(|(i, c)| self.cell_h(c, room(i).max(1.0))).fold(0.0, f32::max).max(BODY_LH);
            let hash_h = if r.hash.is_some() { HASH * 1.58 + mm(2.0) } else { 0.0 };
            let h = pad_top + body + pad_bot + hash_h;
            if self.ensure(h) {
                if let Some(hd) = head {
                    self.head_row(&ws, hd);
                }
            }
            if r.kind == Kind::Total {
                self.rule(left(), left() + width(), 0.5, 0xb9b3a9);
            }
            let top = self.y + pad_top;
            let mut x = left();
            for (i, c) in r.cells.iter().enumerate() {
                if i >= ws.len() {
                    break;
                }
                self.draw_cell(c, x, room(i).max(1.0), top);
                x += ws[i];
            }
            self.y += pad_top + body + pad_bot;
            if let Some(hx) = &r.hash {
                let p = Para { bits: vec![Bit::Text(hx.clone(), Style::hash())], lh: HASH * 1.58 };
                let y = self.y;
                for l in self.lines(&p, width()) {
                    self.draw_line(&l, left(), y, p.lh);
                }
                self.y += HASH * 1.58 + mm(2.0);
            }
            if r.kind == Kind::Plain {
                self.rule(left(), left() + width(), 0.3, 0xece9e3);
            }
            self.mark();
        }
    }

    pub fn kv(&mut self, rows: Vec<(String, Cell)>) {
        let rows: Vec<Row> = rows.into_iter().map(|(k, v)| Row::of(vec![Cell::label(&k), v])).collect();
        self.table(&[label_w(), 0.0], None, &rows);
    }

    pub fn close(mut self, running: &str, foot: &str) -> Doc {
        let n = self.doc.pages.len();
        let brand = Style { face: Face::MonoBold, size: 9.0, ink: ink(), spacing: 0.0 };
        let run = Style { face: Face::Regular, size: 7.6, ink: pager(), spacing: 0.0 };
        let fst = Style { face: Face::Mono, size: 6.8, ink: pager(), spacing: 0.0 };
        let pst = Style { face: Face::Mono, size: 7.0, ink: pager(), spacing: 0.0 };
        for i in 0..n {
            if i > 0 {
                let base = top() - mm(5.0);
                self.doc.text_on(i, brand.face, brand.size, 0.0, left(), base, brand.ink, crate::app_name::APP_NAME);
                let w = self.doc.width(run.face, run.size, 0.0, running);
                self.doc.text_on(i, run.face, run.size, 0.0, left() + width() - w, base, run.ink, running);
            }
            let base = bottom() + mm(5.0) + 6.8;
            self.doc.text_on(i, fst.face, fst.size, 0.0, left(), base, fst.ink, foot);
            let pg = format!("{} / {n}", i + 1);
            let w = self.doc.width(pst.face, pst.size, 0.0, &pg);
            self.doc.text_on(i, pst.face, pst.size, 0.0, left() + width() - w, base, pst.ink, &pg);
        }
        self.doc
    }
}
