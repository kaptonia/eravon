mod common;

use app::action::Action as Fam;
use app::house::handset::{self, Hand, Start};
use app::secret::Secret;
use eravon_literals::json::read;
use std::sync::Arc;

const PASSWORD: &str = "a whole machine backup 42";

fn settle(h: &mut Hand) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let t = h.turn(common::now_ms());
        let flying = !h.shell.tasks.flying().is_empty();
        if (!t.wake_ms.is_some_and(|w| w <= 100) && !flying) || std::time::Instant::now() >= until {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn family(h: &mut Hand, json: &str) {
    let got = h.family_in(&read(json.as_bytes()).expect("json")).expect("a buyer action");
    assert!(!matches!(got, app::action::Applied::Trouble(_)), "{json}: {got:?}");
    settle(h);
}


#[test]
fn a_backup_made_in_the_seller_seat_lands_the_phone_on_the_buyer_home() {
    let r = common::root("seat");
    let wake: handset::Wake = Arc::new(|| {});
    let start = Start { home: r.join("home").display().to_string(), data: Some(r.join("data").display().to_string()), lang: None, url: None, now_ms: common::now_ms(), open: std::sync::Arc::new(|_: &str| Ok(())) };
    let mut h = handset::boot(&start, wake).expect("boot");
    family(&mut h, &format!(r#"{{"do":"SetPin","pin":"{}","again":"{}"}}"#, common::PIN, common::PIN));
    family(&mut h, &format!(r#"{{"do":"ImportIdentity","words":"{}","label":"t"}}"#, common::WORDS));
    assert_eq!(h.shell.settings.role, app::roles::Role::Grantee, "a words import starts in the buyer seat");

    let sw = app::action::apply_settled(&mut h.shell, Fam::SwitchRole { to: app::roles::Role::Author });
    assert!(!matches!(sw, app::action::Applied::Trouble(_)), "{sw:?}");
    assert_eq!(h.shell.settings.role, app::roles::Role::Author, "the desktop side of the test sits in the seller seat");
    let dir = r.join("out").display().to_string();
    let made = app::action::apply_settled(&mut h.shell, Fam::ExportBackup { pin: Secret::of(common::PIN), password: Secret::of(PASSWORD), again: Secret::of(PASSWORD), dir });
    assert!(!matches!(made, app::action::Applied::Trouble(_)), "{made:?}");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while h.shell.backup_made.is_none() && std::time::Instant::now() < until {
        let _ = h.shell.drain_at(0.0);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let path = h.shell.backup_made.as_ref().map(|(p, _)| p.clone()).expect("the backup is written while the seller seat is current");

    settle(&mut h);
    assert_eq!(h.shell.settings.role, app::roles::Role::Grantee, "the next turn puts the phone back in the buyer seat");

    let got = h.family_in(&read(format!(r#"{{"do":"RestoreBackup","path":"{path}","password":"{PASSWORD}","how":"settings","pin":"{}"}}"#, common::PIN).as_bytes()).expect("json")).expect("a buyer action");
    assert!(!matches!(got, app::action::Applied::Trouble(_)), "{got:?}");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while h.shell.vault_said.is_none() && std::time::Instant::now() < until {
        let _ = h.shell.drain_at(0.0);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(matches!(h.shell.vault_said, Some(app::action::Applied::BackupRestored(_))), "{:?}", h.shell.vault_said);
    assert_eq!(h.shell.settings.role, app::roles::Role::Author, "the restore brings back the seller seat the backup was made in");
    settle(&mut h);
    assert_eq!(h.shell.settings.role, app::roles::Role::Grantee, "the phone lands in the buyer seat");
    assert_eq!(h.shell.desk.seat(), app::house::shell::Seat::Buyer);
    assert_eq!(app::house::routing::now(&h.shell).name(), app::nav::HOME_NAME, "on the buyer home");
    let _ = std::fs::remove_dir_all(&r);
}
