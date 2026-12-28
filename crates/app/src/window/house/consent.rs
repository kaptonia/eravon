use super::*;

fn root_of(typed: &str) -> Option<crate::key::Address> {
    let t = typed.trim();
    let hex = t.strip_prefix(eravon_glue::face::MARKER_PREFIX).unwrap_or(t);
    crate::key::Address::parse(hex).filter(|_| hex.len() == 42)
}

fn seat_word(seat: crate::roles::Role) -> Key {
    match seat {
        crate::roles::Role::Grantee => Key::IdSeatGrantee,
        crate::roles::Role::Author => Key::IdSeatAuthor,
    }
}

impl Win {
    pub(in crate::window) fn house_consent_open(&mut self) {
        self.shell.desk.consent = Some(crate::house::desk::Consent::default());
    }

    pub(in crate::window) fn house_consent(&mut self, ctx: &egui::Context, now: f64) {
        let Some(c) = self.shell.desk.consent.as_ref() else { return };
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Vault);
        let len = crate::keybox::PIN_LEN;
        let shake = self.ux.pin_shake;
        let mine = self.shell.anchor.map(|a| a.hex()).unwrap_or_default();
        let out_text = c.text.clone();
        let trouble = c.trouble.clone();
        let seat = self.shell.identities.as_ref().and_then(|r| r.now()).map_or(self.shell.settings.role, |(_, seat)| seat);
        let (mut go, mut close) = (false, false);
        let out = sheet::show(
            ctx,
            sheet::Spec::new("set-consent", tk::SHEET_NARROW).shake(shake),
            self,
            |ui, me| {
                let Some(c) = me.shell.desk.consent.as_mut() else { return };
                match &out_text {
                    Some(text) => {
                        sheet::title(ui, t(Key::ConsentDone), "");
                        let mut copied = None;
                        fields::stack(ui, |ui, st| {
                            st.field(ui, t(Key::ConsentText), None, None, |ui, w| copied = card::whole(ui, text, w));
                        });
                        tell_copied(ui.ctx(), copied);
                    }
                    None => {
                        sheet::title(ui, t(Key::SetConsentRow), "");
                        let id_bad = !c.identity.trim().is_empty() && root_of(&c.identity).is_none();
                        fields::stack(ui, |ui, st| {
                            st.field(ui, t(Key::ConsentIdentity), None, id_bad.then(|| (t(Key::ConsentIdentityWhy), true)), |ui, w| fields::line(ui, &mut c.identity, t(Key::ConsentIdentityHint), w, fields::Look { mono: true, bad: id_bad, ..Default::default() }));
                        });
                        card::form(ui, |ui, f| {
                            let _ = f.info(ui, t(Key::ConsentRole), card::Show::Text(t(seat_word(seat))));
                            let _ = f.info(ui, t(Key::IdAddress), card::Show::Mono(&mine));
                        });
                        fields::stack(ui, |ui, st| {
                            let _ = pin_field(st, ui, t(Key::IdPinGate), None, "set-consent-pin", &mut c.pin, shake, !busy);
                        });
                    }
                }
                if let Some(f) = &trouble {
                    states::err_box(ui, "set-consent-trouble", f.human(), &f.next(), t(Key::U3RawError), &f.shown());
                }
            },
            |ui, me| {
                if out_text.is_some() {
                    close = page::Page::new().primary(ui, t(Key::WizFinish)).1.clicked();
                    return;
                }
                let Some(c) = me.shell.desk.consent.as_ref() else { return };
                let id_bad = root_of(&c.identity).is_none();
                let still = if id_bad && !c.identity.trim().is_empty() { t(Key::ConsentIdentityWhy).to_string() } else { still_needs(&[(id_bad, Key::ConsentIdentity), (c.pin.chars() != len, Key::IdPinGate)]) };
                let ready = still.is_empty() && !busy;
                go = page::Pen::new().press_why(ui, t(Key::ConsentGo), ready, &still).clicked() && ready;
                close = foot_cancel(ui, !busy);
            },
        );
        if close || (out.esc && !busy) {
            self.shell.desk.consent = None;
            return;
        }
        if go {
            let Some(c) = self.shell.desk.consent.as_mut() else { return };
            c.trouble = None;
            let a = Action::FaceConsent { identity: c.identity.trim().to_string(), seat, pin: std::mem::take(&mut c.pin) };
            let r = self.act(a, now);
            self.vault_or(VaultSite::Consent, r, now);
        }
    }

    pub(in crate::window) fn house_consent_back(&mut self, r: Applied, now: f64) {
        let Some(c) = self.shell.desk.consent.as_mut() else { return };
        match r {
            Applied::Consented { text, .. } => {
                self.ux.pin_shake = None;
                c.text = Some(text);
            }
            Applied::Trouble(f) => {
                self.ux.pin_shake = Some(now);
                c.pin.clear();
                c.trouble = Some(f);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::house::action::Action;
    use crate::window::house::web_live::tests::st;
    use crate::window::house::windrive::WinDrive;
    use eravon_vault::{identity, key, places, register, roles::Role};

    const NAME: &str = "a_seat_signs_in_with_its_own_key_and_its_own_role_and_nothing_is_picked";
    const PIN: &str = "27618394";
    const WORDS: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
    const ROOT: [u8; 20] = [0x11; 20];

    fn alone(name: &str) -> bool {
        let flag = "ERAVON_CONSENT_SEAT_LIVE";
        if std::env::var(flag).is_ok() {
            return true;
        }
        let me = std::env::current_exe().expect("this test binary");
        let out = std::process::Command::new(me).args([format!("window::house::consent::tests::{name}"), format!("--{}", "exact"), "--test-threads=1".to_string()]).env(flag, "1").output().expect("the child runs");
        assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        false
    }

    #[test]
    fn a_seat_signs_in_with_its_own_key_and_its_own_role_and_nothing_is_picked() {
        if !alone(NAME) {
            return;
        }
        let root = std::env::temp_dir().join(format!("eravon-consent-seat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let data = root.join("data").display().to_string();
        std::fs::create_dir_all(&data).expect("the data root");
        let _ = places::set(places::Places { key_account: places::ACCOUNT.to_string(), machine_dir: Some(std::path::PathBuf::from(&data)), user_home: None });
        assert!(eravon_vault::keybox::set_light_kdf(None), "the light level set once");
        eravon_vault::keybox::set_pin(PIN).expect("the key box opens");
        let fresh = identity::from_words(WORDS).expect("a phrase");
        let row = register::change(|reg| identity::add_words(reg, &fresh, true, "")).expect("listed");
        let (seller, buyer) = (row.current(Role::Author).expect("a seller key"), row.current(Role::Grantee).expect("a buyer key"));
        for (seat, k) in [(eravon_store::vault::Seat::Seller, seller), (eravon_store::vault::Seat::Buyer, buyer)] {
            crate::house::first::land_seat(&data, seat, &k.hex(), eravon_vault::chains::Ground::On(1), 1).expect("the seat is set up");
        }
        crate::house::first::land_payout_own(&data, &seller.hex(), 1).expect("a payout address").expect("saved");
        let run = crate::house::drive::Run { data: &data, lang: crate::house::i18n::Lang::Zh, budget_ms: 5_000, now: 1_765_000_000, door_tallied: Default::default(), registries: Vec::new(), home: String::new(), passcode: Some(PIN.into()) };
        let mut sh = crate::house::drive::booted(&run).expect("the home boots unlocked");
        sh.desk.wizard_due = false;
        sh.desk.wizard_up = None;
        sh.desk.ready.seat = true;
        if sh.home.is_none() {
            let h = crate::home::Home::open_or_create(&row.home(Role::Author).expect("a seller folder")).expect("the data folder opens");
            sh.lock = Some(crate::lock::take(&h).expect("the lock"));
            sh.home = Some(h);
        }
        sh.desk.ready.chained = true;
        let mut d = WinDrive::start(sh, None).expect("the window");
        let word = |k| crate::lang::t(k);
        for (to, key, role, seat) in [("buyer", buyer, "eravon-buyer", crate::lang::Key::IdSeatGrantee), ("seller", seller, "eravon-seller", crate::lang::Key::IdSeatAuthor)] {
            d.past_the_guide();
            let said = d.step(Action::Seat, &st(&[("to", to)])).expect("a page");
            assert_eq!(register::view().expect("the register").now().map(|(_, r)| eravon_vault::vault::seat_of(r).word().to_string()).as_deref(), Some(to), "{said}");
            d.to_keys();
            d.shell_mut().desk.consent = Some(crate::house::desk::Consent { identity: eravon::hexfmt::encode(&ROOT), pin: crate::secret::Secret::of(PIN), ..Default::default() });
            d.frames(40);
            let drawn = d.texts();
            let lines: Vec<&str> = drawn.lines().collect();
            let role_at = lines.iter().position(|l| *l == word(crate::lang::Key::ConsentRole)).unwrap_or_else(|| panic!("the role is said: {drawn}"));
            assert_eq!(role_at.checked_sub(1).and_then(|i| lines.get(i)).copied(), Some(word(seat)), "said, and nothing to pick: {drawn}");
            assert!(drawn.contains(&key.hex()[..12]), "with the address it signs for: {drawn}");
            assert!(d.press(word(crate::lang::Key::ConsentGo)), "the key is there: {drawn}");
            let text = d.shell_mut().desk.consent.as_ref().and_then(|c| c.text.clone()).unwrap_or_else(|| panic!("signed: {:?}", d.texts()));
            let c = eravon_glue::face::Consent::parse(&text).unwrap_or_else(|_| panic!("a consent text: {text}"));
            assert!(c.holds() && c.root == ROOT, "{text}");
            assert_eq!((c.role.as_str(), c.address), (role, key.0), "victim: a seller whose address joins an identity as a buyer: {text}");
            d.shell_mut().desk.consent = None;
        }
        let _ = key::load(None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_identity_menu_shows_the_key_in_office_after_a_change_and_not_the_first_one() {
        if !alone("the_identity_menu_shows_the_key_in_office_after_a_change_and_not_the_first_one") {
            return;
        }
        use crate::key::Address;
        let (first, now) = (Address([0x11; 20]), Address([0x33; 20]));
        let row = identity::Row {
            id: first.hex(),
            keys: identity::Keys::Both { author: first, grantee: Address([0x22; 20]) },
            author_office: Some(identity::Office { generation: 1, current: now.0, next: None, former: Vec::new() }),
            grantee_office: None,
            author_home: "/x/a".to_string(),
            grantee_home: "/x/g".to_string(),
            backed_words: true,
            backed_file: false,
            backup_at: identity::NO_BACKUP_AT.to_string(),
            label: "Shop".to_string(),
            created: identity::NO_CREATED.to_string(),
            network: None,
            unread_network: None,
            last_seat: None,
        };
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.settings.role = Role::Author;
        sh.identities = Some(identity::Registry { current: Some((row.id.clone(), Role::Author)), rows: vec![row], left: Vec::new() });
        let mut d = WinDrive::guided(sh);
        eravon_ui::menu::toggle(d.ctx(), eravon_ui::egui::Id::new("eravon-id-menu"));
        d.frames(5);
        let drawn = d.texts();
        let has = |a: &Address| drawn.contains(&eravon_orders::table::short(&a.hex()));
        assert!(has(&now), "the menu is open and shows an address: {drawn}");
        assert!(!has(&first), "victim: a seller who changed keys, copies the address from this menu and is paid at the old key: {drawn}");
    }
}
