#![forbid(unsafe_code)]

use std::io::Write;
use std::time::Duration;

pub use zikaron_net::*;

pub const USER_AGENT: &str = "ERAVON";

pub mod env {
    pub const TIMEOUT_SECS: &str = "ERAVON_TIMEOUT_SECS";
    pub const TIMEOUT_MS: &str = "ERAVON_TIMEOUT_MS";
    pub const MAX_ANSWER_BYTES: &str = "ERAVON_MAX_ANSWER_BYTES";
}

pub const LOOPBACK_ONLY_VAR: &str = "ERAVON_LOOPBACK_ONLY";

const HOST: Host = Host { user_agent: USER_AGENT, timeout_secs: env::TIMEOUT_SECS, timeout_ms: env::TIMEOUT_MS, max_answer_bytes: env::MAX_ANSWER_BYTES };

pub fn here() {
    static HERE: std::sync::Once = std::sync::Once::new();
    HERE.call_once(|| {
        let set = |var: &str| std::env::var_os(var).is_some_and(|v| !v.is_empty());
        let dialled = zikaron_net::LOOPBACK_ONLY_VAR;
        assert!(!set(LOOPBACK_ONLY_VAR) || set(dialled), "{LOOPBACK_ONLY_VAR} is set without {dialled}: the transport reads the second, and nothing would hold this process to loopback");
        assert!(zikaron_net::host_is(HOST), "the transport was given another product's name before this one's");
        zikaron_net::read_system_with(platform);
    });
}

pub fn limits() -> Limits {
    here();
    Limits::from_env()
}

fn place(p: &eravon_os::ProxyPlace) -> zikaron_os::ProxyPlace {
    zikaron_os::ProxyPlace { scheme: p.scheme.clone(), host: p.host.clone(), port: p.port, user: p.user.clone(), pass: p.pass.clone() }
}

pub fn proxies_of(p: &eravon_os::Proxies) -> SystemProxies {
    SystemProxies::from_platform(&zikaron_os::Proxies {
        https: p.https.as_ref().map(place),
        http: p.http.as_ref().map(place),
        socks: p.socks.as_ref().map(place),
        exceptions: p.exceptions.clone(),
        pac_url: p.pac_url.clone(),
    })
}

fn platform() -> Option<SystemProxies> {
    eravon_os::system_proxies().as_ref().map(proxies_of)
}

fn terminal() -> Option<SystemProxies> {
    eravon_os::proxy::for_the_terminal().as_ref().map(proxies_of)
}

pub fn follow_the_system() {
    read_system_with(platform);
}

pub fn follow_the_terminal() {
    read_system_with(terminal);
}

pub fn read_system_with(read: fn() -> Option<SystemProxies>) {
    here();
    zikaron_net::read_system_with(read);
}

pub fn way_for(t: &Target, wait: Duration) -> Reading {
    here();
    zikaron_net::way_for(t, wait)
}

pub fn way_shown(t: &Target) -> Reading {
    here();
    zikaron_net::way_shown(t)
}

pub fn way_shown_under(t: &Target, choice: &Choice) -> Reading {
    here();
    zikaron_net::way_shown_under(t, choice)
}

pub fn exchange(t: &Target, request: &[u8], limits: &Limits) -> Result<Vec<u8>, Fail> {
    here();
    zikaron_net::exchange(t, request, limits)
}

pub fn exchange_sent(t: &Target, head: &[u8], body: &[u8], limits: &Limits, sent: &mut dyn FnMut(u64, Option<u64>)) -> Result<Vec<u8>, Fail> {
    here();
    zikaron_net::exchange_sent(t, head, body, limits, sent)
}

pub fn line(t: &Target, limits: &Limits) -> Result<Line, Fail> {
    here();
    zikaron_net::line(t, limits)
}

pub fn post_json(t: &Target, body: &[u8], limits: &Limits, how: Ask) -> Result<Answer, Fail> {
    here();
    zikaron_net::post_json(t, body, limits, how)
}

pub fn post(t: &Target, content_type: &str, body: &[u8], limits: &Limits, how: Ask) -> Result<Answer, Fail> {
    here();
    zikaron_net::post(t, content_type, body, limits, how)
}

pub fn get(t: &Target, limits: &Limits) -> Result<Answer, Fail> {
    here();
    zikaron_net::get(t, limits)
}

pub fn pull(url: &str, p: &Pull, out: &mut dyn Write, seen: &mut dyn FnMut(u64, Option<u64>)) -> Result<Pulled, Fail> {
    here();
    zikaron_net::pull(url, p, out, seen)
}

pub fn pull_headed(url: &str, p: &Pull, headers: &[(&str, &str)], out: &mut dyn Write, seen: &mut dyn FnMut(u64, Option<u64>)) -> Result<Pulled, Fail> {
    here();
    zikaron_net::pull_headed(url, p, headers, out, seen)
}
