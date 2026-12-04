use eravon_ui::egui;

const W: f32 = 1180.0;
const H: f32 = 760.0;
const PIN: &str = "27618394";

fn shell_on_mainnet(ctx: &egui::Context, root: &std::path::Path, tag: &str) -> app::shell::Shell {
    let mut shell = app::shell::Shell::boot(eravon_ui::skin::dress(ctx));
    let home = app::home::Home::open_or_create(&root.join(tag)).expect("a home");
    shell.lock = Some(app::lock::take(&home).expect("the lock"));
    shell.settings = app::settings::Settings::read(&home).expect("the settings");
    shell.home = Some(home);
    if app::register::now_row_listed().expect("the register").is_none() {
        let k = app::key::generate().expect("a fresh key");
        app::register::change(|reg| app::identity::add_existing(reg, &k, app::roles::Role::Author, false, "")).expect("an identity");
    }
    assert!(shell.refresh_anchor().expect("the key reads back"), "the key is in the vault");
    shell
}

#[test]
fn one_press_of_next_on_the_network_step_lands_test_mode_and_turns_the_page() {
    let root = std::env::temp_dir().join(format!("ev-wiz-net-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("machine")).expect("the machine directory");
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &root) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(root.join("machine")), user_home: None });
    app::keybox::set_pin(PIN).expect("the vault opens in this process");
    let mut failed: Vec<String> = Vec::new();
    for (tag, landed) in [("fresh", false), ("landed", true)] {
        let ctx = egui::Context::default();
        let shell = shell_on_mainnet(&ctx, &root, tag);
        let (shell, [before, after]) = app::window::probe_wizard_network_next(&ctx, shell, true, landed, W, H);
        let test = shell.settings.test_mode();
        if before != "Network" || after != "Role" || !test {
            failed.push(format!("victim: a new user who picks test mode and presses Next once sees the next step, with the home in test mode ({tag}): {before} -> {after}, test mode {test}"));
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(failed.is_empty(), "{failed:#?}");
}
