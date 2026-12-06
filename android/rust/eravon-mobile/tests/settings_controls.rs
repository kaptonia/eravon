mod common;

use common::*;
use eravon_literals::json::In;
use std::sync::Arc;

fn rows(e: &eravon_mobile::Engine) -> In {
    snap(e, "settings").get("settings").cloned().unwrap_or(In::Null)
}

#[test]
fn the_rest_switch_the_refresh_interval_and_the_time_zone_take_what_the_phone_sends() {
    let r = root("settings-controls");
    let heard = Arc::new(Heard::default());
    let e = start(&r, &heard);
    set_up(&e);
    assert!(ok(&act(&e, "set-way", r#"{"to":"http://127.0.0.1:9"}"#)));
    assert!(ok(&act(&e, "network", r#"{"test":"on"}"#)));
    settle(&e);
    assert!(ok(&act(&e, "page", r#"{"to":"settings"}"#)));
    settle(&e);

    let was = matches!(rows(&e).get("restOn"), Some(In::Bool(true)));
    let got = family(&e, &format!(r#"{{"do":"SetRestMode","on":{}}}"#, !was));
    assert!(ok(&got), "victim: a phone user turning the REST switch sees nothing change: {got:?}");
    settle(&e);
    assert_eq!(rows(&e).get("restOn"), Some(&In::Bool(!was)));

    let got = family(&e, r#"{"do":"SetRefreshEvery","typed":"120"}"#);
    assert!(ok(&got), "victim: a phone user saving the refresh interval sees nothing change: {got:?}");
    settle(&e);
    assert_eq!(rows(&e).get("refreshEvery"), Some(&In::Int(120)));

    for zone in ["utc", "system"] {
        let got = family(&e, &format!(r#"{{"do":"SetZone","zone":"{zone}"}}"#));
        assert!(ok(&got), "victim: a phone user picking a time zone sees nothing change: {got:?}");
        settle(&e);
        assert_eq!(rows(&e).get("zone").and_then(In::as_str), Some(zone));
    }

    let unknown = family(&e, r#"{"do":"SetRefresh","typed":"60"}"#);
    assert!(!ok(&unknown) && !text(&unknown, "said").is_empty(), "a name the library does not take is refused with words the host shows: {unknown:?}");
    let _ = std::fs::remove_dir_all(&r);
}
