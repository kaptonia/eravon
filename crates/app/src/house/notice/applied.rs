use super::Notice;
use crate::action::Applied;
use crate::lang::{fill1, fill2, t, Key};

pub struct Typed<'a> {
    pub new_label: &'a str,
    pub deleting: Option<String>,
    pub home_seen: &'a mut String,
}

pub fn of_applied(sh: &crate::shell::Shell, a: &Applied, typed: Typed<'_>) -> Option<Notice> {
    first_seat_dropped(a);
    let id_name = |id: &str| sh.identities.as_ref().and_then(|reg| reg.find(id)).map(id_name).unwrap_or_else(|| t(Key::Unnamed).to_string());
    let note = |s: String| Some(Notice::note(s));
    match a {
        Applied::Shown(_) | Applied::House(_) | Applied::SeatKept(_) | Applied::ChainsListed(_) | Applied::ChainRemoved { .. } | Applied::CliPassAdded { .. } | Applied::Consented { .. } => None,
        Applied::CliPassDropped { .. } => note(t(Key::SaidCliPassDropped).to_string()),
        Applied::Started(_) => None,
        Applied::Refused(k) => Some(Notice::bad(fill1(Key::SaidInFlight, t(crate::house::sync::task_key(*k))))),
        Applied::Stopped(r) => note(fill1(Key::SaidReaped, &r.joined.to_string())),
        Applied::Seated(r) => note(fill1(Key::SaidSeated, t(id_seat_key(*r)))),
        Applied::Identities(_) | Applied::FreshWords | Applied::WordsShown | Applied::WordsHidden => None,
        Applied::Unlocked | Applied::LockedUp => None,
        Applied::PinChanged => note(t(Key::SaidPinChanged).to_string()),
        Applied::AutoLockSet { on: true, secs } => note(fill1(Key::SaidAutoLockOn, &(secs / 60).to_string())),
        Applied::AutoLockSet { on: false, .. } => note(t(Key::SaidAutoLockOff).to_string()),
        Applied::PrimarySet { id } => note(fill1(Key::SaidPrimarySet, &id_name(id))),
        Applied::BackupRestored(done) => note(done.aside.iter().fold(backup_restored(&done.summary), |said, at| format!("{said}; {}", fill1(Key::SaidOldDataAside, &at.display().to_string())))),
        Applied::KeyboxReset => note(t(Key::SaidKeyboxReset).to_string()),
        Applied::MachineAside { to, .. } => note(fill1(Key::SaidMachineAside, to)),
        Applied::Recovered => note(t(Key::SaidRecovered).to_string()),
        Applied::FreshDropped => None,
        Applied::IdentityMade { restored, id, .. } => {
            let name = if typed.new_label.trim().is_empty() { id_name(id) } else { typed.new_label.trim().to_string() };
            note(if *restored { t(Key::SaidKeyRestoredPlain).to_string() } else { fill1(Key::SaidIdentityMade, &name) })
        }
        Applied::IdentityNamed { label: name, .. } => {
            if name.is_empty() {
                note(t(Key::SaidNameCleared).to_string())
            } else {
                note(fill1(Key::SaidRenamed, name))
            }
        }
        Applied::IdentitySwitched { id } => note(fill1(Key::SaidIdentitySwitched, &id_name(id))),
        Applied::IdentityKept { .. } => None,
        Applied::IdentityDeleted { .. } => note(fill1(Key::SaidIdentityDeleted, &typed.deleting.unwrap_or_else(|| t(Key::Unnamed).to_string()))),
        Applied::KeyBackedUp { path, .. } => note(fill1(Key::SaidKeyBackedUp, &eravon_ui::width::file_name(path))),
        Applied::Migrated { root } => note(fill1(Key::SaidMigrated, root)),
        Applied::Homed { root, .. } if sh.home_fresh && !root.trim().is_empty() => {
            *typed.home_seen = root.clone();
            note(fill1(Key::SaidHomeFresh, root))
        }
        Applied::Homed { root, mode } => note(homed(typed.home_seen, root, mode.writable()).unwrap_or_else(|| fill2(Key::SaidHomed, &eravon_ui::width::file_name(root), t(Key::NoteReader)))),
        Applied::Endpoints(n) => note(fill1(Key::SaidEndpoints, &n.to_string())),
        Applied::LogAsks(_) => None,
        Applied::RestMode(on) => note(t(if *on { Key::SaidRestOn } else { Key::SaidRestOff }).to_string()),
        Applied::RestAdded { base } => note(fill1(Key::SaidRestAdded, &eravon_net::sayable(base))),
        Applied::RestKeyed { base } => note(fill1(Key::SaidRestKeyed, &eravon_net::sayable(base))),
        Applied::RestRemoved { .. } => note(t(Key::SaidRestRemoved).to_string()),
        Applied::LogIndexAdded { url, .. } => note(fill1(Key::SaidLogIndexAdded, &eravon_net::sayable(url))),
        Applied::LogIndexRemoved { .. } => note(t(Key::SaidLogIndexRemoved).to_string()),
        Applied::Spoken(l) => note(fill1(Key::SaidLang, l.label())),
        Applied::Zoned(z) => note(zoned(*z)),
        Applied::Appeared(a) => note(fill1(Key::SaidAppearance, appearance_label(a))),
        Applied::ProxySet(c) => note(proxy(c)),
        Applied::CliPathRead(_) => None,
        Applied::RefreshEvery(n) => note(refresh_every(*n)),
        Applied::CliAnchorSet(to) => note(fill1(Key::SaidCliAnchor, t(cli_anchor_label(*to)))),
        Applied::Update(crate::update::Did::Shown(at)) => note(fill1(Key::UpdatePackageAt, at)),
        Applied::Update(crate::update::Did::Unmatched(v)) => Some(Notice { next: t(Key::UpdateDeletedSmall).to_string(), ..Notice::bad(fill1(Key::UpdateSumsFailed, &crate::update::shown(*v))) }),
        Applied::Update(_) => None,
        Applied::CliDesktopSet(on) => note(t(if *on { Key::SaidCliDesktopOn } else { Key::SaidCliDesktopOff }).to_string()),
        Applied::CliAloneSet(Some(expires)) => note(fill1(Key::SaidCliAloneOn, &cli_expiry_said(*expires, crate::when::zone()))),
        Applied::CliAloneSet(None) => note(t(Key::SaidCliAloneOff).to_string()),
        Applied::Trouble(_) => None,
    }
}

pub fn backup_restored(s: &crate::backup::Summary) -> String {
    crate::lang::filln(Key::BackupRestoredSaid, &[&s.identities.to_string(), &s.records.to_string()])
}

pub fn homed(seen: &mut String, root: &str, writable: bool) -> Option<String> {
    if !writable {
        return None;
    }
    let same = !seen.is_empty() && std::path::Path::new(seen.as_str()) == std::path::Path::new(root);
    *seen = root.to_string();
    Some(t(if same { Key::HomedWriter } else { Key::HomedNew }).to_string())
}

pub fn zoned(z: crate::when::Zone) -> String {
    t(match z {
        crate::when::Zone::Utc => Key::ZoneSaidUtc,
        crate::when::Zone::System => Key::ZoneSaidLocal,
    })
    .to_string()
}

pub fn proxy(c: &str) -> String {
    t(match c {
        crate::machine::proxy::SYSTEM => Key::ProxySaidSystem,
        crate::machine::proxy::NONE => Key::ProxySaidOff,
        _ => Key::ProxySaidCustom,
    })
    .to_string()
}

pub fn refresh_every(n: u64) -> String {
    if n == 0 { t(Key::RefreshSaidOff).to_string() } else { crate::lang::fill1(Key::RefreshSaidEvery, &n.to_string()) }
}

pub fn appearance_label(a: &str) -> &'static str {
    match a {
        "dark" => t(Key::AppearanceDark),
        "system" => t(Key::ZoneSystem),
        _ => t(Key::AppearanceLight),
    }
}

pub fn cli_anchor_label(c: crate::machine::CliAnchor) -> Key {
    match c {
        crate::machine::CliAnchor::Send => Key::CliAnchorSend,
        crate::machine::CliAnchor::Queue => Key::CliAnchorQueue,
    }
}

pub fn id_seat_key(r: crate::roles::Role) -> Key {
    match r {
        crate::roles::Role::Author => Key::IdSeatAuthor,
        crate::roles::Role::Grantee => Key::IdSeatGrantee,
    }
}

pub fn cli_expiry_said(expires: Option<u64>, zone: crate::when::Zone) -> String {
    match expires {
        Some(at) => fill1(Key::CliAloneUntil, &crate::when::when_in(zone, at)),
        None => t(Key::CliLastsNever).to_string(),
    }
}

static BUYER_SEAT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn seat_in_use(buyer: bool) {
    BUYER_SEAT.store(buyer, std::sync::atomic::Ordering::Relaxed);
}

pub fn id_name(r: &crate::identity::Row) -> String {
    use crate::roles::Role;
    let seat = if BUYER_SEAT.load(std::sync::atomic::Ordering::Relaxed) { Role::Grantee } else { Role::Author };
    id_name_of(&r.label, name_order(crate::house::i18n::is_phone(), seat).iter().find_map(|s| r.current(*s)))
}

pub fn address_now(r: &crate::identity::Row, seat: crate::roles::Role) -> Option<crate::key::Address> {
    r.current(seat).or_else(|| r.current(seat.other()))
}

pub fn name_order(phone: bool, seat: crate::roles::Role) -> [crate::roles::Role; 2] {
    if phone { name_seats(true) } else { [seat, seat.other()] }
}

fn first_seat_dropped(a: &Applied) {
    if let Applied::IdentityDeleted { id } = a {
        let _ = crate::house::write_global(|g| eravon_vault::firstseat::drop_from(g, id));
    }
}

pub fn name_seats(phone: bool) -> [crate::roles::Role; 2] {
    if phone { [crate::roles::Role::Grantee, crate::roles::Role::Author] } else { crate::roles::Role::ALL }
}

pub fn id_name_of(label: &str, addr: Option<crate::key::Address>) -> String {
    if !label.trim().is_empty() {
        return label.to_string();
    }
    addr.map(|a| eravon_ui::card::short(&a.hex())).unwrap_or_else(|| t(Key::Unnamed).to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_identity_without_a_name_is_called_by_the_key_of_the_seat_in_use() {
        use crate::roles::Role;
        assert_eq!(super::name_order(false, Role::Grantee), [Role::Grantee, Role::Author], "victim: one who only buys, told by the corner of the window to be paid at a seller key they never use");
        assert_eq!(super::name_order(false, Role::Author), [Role::Author, Role::Grantee]);
        assert_eq!(super::name_order(true, Role::Author), super::name_seats(true), "the phone has the buyer seat alone");
    }

    #[test]
    fn a_home_writable_again_and_a_new_home_are_said_apart() {
        let mut seen = "/data/a".to_string();
        assert_eq!(super::homed(&mut seen, "/data/a", true).as_deref(), Some(super::t(super::Key::HomedWriter)));
        assert_eq!(super::homed(&mut seen, "/data/b", true).as_deref(), Some(super::t(super::Key::HomedNew)));
        assert_eq!(super::homed(&mut seen, "/data/b", false), None);
    }

    #[test]
    fn a_change_to_an_empty_folder_says_the_new_folder_by_its_path() {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::find(), missing: Vec::new() });
        sh.home_fresh = true;
        let root = "/data/新的 家";
        let mut seen = String::new();
        let a = crate::action::Applied::Homed { root: root.to_string(), mode: crate::lock::Mode::Writer };
        let n = super::of_applied(&sh, &a, super::Typed { new_label: "", deleting: None, home_seen: &mut seen }).expect("a change of data folder is said");
        assert!(n.head.contains(root), "victim: one who made a new data folder and is told it was made at an empty place: {}", n.head);
        assert_eq!(n.head, super::fill1(super::Key::SaidHomeFresh, root));
        assert!(n.detail.is_empty(), "the path stays in the line itself, not moved into the details");
        sh.home_fresh = false;
        let n = super::of_applied(&sh, &a, super::Typed { new_label: "", deleting: None, home_seen: &mut seen }).expect("said");
        assert!(!n.head.contains("新建"), "a folder already holding a home is not said to be made: {}", n.head);
    }
}
