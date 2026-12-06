mod common;

use app::house::handset::{self, Start};
use std::sync::{Arc, Mutex};

#[test]
fn the_door_is_off_from_boot_and_a_return_address_is_opened_once_through_the_host() {
    let r = common::root("door");
    let wake: handset::Wake = Arc::new(|| {});
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let kept = seen.clone();
    let open: handset::Open = Arc::new(move |u: &str| {
        kept.lock().unwrap().push(u.to_string());
        Err("no app".to_string())
    });
    let start = Start { home: r.join("home").display().to_string(), data: Some(r.join("data").display().to_string()), lang: None, url: None, now_ms: common::now_ms(), open };
    let mut h = handset::boot(&start, wake).expect("boot");
    assert!(h.shell.door_off, "the command line door never opens on the phone");
    h.shell.desk.sh.back_out = Some("https://shop.example/paid?o=7".to_string());
    let t = h.turn(common::now_ms());
    assert_eq!(*seen.lock().unwrap(), vec!["https://shop.example/paid?o=7".to_string()], "the slot goes to the host's opener");
    assert!(t.changed);
    assert!(h.shell.desk.sh.back_out.is_none(), "taken once");
    let _ = h.turn(common::now_ms());
    assert_eq!(seen.lock().unwrap().len(), 1, "not twice");
    let _ = std::fs::remove_dir_all(&r);
}
