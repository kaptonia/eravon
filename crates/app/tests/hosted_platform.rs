#[test]
fn a_home_the_host_hands_in_is_where_the_key_store_the_writer_lock_and_the_machine_folder_all_land() {
    let home = std::env::temp_dir().join(format!("evhosted-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("the host's folder");
    let home = std::fs::canonicalize(&home).expect("the host's folder, spelled once");
    let theirs = std::env::var_os(eravon_os::HOME_VAR).map(std::path::PathBuf::from);
    assert_ne!(theirs.as_deref(), Some(home.as_path()), "the variable says another folder");
    assert!(app::house::platform::set_home("relative/home").is_err(), "a relative folder is refused");
    assert_eq!(app::house::platform::set_home(&home.to_string_lossy()), Ok(()));
    assert_eq!(app::house::platform::set_home(&home.to_string_lossy()), Ok(()), "the same again is no change");
    assert!(app::house::platform::set_home("/elsewhere").is_err(), "another one after it is refused, not dropped");
    assert_eq!(eravon_os::user_home().as_deref(), Some(home.as_path()), "the host's folder comes before the variable");
    let (machine, _) = eravon_os::machine::here().expect("the machine folder");
    let writer = eravon_store::writer::machine_dir().expect("the writer's machine folder");
    let vault = eravon_vault::home::machine_dir().expect("the key store's machine folder");
    for (who, at) in [("machine::here", &machine), ("writer", &writer), ("vault", &vault)] {
        assert!(at.starts_with(&home), "{who} lands under the host's folder: {}", at.display());
    }
    assert_eq!(machine, writer, "the writer lock's folder is the machine folder");
    assert_eq!(machine, vault, "the key store's folder is the machine folder");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn zone_rules_the_host_hands_in_are_read_by_the_orders_and_the_key_store_clocks() {
    let east8 = eravon_os::Zone::Rule("CST-8".to_string());
    assert_eq!(eravon_os::set_zone_rules(east8.clone()), Ok(()));
    assert_eq!(eravon_os::set_zone_rules(east8.clone()), Ok(()), "the same again is no change");
    assert!(eravon_os::set_zone_rules(eravon_os::Zone::Rule("UTC0".to_string())).is_err(), "another one after it is refused, not dropped");
    assert_eq!(eravon_os::zone_rules(), Some(east8), "the host's rules come before the system's");
    eravon_orders::when::set(eravon_orders::when::Zone::System);
    assert!(!eravon_orders::when::shows_utc(), "orders: the system's zone is read");
    assert_eq!(eravon_orders::when::offset_at(1_758_412_800), 28_800);
    assert_eq!(eravon_orders::when::when(1_758_412_800), "2025-09-21 08:00:00");
    eravon_vault::when::set(eravon_vault::when::Zone::System);
    assert!(eravon_vault::when::system_read(), "the key store: the system's zone is read");
    assert_eq!(eravon_vault::when::when(1_758_412_800), "2025-09-21 08:00:00");
}
