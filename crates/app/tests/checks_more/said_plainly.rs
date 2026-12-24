use app::action::{apply, Action, Applied};
use app::lang::{fill1, t, Key};

#[test]
fn faults_told_are_held_up_to_a_bound() {
    let ctx = eravon_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(eravon_ui::skin::dress(&ctx));
    shell.faults.clear();
    let one = |n: usize| app::fault::Fault::known(app::fault::Known::Unreachable, n.to_string());
    for n in 0..app::shell::FAULTS_HELD + 10 {
        shell.faults.push(one(n));
    }
    let told = shell.bound_faults(app::shell::FAULTS_HELD + 5);
    assert_eq!((shell.faults.len(), told), (app::shell::FAULTS_HELD, app::shell::FAULTS_HELD - 5), "the oldest go, the ones not told yet stay");
    assert_eq!(shell.faults.last(), Some(&one(app::shell::FAULTS_HELD + 9)));
    assert_eq!(shell.bound_faults(usize::MAX), usize::MAX);
}

#[test]
fn a_passcode_typed_two_ways_and_a_self_check_say_what_they_are() {
    if super::alone_in(module_path!(), "a_passcode_typed_two_ways_and_a_self_check_say_what_they_are") {
        return;
    }
    super::vault_open();
    let ctx = eravon_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(eravon_ui::skin::dress(&ctx));
    match apply(&mut shell, Action::ChangePin { old: "27618394".into(), pin: "11112222".into(), again: "11112223".into() }) {
        Applied::Trouble(f) => assert_eq!((f.human(), f.next()), (t(Key::FaultWhatPinsDiffer), t(Key::FaultNextPinsDiffer).to_string()), "a passcode, not a password"),
        other => panic!("{other:?}"),
    }
    let mut r = app::probe::run().expect("the self-check");
    r.missing.clear();
    assert_eq!(r.outcome(), t(Key::PlPass));
    r.missing = vec!["mono"];
    assert_eq!(r.outcome(), fill1(Key::SelfCheckLacks, "mono"), "or what it lacks, by name");
}

#[test]
fn a_folder_that_carries_the_machines_mark_is_its_own_machine_folder() {
    let at = std::env::temp_dir().join(format!("er-cli-machine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    let own = at.join("own");
    std::fs::create_dir_all(own.join("orders")).expect("folders");
    let mark = |d: &std::path::Path| std::fs::write(d.join(eravon_seal::writer::MACHINE_FILE), "0".repeat(32)).expect("a mark");
    mark(&at);
    let of = |p: &std::path::Path| eravon_cli::desk::machine_of(p).expect("a machine folder");
    let real = |p: &std::path::Path| std::fs::canonicalize(p).expect("there");
    assert_eq!(of(&own), real(&at), "the one above, as before");
    mark(&own);
    assert_eq!((of(&own), of(&own.join("orders"))), (real(&own), real(&own)), "victim: one who opened the window on a folder of their own and whose command line looked elsewhere for the credential");
    let _ = std::fs::remove_dir_all(&at);
}
