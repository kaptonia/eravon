use crate::action::{Action, Applied};
use crate::shell::Shell;
use eravon_cli::deskport::{Asked, Port};
use eravon_cli::fault::{Fault as Cf, R};
use eravon_literals::json::Out;

pub fn install() {
    static DESK: Desk = Desk;
    eravon_cli::deskport::install(&DESK);
}

struct Desk;

impl Port for Desk {
    fn act(&self, a: &Asked) -> R<Out> {
        by_data(a)
    }
}

fn down(f: crate::fault::Fault) -> Cf {
    crate::cli_local::refused(&f)
}

fn side_of(seat: eravon_store::vault::Seat) -> eravon_scan::scan::Side {
    match seat {
        eravon_store::vault::Seat::Seller => eravon_scan::scan::Side::Seller,
        eravon_store::vault::Seat::Buyer => eravon_scan::scan::Side::Buyer,
    }
}

fn read_left(shell: &mut Shell, a: &Asked, act: &Action) {
    if let Action::RemoveChain { chain } = act {
        if let Ok(c) = chain.trim().parse::<u64>() {
            shell.desk.sh.on_mut(c).left = Some(eravon_cli::deskops::chain::left_live(&a.data, &a.who, side_of(a.seat), c));
        }
    }
}

fn by_data(a: &Asked) -> R<Out> {
    let act = crate::cli_local::action_of(a)?;
    crate::places::set(crate::places::Places { key_account: crate::places::ACCOUNT.to_string(), machine_dir: Some(std::path::PathBuf::from(&a.data)), user_home: None });
    let mut shell = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
    if !matches!(act, Action::SelfCheck) {
        if let (None, Err(f)) = (&a.passcode, &a.sealed) {
            return Err(f.clone());
        }
        let dir = eravon_vault::store::home_at(&a.data, &a.who).map_err(crate::house::store_fault).map_err(down)?.ok_or_else(|| down(crate::fault::Fault::known(crate::fault::Known::NoHome, a.who.clone())))?;
        let mode = crate::action::chain::open_here(&mut shell, &dir.display().to_string()).map_err(down)?;
        if !mode.writable() && crate::cli_local::pen(&act) {
            let holder = shell.lock.as_ref().map(|l| l.holder().to_string()).unwrap_or_default();
            return Err(Cf::from(eravon_store::fault::Fault::Locked { holder }));
        }
    }
    shell.desk.data = a.data.clone();
    shell.desk.addr = a.who.clone();
    if matches!(act, Action::ChangeHome { .. }) {
        current_key(a)?;
    }
    if act.needs_key() {
        match (a.passcode.as_deref(), &a.sealed) {
            (Some(pin), _) => crate::keybox::unlock(pin).map_err(down)?,
            (None, Ok(true)) => {}
            (None, Err(f)) => return Err(f.clone()),
            (None, Ok(false)) => return Err(Cf::Arg("要 --passcode".into())),
        }
        shell.reread_vault();
        shell.refresh_anchor().map_err(down)?;
    }
    read_left(&mut shell, a, &act);
    let got = crate::cli_local::joined(&act, crate::action::apply(&mut shell, act.clone()));
    let got = crate::cli_local::settle(&mut shell, got);
    crate::cli_local::answer(&shell, a, &got)
}

fn current_key(a: &Asked) -> R<()> {
    let now = crate::register::now_row_listed().map_err(down)?.and_then(|(row, seat)| row.current(seat)).map(|k| k.hex());
    if now.as_deref().is_some_and(|k| k.eq_ignore_ascii_case(a.who.trim())) {
        return Ok(());
    }
    Err(Cf::Down { layer: "desk", token: "E_DOOR_OTHER_KEY".into(), why: a.who.clone() })
}

fn asked_at_desk(shell: &Shell, req: &eravon_cli::door::Request) -> Option<Asked> {
    let (seat, _) = eravon_cli::verbwire::split(&req.verb)?;
    let seat = if seat == eravon_cli::seam::SEAT_BUYER { eravon_store::vault::Seat::Buyer } else { eravon_store::vault::Seat::Seller };
    let who = req.args.iter().find(|(k, _)| k == "address").map(|(_, v)| v.clone()).unwrap_or_else(|| shell.desk.addr.clone());
    let args: Vec<(String, String)> = req.args.iter().filter(|(k, _)| eravon_cli::deskport::FLAGS.contains(&format!("--{k}").as_str())).cloned().collect();
    Some(Asked { seat, verb: req.verb.clone(), data: shell.desk.data.clone(), who, now: crate::house::desk::wall_now(), passcode: None, sealed: Ok(false), args, at_desk: true })
}

fn body(r: R<Out>) -> eravon_cli::door::Reply {
    let v = match r {
        Ok(v) => v,
        Err(f) => eravon_cli::answer::refuse(&f),
    };
    eravon_cli::door::Reply::Answered { body: String::from_utf8_lossy(&eravon_literals::json::write(&v)).into_owned() }
}

pub fn at_desk(shell: &mut Shell, req: &eravon_cli::door::Request, answer: &std::sync::mpsc::Sender<eravon_cli::door::Reply>) -> bool {
    if !eravon_cli::deskport::local_seated(&req.verb) {
        return false;
    }
    let Some(a) = asked_at_desk(shell, req) else { return false };
    if !a.who.eq_ignore_ascii_case(&shell.desk.addr) {
        shell.door_send(answer, body(Err(Cf::Down { layer: "desk", token: "E_DOOR_OTHER_KEY".into(), why: a.who.clone() })));
        return true;
    }
    let act = match crate::cli_local::action_of(&a) {
        Ok(x) => x,
        Err(f) => {
            shell.door_send(answer, body(Err(f)));
            return true;
        }
    };
    match crate::cli_local::joined(&act, crate::action::apply(shell, act.clone())) {
        Applied::Started(kind) => shell.desk.door_local = Some((answer.clone(), a, kind)),
        got => {
            let r = crate::cli_local::answer(shell, &a, &got);
            shell.door_send(answer, body(r));
        }
    }
    true
}

pub fn door_turn(shell: &mut Shell) {
    let Some((answer, a, kind)) = shell.desk.door_local.take() else { return };
    if shell.tasks.in_flight(kind) {
        shell.desk.door_local = Some((answer, a, kind));
        return;
    }
    let r = crate::cli_local::answer(shell, &a, &Applied::Started(kind));
    shell.door_send(&answer, body(r));
}
