use app::lang::{t, Key};
use app::window::Walk;

#[test]
fn a_press_on_next_brings_the_first_cell_left_empty_into_sight() {
    let dir = std::env::temp_dir().join(format!("eravon-seek-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = eravon_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(eravon_ui::skin::dress(&ctx));
    let home = app::home::Home::open_or_create(&dir).expect("a home");
    shell.lock = Some(app::lock::take(&home).expect("the lock"));
    shell.home = Some(home);
    let steps = [Walk::Press(t(Key::ChainAddNetwork).to_string()), Walk::Press(t(Key::SetTokensCustom).to_string()), Walk::Wheel(-4000.0), Walk::Press(t(Key::WizardNext).to_string())];
    let said = app::window::probe_walk_sight(&ctx, shell, app::nav::Place::Settings(app::nav::Section::Network), &steps, 1100.0, 460.0);
    let _ = std::fs::remove_dir_all(&dir);
    let first = |i: usize| said[i].iter().any(|x| x == t(Key::SetChainId));
    assert!(first(1) && !first(2), "scrolled past the first row: {:?} THEN {:?}", said[1], said[2]);
    assert!(first(3), "victim: one who presses Next at the foot of the sheet and sees nothing happen, the empty cell being above: {:?}", said[3]);
}
