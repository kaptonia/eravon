use super::*;

const FADE: f32 = 10.0;

#[derive(Clone, Copy)]
pub(super) struct Held {
    at: egui::Pos2,
    w: f32,
}

fn height_id(id: &str) -> egui::Id {
    egui::Id::new(("eravon-pinned-head", id))
}

pub(super) fn reserve(ui: &mut egui::Ui, id: &str) -> Held {
    let h = ui.ctx().data(|d| d.get_temp::<f32>(height_id(id))).unwrap_or(tk::S6 * 2.0);
    let held = Held { at: ui.cursor().min, w: ui.available_width() };
    ui.allocate_space(egui::vec2(held.w, h));
    held
}

pub(super) fn draw<R>(ui: &mut egui::Ui, id: &str, held: Held, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let view = ui.clip_rect();
    let was = ui.ctx().data(|d| d.get_temp::<f32>(height_id(id)));
    let top = held.at.y.max(view.top() + tk::S3);
    let full = egui::Rect::from_min_max(egui::pos2(held.at.x, top), egui::pos2(held.at.x + held.w, top + was.unwrap_or(0.0)));
    if top > held.at.y + 0.5 {
        let band = egui::Rect::from_min_max(view.min, egui::pos2(view.right(), full.bottom()));
        let cover = ui.interact(band, height_id(id).with("band"), egui::Sense::click());
        eravon_ui::hand::sink(ui.ctx(), cover.id);
        let ground = c(C::Ground);
        let p = ui.painter().with_clip_rect(view);
        p.rect_filled(band, 0.0, ground);
        let page = egui::Rect::from_min_max(egui::pos2(view.left(), view.top() - eravon_ui::tokens::TOOLBAR_H), view.max);
        eravon_ui::material::ground_tint(&ui.painter().with_clip_rect(band), page);
        let mut fade = egui::Mesh::default();
        for (q, ink) in [(egui::pos2(band.left(), band.bottom()), ground), (egui::pos2(band.right(), band.bottom()), ground), (egui::pos2(band.right(), band.bottom() + FADE), ground.gamma_multiply(0.0)), (egui::pos2(band.left(), band.bottom() + FADE), ground.gamma_multiply(0.0))] {
            fade.colored_vertex(q, ink);
        }
        fade.add_triangle(0, 1, 2);
        fade.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(fade));
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(full.min, egui::pos2(full.right(), view.bottom().max(top)))).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(view);
    child.spacing_mut().item_spacing.y = tk::BLOCK_GAP;
    let got = add(&mut child);
    let h = child.min_rect().height();
    if was.is_none_or(|w| (w - h).abs() > 0.5) {
        ui.ctx().data_mut(|d| d.insert_temp(height_id(id), h));
        ui.ctx().request_discard("the pinned head's height");
    }
    got
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Seen {
        title: f32,
        tab: egui::Pos2,
        picked: bool,
        under: bool,
    }

    fn walk(ctx: &egui::Context, off: f32, press: Option<egui::Pos2>) -> Seen {
        let mut seen = Seen { title: 0.0, tab: egui::Pos2::ZERO, picked: false, under: false };
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 500.0));
        let steps: Vec<Vec<egui::Event>> = match press {
            None => vec![Vec::new(), Vec::new(), Vec::new()],
            Some(p) => {
                let key = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
                vec![vec![egui::Event::PointerMoved(p)], vec![key(true)], vec![key(false)]]
            }
        };
        for events in steps {
            let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
                let page = egui::Rect::from_min_size(egui::pos2(0.0, -off), egui::vec2(screen.width(), 4000.0));
                let mut long = ui.new_child(egui::UiBuilder::new().max_rect(page).layout(egui::Layout::top_down(egui::Align::Min)));
                long.set_clip_rect(screen);
                {
                    let ui = &mut long;
                    ui.add_space(tk::S3);
                    let held = reserve(ui, "t");
                    for i in 0..60 {
                        seen.under |= ui.add_sized([700.0, 24.0], egui::Button::new(format!("row {i}"))).clicked();
                    }
                    seen.picked |= draw(ui, "t", held, |ui| {
                        seen.title = ui.label("title").rect.center().y;
                        let r = ui.button("tab");
                        seen.tab = r.rect.center();
                        r.clicked()
                    });
                }
            });
        }
        seen
    }

    #[test]
    fn the_head_of_a_long_page_stays_in_sight_and_takes_its_own_presses() {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let _ = walk(&ctx, 0.0, None);
        let top = walk(&ctx, 0.0, None);
        let down = walk(&ctx, 700.0, None);
        assert!((top.title - down.title).abs() < 1.0 && (top.tab.y - down.tab.y).abs() < 1.0, "victim: a seller filling in a long product page who has to scroll all the way up to reach Publish or another tab: {} {}", top.title, down.title);
        let hit = walk(&ctx, 700.0, Some(down.tab));
        assert!(hit.picked && !hit.under, "a press on the head goes to the head, not to what lies under it");
        let beside = walk(&ctx, 700.0, Some(egui::pos2(down.tab.x + 300.0, down.tab.y)));
        assert!(!beside.picked && !beside.under, "a press beside its keys presses nothing hidden");
    }
}
