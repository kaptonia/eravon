use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eravon_net::{parse, Ask, Limits, Pull, Way};

const CASE: &str = "ERAVON_NET_CASE";
const PORT: &str = "ERAVON_NET_PORT";

fn told(s: &mut (impl Read + Write)) -> String {
    let (mut head, mut one) = (Vec::new(), [0u8; 1]);
    while !head.ends_with(b"\r\n\r\n") && s.read(&mut one).unwrap_or(0) == 1 {
        head.push(one[0]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let length = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(0);
    let _ = s.read_exact(&mut vec![0u8; length]);
    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
    let _ = s.flush();
    head
}

fn heard(tls: bool) -> (u16, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    let heads = Arc::new(Mutex::new(Vec::new()));
    let kept = heads.clone();
    let cert = rustls::pki_types::CertificateDer::from(include_bytes!("fixtures/tls/localhost.crt.der").to_vec());
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(include_bytes!("fixtures/tls/localhost.key.der").to_vec().into());
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().expect("protocols").with_no_client_auth().with_single_cert(vec![cert], key).expect("certificate");
    let config = Arc::new(config);
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let head = match tls {
                true => told(&mut rustls::StreamOwned::new(rustls::ServerConnection::new(config.clone()).expect("a server"), s)),
                false => told(&mut s),
            };
            kept.lock().expect("kept").push(head);
        }
    });
    (port, heads)
}

fn alone(test: &str, case: &str, port: u16, env: &[(&str, Option<&str>)]) -> (bool, String) {
    let mut c = std::process::Command::new(std::env::current_exe().expect("this test"));
    c.args(["--exact", test, "--test-threads=1", "--nocapture"]).env(CASE, case).env(PORT, port.to_string());
    for (k, v) in env {
        match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    let o = c.output().expect("the child runs");
    (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn case() -> Option<(String, u16)> {
    let port = std::env::var(PORT).ok()?.parse().ok()?;
    Some((std::env::var(CASE).ok()?, port))
}

fn five() -> Limits {
    Limits { deadline: Duration::from_secs(5), max_answer: 0 }
}

const ROADS: [&str; 5] = ["post_json", "post", "get", "pull", "pull_headed"];

fn only_tls(road: &str) -> bool {
    road.starts_with("pull")
}

fn at(road: &str, host: &str) -> String {
    format!("{}://{host}/x", if only_tls(road) { "https" } else { "http" })
}

fn go(road: &str, url: &str) -> bool {
    let _ = eravon_net::drive_trust_root(include_bytes!("fixtures/tls/ca.crt.der"));
    let t = parse(url).expect("an address");
    let stop = std::sync::atomic::AtomicBool::new(false);
    let p = Pull { idle: Duration::from_secs(5), most: 1 << 20, stop: &stop };
    match road {
        "post_json" => eravon_net::post_json(&t, b"{}", &five(), Ask::Once).is_ok(),
        "post" => eravon_net::post(&t, "text/plain", b"{}", &five(), Ask::Once).is_ok(),
        "get" => eravon_net::get(&t, &five()).is_ok(),
        "pull" => eravon_net::pull(url, &p, &mut Vec::new(), &mut |_, _| {}).is_ok(),
        _ => eravon_net::pull_headed(url, &p, &[("X-A", "b")], &mut Vec::new(), &mut |_, _| {}).is_ok(),
    }
}

#[test]
fn whichever_road_a_process_takes_first_its_requests_carry_this_products_name() {
    if let Some((road, port)) = case() {
        assert!(go(&road, &at(&road, &format!("localhost:{port}"))), "{road}");
        return;
    }
    assert_eq!(eravon_net::USER_AGENT, "ERAVON");
    for road in ROADS {
        let (port, heads) = heard(only_tls(road));
        let (ok, said) = alone("whichever_road_a_process_takes_first_its_requests_carry_this_products_name", road, port, &[]);
        assert!(ok, "{road}: {said}");
        let heads = heads.lock().expect("heads").clone();
        let agents: Vec<&str> = heads.iter().flat_map(|h| h.lines()).filter(|l| l.to_ascii_lowercase().starts_with("user-agent:")).collect();
        assert_eq!(agents, ["User-Agent: ERAVON"], "{road}; victim: whoever downloads an update or writes to a relay, told to the other end under another product's name");
    }
}

#[test]
fn the_three_variables_of_this_product_still_set_the_limits() {
    if let Some((want, _)) = case() {
        let l = eravon_net::limits();
        assert_eq!(format!("{} {}", l.deadline.as_millis(), l.max_answer), want);
        return;
    }
    let other = [("ZKA_TIMEOUT_MS", Some("7")), ("ZKA_TIMEOUT_SECS", Some("9")), ("ZKA_MAX_ANSWER_BYTES", Some("11"))];
    for (want, own) in [
        ("1234 4096", vec![("ERAVON_TIMEOUT_MS", Some("1234")), ("ERAVON_MAX_ANSWER_BYTES", Some("4096"))]),
        ("3000 67108864", vec![("ERAVON_TIMEOUT_SECS", Some("3")), ("ERAVON_TIMEOUT_MS", None), ("ERAVON_MAX_ANSWER_BYTES", None)]),
        ("30000 67108864", vec![("ERAVON_TIMEOUT_SECS", None), ("ERAVON_TIMEOUT_MS", None), ("ERAVON_MAX_ANSWER_BYTES", None)]),
    ] {
        let env: Vec<(&str, Option<&str>)> = other.iter().copied().chain(own).collect();
        let (ok, said) = alone("the_three_variables_of_this_product_still_set_the_limits", want, 0, &env);
        assert!(ok, "victim: whoever set {env:?} for a slow link and is held to another limit: {said}");
    }
}

fn given(port: u16) {
    let place = eravon_os::ProxyPlace { scheme: "http".into(), host: "127.0.0.1".into(), port, user: None, pass: None };
    eravon_os::set_system_proxies(eravon_os::Proxies { https: Some(place.clone()), http: Some(place), socks: None, exceptions: vec!["near.invalid".into()], pac_url: None });
}

#[test]
fn a_proxy_the_host_of_a_phone_gives_is_the_one_every_road_takes() {
    if let Some((road, port)) = case() {
        given(port);
        let far = parse("https://node.invalid/").expect("an address");
        let through = |w: Way| matches!(w, Way::Through(p) if (p.host.as_str(), p.port) == ("127.0.0.1", port));
        match road.as_str() {
            "way_for" => assert!(through(eravon_net::way_for(&far, Duration::from_secs(2)).way)),
            "follow_the_system" => {
                eravon_net::follow_the_system();
                assert!(through(eravon_net::way_for(&far, Duration::from_secs(2)).way));
                assert!(!through(eravon_net::way_for(&parse("https://near.invalid/").expect("an address"), Duration::from_secs(2)).way), "a host it leaves out goes direct");
                assert!(through(eravon_net::way_shown(&far).way) && through(eravon_net::way_shown_under(&far, &eravon_net::Choice::System).way));
            }
            road => {
                let _ = go(road, &at(road, "node.invalid"));
            }
        }
        return;
    }
    for road in ROADS.into_iter().chain(["way_for", "follow_the_system"]) {
        let (port, heads) = heard(false);
        let (ok, said) = alone("a_proxy_the_host_of_a_phone_gives_is_the_one_every_road_takes", road, port, &[]);
        assert!(ok, "{road}: {said}");
        if ROADS.contains(&road) {
            let heads = heads.lock().expect("heads").clone();
            assert!(heads.first().is_some_and(|h| h.starts_with(if only_tls(road) { "CONNECT node.invalid:443 " } else { "CONNECT node.invalid:80 " })), "{road}; victim: a buyer whose phone reaches the internet only through the system's proxy: {heads:?}");
        }
    }
}

#[test]
fn a_process_held_to_loopback_by_this_products_name_alone_stops_before_it_dials() {
    if let Some((road, port)) = case() {
        assert!(go(&road, &at(&road, &format!("localhost:{port}"))));
        assert!(!go(&road, &at(&road, "192.0.2.1:9")), "an address off this machine is not dialled");
        return;
    }
    let theirs = "ZIKARON_LOOPBACK_ONLY";
    for road in ROADS {
        let (port, heads) = heard(only_tls(road));
        let test = "a_process_held_to_loopback_by_this_products_name_alone_stops_before_it_dials";
        let (ok, said) = alone(test, road, port, &[(eravon_net::LOOPBACK_ONLY_VAR, Some("1")), (theirs, None)]);
        assert!(!ok && said.contains("ERAVON_LOOPBACK_ONLY is set without ZIKARON_LOOPBACK_ONLY"), "{road}; victim: whoever's public node a test asks once the lock is no longer read: {said}");
        assert!(heads.lock().expect("heads").is_empty(), "{road}: nothing was sent");
        let (ok, said) = alone(test, road, port, &[(eravon_net::LOOPBACK_ONLY_VAR, Some("1")), (theirs, Some("1"))]);
        assert!(ok, "{road}: {said}");
    }
}
