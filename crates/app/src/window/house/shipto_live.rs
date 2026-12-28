use super::shipto::{cells_of, form_grid, send_body};
use crate::house::i18n::{t, Key};
use crate::house::shipto::{Form, Sheet, SheetRow};
use eravon_shipto::{places, Address, Field, Tongue};
use eravon_ui::egui;

fn ctx() -> egui::Context {
    let c = egui::Context::default();
    let _ = eravon_ui::skin::dress(&c);
    c
}

fn frame(c: &egui::Context, now: f64, events: Vec<egui::Event>, draw: &mut dyn FnMut(&mut egui::Ui)) -> egui::FullOutput {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(980.0, 900.0));
    c.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(now), events, focused: true, ..Default::default() }, |root| {
        egui::CentralPanel::default().show_inside(root, |ui| draw(ui));
    })
}

fn at(out: &egui::FullOutput, word: &str) -> Option<egui::Rect> {
    crate::window::faces::texts_of(out).iter().find(|d| d.text == word).map(|d| d.rect)
}

fn form(country: &str) -> Form {
    let mut a = Address::blank(country);
    a.label = "家".into();
    a.name = "林小满".into();
    a.phone = "138 0013 8000".into();
    a.line1 = "科苑南路 88 号".into();
    a.city = "深圳市".into();
    Form { was: None, address: a, default: true, held_default: true, tried: false, said: None, for_order: None }
}

#[test]
fn changing_the_country_moves_what_both_ask_for_and_keeps_its_words_and_the_hand_on_it() {
    crate::house::i18n::set(crate::house::i18n::Lang::Zh);
    let c = ctx();
    let mut f = form("CN");
    let (name, phone) = (t(Key::ShipFieldName), t(Key::ShipFieldPhone));
    for i in 0..4 {
        let _ = frame(&c, f64::from(i) * 0.1, Vec::new(), &mut |ui| form_grid(ui, &mut f));
    }
    let before = frame(&c, 1.0, Vec::new(), &mut |ui| form_grid(ui, &mut f));
    let cell = at(&before, "林小满").expect("the name typed is drawn").center();
    for (now, down) in [(1.1, true), (1.2, false)] {
        let _ = frame(&c, now, vec![egui::Event::PointerMoved(cell), egui::Event::PointerButton { pos: cell, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() }], &mut |ui| form_grid(ui, &mut f));
    }
    let held = c.memory(|m| m.focused()).expect("the name has the hand on it");
    f.address.move_to("DE");
    let first = frame(&c, 1.3, Vec::new(), &mut |ui| form_grid(ui, &mut f));
    assert_eq!(at(&first, &name), at(&before, &name), "what both ask for does not jump");
    assert_eq!(at(&first, &phone), at(&before, &phone));
    assert_eq!(c.memory(|m| m.focused()), Some(held), "victim: a buyer thrown out of the field by a change of country");
    let last = frame(&c, 3.0, Vec::new(), &mut |ui| form_grid(ui, &mut f));
    for kept in ["家", "林小满", "138 0013 8000", "科苑南路 88 号"] {
        assert!(at(&last, kept).is_some(), "victim: a buyer who types it all again: {kept}");
    }
    assert!(at(&last, "深圳市").is_none() && f.address.region.is_empty(), "a town of the other country is not left standing");
    assert!(at(&last, "+49").is_some());
}

#[test]
fn with_motion_reduced_the_first_frame_after_a_change_of_country_is_the_last() {
    crate::house::i18n::set(crate::house::i18n::Lang::Zh);
    let c = ctx();
    eravon_ui::motion::set_reduced(&c, true);
    let mut f = form("CN");
    for i in 0..4 {
        let _ = frame(&c, f64::from(i) * 0.1, Vec::new(), &mut |ui| form_grid(ui, &mut f));
    }
    f.address.move_to("AE");
    let words = |o: &egui::FullOutput| crate::window::faces::texts_of(o).iter().filter(|d| !d.text.is_empty()).map(|d| (d.text.clone(), d.rect)).collect::<Vec<_>>();
    let first = words(&frame(&c, 1.0, Vec::new(), &mut |ui| form_grid(ui, &mut f)));
    let later = words(&frame(&c, 3.0, Vec::new(), &mut |ui| form_grid(ui, &mut f)));
    assert_eq!(first, later, "victim: a person whom movement on the screen makes ill");
}

#[test]
fn picking_another_address_changes_the_words_and_nothing_moves() {
    crate::house::i18n::set(crate::house::i18n::Lang::Zh);
    let row = |label: &str, text: String| SheetRow { label: label.into(), name: "林".into(), town: "深圳".into(), country: "CN".into(), default: false, text };
    let long: String = (0..30).map(|i| format!("\n第 {i} 行 Note: x")).collect();
    let mut s = Sheet { instance: "0x1".into(), rows: vec![row("家", "收货地址 Shipping address\n收货人 Name: 林小满".into()), row("办公室", format!("收货地址 Shipping address{long}"))], pick: 0, replaces_at: None, said: None };
    let c = ctx();
    let mut heights = Vec::new();
    let mut spots = Vec::new();
    for i in 0..12 {
        if i == 6 {
            s.pick = 1;
        }
        let mut h = 0.0;
        let out = frame(&c, f64::from(i) * 0.05, Vec::new(), &mut |ui| {
            let top = ui.cursor().top();
            let _ = send_body(ui, &mut s, ("0x12…34", true));
            h = ui.cursor().top() - top;
        });
        if i >= 3 {
            heights.push(h);
            spots.push((at(&out, "办公室"), at(&out, &t(Key::PlCands)), at(&out, &t(Key::MsgAgentTo))));
        }
        if i == 6 {
            let shown: String = crate::window::faces::texts_of(&out).iter().map(|d| d.text.clone()).collect();
            assert!(shown.contains("第 0 行") && !shown.contains("林小满"), "the words change in the frame they are picked in");
        }
    }
    assert!(heights.windows(2).all(|w| w[0] == w[1]) && spots.windows(2).all(|w| w[0] == w[1]), "victim: a buyer comparing two addresses while the window jumps at each press: {heights:?}");
}

#[test]
fn every_country_has_a_name_and_every_field_a_word_in_every_tongue() {
    use crate::lang::{speaking, Tongue as T};
    for (t, own) in [(T::Zh, Tongue::Zh), (T::En, Tongue::En), (T::Es, Tongue::Es), (T::Ar, Tongue::Ar), (T::Fr, Tongue::Fr), (T::Id, Tongue::Id)] {
        speaking(t, || {
            assert_eq!(crate::house::shipto::tongue(), own);
            for l in eravon_shipto::Label::ALL {
                let w = crate::house::shipto::label(l);
                assert!(!w.is_empty() && !w.contains(':') && !w.contains('\n'), "{l:?}: {w}");
            }
            let of = |l| crate::house::shipto::label(l);
            match t {
                T::Zh => assert_eq!([of(eravon_shipto::Label::Zip), crate::house::shipto::tab_word()], ["邮编", "收货地址"]),
                T::En => assert_eq!([of(eravon_shipto::Label::Zip), crate::house::shipto::tab_word()], ["ZIP code", "Shipping addresses"]),
                _ => {}
            }
            for code in places::codes() {
                let a = { let mut a = form(code).address; a.city = "x".into(); a };
                let text = crate::house::shipto::text(&a, true);
                assert_eq!(eravon_shipto::read(&text).map(|s| (s.country, s.line1, s.phone)), Some((code.to_string(), a.line1.clone(), a.whole_phone())), "victim: a seller handed an address that does not read back: {text}");
            }
        });
    }
}

#[test]
fn a_form_shows_the_fields_of_its_country_two_or_three_to_a_line() {
    let words = |c: &str| cells_of(&form(c)).into_iter().map(|(f, n)| format!("{}{n}", f.word())).collect::<Vec<_>>().join(" ");
    assert_eq!(words("CN"), "label3 country3 name3 phone3 region2 city2 district2 line16 line26 postcode2 customsId2 note2");
    assert_eq!(words("AE"), "label3 country3 name3 phone3 region3 district3 line16 line26 customsId3 note3");
    assert_eq!(words("DE"), "label3 country3 name3 phone3 line16 line26 postcode3 city3 customsId3 note3");
    let mut f = form("US");
    f.tried = true;
    f.address.postcode = "941".into();
    assert_eq!((f.why(Field::Postcode), f.why(Field::Region), f.why(Field::Name)), (Some(crate::house::i18n::filln(Key::ShipForm, &["94103"])), Some(t(Key::ShipRequired)), None));
}
