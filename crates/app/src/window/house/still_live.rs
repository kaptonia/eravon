
#[cfg(test)]
mod tests {
    use crate::house::shell::Seat;
    use crate::window::house::windrive::WinDrive;
    use eravon_store::record::Kind;

    const NOW: u64 = 1_765_000_000;
    const PIN: &str = "27618394";

    fn alone(name: &str, flag: &str) -> bool {
        if std::env::var(flag).is_ok() {
            return true;
        }
        let me = std::env::current_exe().expect("this test binary");
        let out = std::process::Command::new(me).args([format!("window::house::still_live::tests::{name}"), format!("--{}", "exact"), "--test-threads=1".to_string()]).env(flag, "1").output().expect("the child runs");
        assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        false
    }

    fn put_goods(data: &str, me: &str) {
        let s = eravon_vault::store::open_write(data, crate::house::seam::WRITER, NOW).expect("writable");
        s.init_identity(me, NOW).expect("in the store");
        let f = |k: &str, v: &str| (k.to_string(), v.to_string());
        for n in 0..3 {
            let id = format!("p-{n:04}");
            s.put(me, Kind::TermsDocument, &format!("terms-{id}-v1"), &[f("termsHash", "0x01")], &[(eravon_goods::goods::PART_TERMS.into(), b"{}".to_vec())], NOW).expect("the terms");
            let fields = [f("title", "p"), f("draft", "false"), f("version", "1"), f("listed", "true"), f("chainId", "1"), f("termsHash", "0x01"), f("termsId", &format!("terms-{id}-v1"))];
            s.put(me, Kind::Product, &id, &fields, &[(eravon_goods::goods::PART_DRAFT.into(), eravon_goods::draft::Draft::default().seal())], NOW).expect("the product");
        }
    }

    #[test]
    fn a_window_with_nothing_under_way_draws_without_opening_a_file_and_the_listener_derives_its_keys_once() {
        use eravon_vault::{identity, places, register, roles::Role};
        if !alone("a_window_with_nothing_under_way_draws_without_opening_a_file_and_the_listener_derives_its_keys_once", "ERAVON_STILL_LIVE") {
            return;
        }
        let nobody = |scheme: &str| vec![format!("{scheme}://127.0.0.1:9")];
        eravon_casepost::table::set_stations(Some(eravon_casepost::table::Stations { directory: nobody("ws"), inbox: nobody("ws"), files: nobody("http") }));
        let root = std::env::temp_dir().join(format!("eravon-still-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let data = root.join("data").display().to_string();
        std::fs::create_dir_all(&data).expect("the data root");
        let _ = places::set(places::Places { key_account: places::ACCOUNT.to_string(), machine_dir: Some(std::path::PathBuf::from(&data)), user_home: None });
        assert!(eravon_vault::keybox::set_light_kdf(None), "the light level set once");
        eravon_vault::keybox::set_pin(PIN).expect("the key box opens");
        let made = |role: Role| {
            let s = eravon_vault::key::generate().expect("a fresh key");
            let row = register::change(|reg| identity::add_existing(reg, &s, role, false, "")).expect("listed");
            let was = row.home(role).expect("a seated home");
            register::change_listed(|reg| Ok(identity::rehome(reg, &was, std::path::Path::new(&data)))).expect("the register follows");
            row.address(role).expect("a seated key").hex()
        };
        let (buyer, seller) = (made(Role::Grantee), made(Role::Author));
        put_goods(&data, &seller);
        put_goods(&data, &buyer);
        let run = crate::house::drive::Run { data: &data, lang: crate::house::i18n::Lang::Zh, budget_ms: 5_000, now: NOW, door_tallied: std::cell::Cell::new(0), registries: Vec::new(), home: String::new(), passcode: Some(PIN.to_string()) };
        let mut sh = crate::house::drive::booted(&run).expect("the home boots unlocked");
        sh.desk.addr = buyer.clone();
        sh.desk.sh.set_seat(Seat::Buyer);
        sh.desk.wizard_due = false;
        sh.desk.wizard_up = None;
        sh.desk.ready.seat = true;
        sh.desk.clock = Some(NOW);
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        for (me, seat) in [(&buyer, Seat::Buyer), (&seller, Seat::Seller)] {
            d.shell_mut().desk.addr = me.clone();
            d.shell_mut().desk.sh.set_seat(seat);
            let mut quiet = 0;
            for _ in 0..4000 {
                d.frames(1);
                let sh = d.shell_mut();
                quiet = if sh.tasks.flying().is_empty() && !sh.house_busy() { quiet + 1 } else { 0 };
                if quiet >= 40 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            assert!(quiet >= 40, "{seat:?}: the window comes to rest: {:?}", d.shell_mut().tasks.flying());
            let was = crate::reads::Road::touched();
            for _ in 0..60 {
                d.frames(1);
                assert!(d.shell_mut().tasks.flying().is_empty(), "{seat:?}: nothing is under way");
            }
            assert_eq!(crate::reads::Road::touched(), was, "{seat:?}: victim: a person whose resting window reads the goods and the candidates from disk at every frame");
        }

        let s = d.shell_mut().desk.session.fork().expect("open");
        let keys = || crate::house::post::listen::keys_here(&crate::house::post::ops::laid(Some(&s), &data, NOW, false));
        let first = keys();
        assert_eq!(first.len(), 2, "one for each identity here");
        let was = eravon_vault::kept::derived_anew();
        assert_eq!(keys(), first);
        assert_eq!(eravon_vault::kept::derived_anew(), was, "victim: a person with the window left open, whose keys are worked out again at every listen");
        d.shell_mut().desk.session.lock();
        assert!(keys().is_empty(), "victim: a person who locked the window and whose keys are still answered");
        let _ = std::fs::remove_dir_all(&root);
    }
}
