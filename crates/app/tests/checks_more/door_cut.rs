use app::action::{apply, Action, Applied};
use app::shell::Shell;
use eravon_cli::door::{Reply, Request};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const PIN: &str = "27618394";

struct Bench {
    root: PathBuf,
    machine: PathBuf,
    here: PathBuf,
    address: String,
}

impl Bench {
    fn new(tag: &str) -> (Bench, Shell) {
        let base = if std::env::temp_dir().as_os_str().len() <= 40 { std::env::temp_dir() } else { PathBuf::from("/tmp") };
        let root = base.join(format!("zkcut-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let data = root.join("d");
        std::fs::create_dir_all(&data).expect("a data folder on a short path");
        // SAFETY: a door test runs alone in its own child process on one test thread and sets this before anything reads the environment.
        unsafe { std::env::set_var(eravon_os::DATA_VAR, &data) };
        super::vault_open();
        let machine = app::home::machine_dir().expect("machine");
        std::fs::create_dir_all(&machine).expect("machine");
        let machine = std::fs::canonicalize(&machine).expect("machine");
        let ctx = eravon_ui::egui::Context::default();
        let mut shell = Shell::boot(eravon_ui::skin::dress(&ctx));
        shell.reread_vault();
        answers!(apply(&mut shell, Action::SetCliDesktop { on: true }), Applied::CliDesktopSet(true));
        let home = root.join("h");
        let address = super::seated(&mut shell, &home).hex();
        opened(&mut shell, &home);
        shell.drain();
        let (here, _) = eravon_os::machine::here().expect("the machine folder");
        settle(&mut shell);
        (Bench { root, machine, here, address }, shell)
    }

    fn place(&self) -> PathBuf {
        eravon_cli::door::place(&self.here, &self.machine)
    }

    fn ask(&self, verb: &str, args: &[(&str, &str)]) -> Request {
        Request { verb: verb.into(), home: self.machine.display().to_string(), args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
    }

    fn scan(&self, node: &str, more: &[(&str, &str)]) -> Request {
        let mut args = vec![("now", "1800000000"), ("address", self.address.as_str()), ("endpoint", node), ("scan", "true")];
        args.extend_from_slice(more);
        self.ask("seller-watch", &args)
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn opened(shell: &mut Shell, at: &Path) {
    super::seated(shell, at);
    let o = apply(shell, Action::OpenHome { root: at.display().to_string() });
    assert!(matches!(o, Applied::Homed { mode: app::lock::Mode::Writer, .. }), "{o:?}");
}

fn send(place: &Path, bytes: Vec<u8>) -> std::thread::JoinHandle<Option<Vec<u8>>> {
    let place = place.to_path_buf();
    std::thread::spawn(move || {
        let mut s = eravon_os::door::connect(&place).ok()?;
        eravon_cli::door::put(&mut s, &bytes).ok()?;
        eravon_cli::door::take(&mut s).ok()
    })
}

fn served(shell: &mut Shell, h: std::thread::JoinHandle<Option<Vec<u8>>>) -> Option<Reply> {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !h.is_finished() && std::time::Instant::now() < until {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    h.join().ok().flatten().and_then(|b| Reply::of_bytes(&b))
}

fn settle(shell: &mut Shell) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    shell.drain();
    while !shell.tasks.flying().is_empty() && std::time::Instant::now() < until {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn until(shell: &mut Shell, done: impl Fn(&Shell) -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !done(shell) && std::time::Instant::now() < end {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

static LET_GO: AtomicBool = AtomicBool::new(false);
fn held_node(_method: &str) -> Option<String> {
    while !LET_GO.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    Some("HTTP 500 Internal Server Error".to_string())
}

fn begun(shell: &mut Shell, b: &Bench, q: &Request) -> std::thread::JoinHandle<Option<Vec<u8>>> {
    let h = send(&b.place(), q.to_bytes());
    until(shell, |s| s.door_doing.is_some() && s.tasks.in_flight(app::task::Kind::Door));
    assert!(shell.door_doing.is_some(), "it runs, held by the node");
    h
}

fn told(h: std::thread::JoinHandle<Option<Vec<u8>>>) -> Option<Reply> {
    h.join().ok().flatten().and_then(|x| Reply::of_bytes(&x))
}

fn maybe_sent(r: &Option<Reply>, verb: &str) -> bool {
    matches!(r, Some(Reply::Refused { code, tail, network: true, en, .. }) if code == app::fault::Known::OutcomeLost.as_str() && tail.starts_with(verb) && tail.contains("wallet-tx") && en.contains("may already have been done or sent"))
}

fn own_answer(r: &Option<Reply>) -> bool {
    matches!(r, Some(Reply::Answered { body }) if body.contains("\"ok\":"))
}

#[test]
fn a_send_begun_when_the_command_line_is_taken_off_the_desktop_gets_its_own_answer_before_the_door_shuts() {
    if super::alone_in(module_path!(), "a_send_begun_when_the_command_line_is_taken_off_the_desktop_gets_its_own_answer_before_the_door_shuts") {
        return;
    }
    let (b, mut shell) = Bench::new("off");
    let node = super::rpc_node(held_node);
    let h = begun(&mut shell, &b, &b.scan(&node, &[("send", "true")]));
    answers!(apply(&mut shell, Action::SetCliDesktop { on: false }), Applied::CliDesktopSet(false));
    for _ in 0..20 {
        shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!h.is_finished() && shell.door.is_some(), "victim: a script told the desktop closed while its payment goes out, that pays again");
    LET_GO.store(true, Ordering::SeqCst);
    let r = served(&mut shell, h);
    assert!(own_answer(&r), "the verb's own answer: {r:?}");
    settle(&mut shell);
    assert!(shell.door.is_none() && eravon_os::door::connect(&b.place()).is_err(), "then the door is shut");
}

#[test]
fn a_send_begun_when_the_desktop_locks_is_told_it_may_have_gone_out_and_one_that_reads_that_it_closed() {
    if super::alone_in(module_path!(), "a_send_begun_when_the_desktop_locks_is_told_it_may_have_gone_out_and_one_that_reads_that_it_closed") {
        return;
    }
    let (b, mut shell) = Bench::new("lock");
    let node = super::rpc_node(held_node);
    let h = begun(&mut shell, &b, &b.scan(&node, &[]));
    let _ = apply(&mut shell, Action::Lock);
    assert_eq!(served(&mut shell, h), Some(Reply::Closed), "a reading cut off changed nothing");
    LET_GO.store(true, Ordering::SeqCst);
    settle(&mut shell);
    LET_GO.store(false, Ordering::SeqCst);
    answers!(app::action::apply_settled(&mut shell, Action::Unlock { pin: PIN.into() }), Applied::Unlocked);
    settle(&mut shell);
    let h = begun(&mut shell, &b, &b.scan(&node, &[("send", "true")]));
    let _ = apply(&mut shell, Action::Lock);
    let r = served(&mut shell, h);
    assert!(maybe_sent(&r, "seller-watch"), "victim: an agent told only that the desktop closed, that pays again: {r:?}");
    LET_GO.store(true, Ordering::SeqCst);
}

#[test]
fn a_send_begun_when_the_desktop_quits_is_told_it_may_have_gone_out() {
    if super::alone_in(module_path!(), "a_send_begun_when_the_desktop_quits_is_told_it_may_have_gone_out") {
        return;
    }
    let (b, mut shell) = Bench::new("quit");
    let node = super::rpc_node(held_node);
    let h = begun(&mut shell, &b, &b.scan(&node, &[("send", "true")]));
    let letting = std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(300));
        LET_GO.store(true, Ordering::SeqCst);
    });
    let _ = apply(&mut shell, Action::Quit);
    let r = told(h);
    assert!(maybe_sent(&r, "seller-watch"), "quitting waits for nothing either: {r:?}");
    let _ = letting.join();
}

#[test]
fn an_approved_send_whose_command_still_waits_is_told_the_same_when_the_desktop_locks() {
    if super::alone_in(module_path!(), "an_approved_send_whose_command_still_waits_is_told_the_same_when_the_desktop_locks") {
        return;
    }
    let (b, mut shell) = Bench::new("approved");
    answers!(apply(&mut shell, Action::SetCliAnchor { to: app::machine::CliAnchor::Queue }), Applied::CliAnchorSet(app::machine::CliAnchor::Queue));
    let node = super::rpc_node(held_node);
    let h = send(&b.place(), b.scan(&node, &[("send", "true"), ("wait", "600")]).to_bytes());
    until(&mut shell, |s| app::house::approve::awaiting(s).is_some());
    app::house::approve::approve(&mut shell);
    assert!(shell.tasks.in_flight(app::task::Kind::Door), "approved: it runs");
    let ran = shell.tasks.landings(app::task::Kind::Door);
    let _ = apply(&mut shell, Action::Lock);
    let r = served(&mut shell, h);
    assert!(maybe_sent(&r, "seller-watch"), "victim: one whose approved payment is said not to have run: {r:?}");
    LET_GO.store(true, Ordering::SeqCst);
    settle(&mut shell);
    answers!(app::action::apply_settled(&mut shell, Action::Unlock { pin: PIN.into() }), Applied::Unlocked);
    settle(&mut shell);
    assert_eq!((app::house::approve::queued(&shell), shell.tasks.landings(app::task::Kind::Door)), (0, ran + 1), "it ran once and is not run again");
}

#[test]
fn what_a_verb_cut_off_is_said_to_be_follows_its_own_table_row() {
    let cut = |v: &str, a: &[(&str, &str)]| app::own::door_cut(v, &a.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>());
    let look = |v: &str, a: &[(&str, &str)]| cut(v, a).look.map(|w| w.en).unwrap_or_default();
    let sent = [("send", "true")];
    assert!(cut("buyer-list", &[]).reads && cut("buyer-pay", &[]).reads, "nothing signed, nothing written");
    for (verb, at) in [("buyer-pay", "wallet-tx"), ("seller-claim", "wallet-tx"), ("buyer-wallet-former-move", "wallet-tx"), ("buyer-link-pay", "buyer-list"), ("buyer-message-evidence", "the order's evidence")] {
        let said = cut(verb, &sent);
        assert!(!said.reads && look(verb, &sent).contains(at), "{verb}: {said:?}; victim: one sent to look where it is not");
    }
    assert!(!cut("seller-offer-sign", &[]).reads && !cut("seller-settings-zone", &[]).reads && !cut("buyer-list", &[("out", "x")]).reads, "what signs or writes is not said to be undone");
    assert_eq!(cut("a-verb-added-later", &[]), app::door::Cut::default(), "not known to be a reading");
}

#[test]
fn a_window_that_only_reads_takes_the_turn_once_the_other_program_is_done() {
    if super::alone_in(module_path!(), "a_window_that_only_reads_takes_the_turn_once_the_other_program_is_done") {
        return;
    }
    let (b, mut shell) = Bench::new("turn");
    let mode = |s: &Shell| s.lock.as_ref().map(|l| l.mode());
    assert_eq!(mode(&shell), Some(app::lock::Mode::Writer));
    assert!(!app::action::pen_again(&mut shell), "one that writes has nothing to take");
    shell.lock = None;
    let other = app::lock::take(shell.home.as_ref().expect("a home")).expect("the other program's turn");
    let root = b.root.join("h");
    let opened = apply(&mut shell, Action::OpenHome { root: root.display().to_string() });
    assert!(matches!(opened, Applied::Homed { mode: app::lock::Mode::Reader, .. }), "{opened:?}");
    settle(&mut shell);
    assert!(!app::action::pen_again(&mut shell) && mode(&shell) == Some(app::lock::Mode::Reader), "the other is still at it");
    drop(other);
    assert!(app::action::pen_again(&mut shell) && mode(&shell) == Some(app::lock::Mode::Writer), "victim: one who opened the window while a command ran, and could not write until it was started again");
    settle(&mut shell);
    assert!(shell.unlocked() && shell.door.is_some(), "and the door opens again with it");
}
