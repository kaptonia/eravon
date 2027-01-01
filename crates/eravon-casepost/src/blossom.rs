use crate::event;
use crate::file;
use crate::hexs;
use crate::json::{self, Value};
use crate::observe::{self, Role};
use crate::refuse::{self, Refusal, R};
use crate::wire::Wire;
use std::time::Duration;

#[cfg(feature = "net")]
pub use crate::net::{fetch, probe, upload};

pub const PUT_FLOOR: Duration = Duration::from_secs(10);
pub const PUT_RATE: u64 = 128 * 1024;

pub fn put_within(bytes: usize) -> Duration {
    PUT_FLOOR + Duration::from_secs(bytes as u64 / PUT_RATE)
}

pub const GET_WITHIN: Duration = Duration::from_secs(120);
pub const HEAD_WITHIN: Duration = Duration::from_secs(10);
pub const TOKEN_LIFE: u64 = 300;

pub fn token(sk: &[u8; 32], verb: &str, x: &[u8; 32], server: &str, now: u64) -> R<String> {
    let host = crate::address::read_address(server).map(|t| t.host).unwrap_or_default();
    let e = event::sign(
        sk,
        now,
        crate::KIND_FILE_AUTH,
        vec![
            vec!["t".into(), verb.into()],
            vec!["expiration".into(), (now + TOKEN_LIFE).to_string()],
            vec!["x".into(), hexs::lower(x)],
            vec!["server".into(), host],
        ],
        format!("{verb} an encrypted case file"),
    )?;
    Ok(format!("Nostr {}", crate::b64::url_encode(e.wire().as_bytes())))
}

fn status_refusal(server: &str, status: u16, reason: &str) -> Refusal {
    let what = format!("{server} answered {status}{}", if reason.is_empty() { String::new() } else { format!(": {reason}") });
    match status {
        415 => Refusal::new(refuse::FILES_MEDIA, what),
        413 => Refusal::new(refuse::FILES_TOO_LARGE, what),
        401 | 403 => Refusal::new(refuse::FILES_REFUSED, what),
        _ => Refusal::new(refuse::FILES_DOWN, what),
    }
}

pub async fn upload_over<W: Wire>(w: &W, server: &str, sk: &[u8; 32], ct: &[u8], now: u64) -> R<String> {
    let asked = observe::ask(server, Role::Files, observe::UPLOAD);
    let r = uploaded(w, server, sk, ct, now).await;
    observe::done(asked, &r);
    r
}

fn down(at: &str, why: impl std::fmt::Display) -> Refusal {
    Refusal::new(refuse::FILES_DOWN, format!("{at}: {why}"))
}

async fn uploaded<W: Wire>(w: &W, server: &str, sk: &[u8; 32], ct: &[u8], now: u64) -> R<String> {
    let t = file::files_target(server)?;
    let x = file::sha256(ct);
    let auth = token(sk, "upload", &x, server, now)?;
    if crate::halt::on() {
        return Err(down(server, "the program is locking"));
    }
    let a = w.put(&upload_at(&t), &auth, &hexs::lower(&x), ct, put_within(ct.len())).await.map_err(|why| down(server, why))?;
    if !(200..300).contains(&a.status) {
        return Err(status_refusal(server, a.status, &a.reason));
    }
    let v = json::parse(&a.body).ok_or_else(|| down(server, "the upload answer is not JSON"))?;
    let sha = v.member("sha256").and_then(Value::str).unwrap_or_default();
    let size = v.member("size").and_then(Value::u64);
    if sha != hexs::lower(&x) || size != Some(ct.len() as u64) {
        return Err(down(server, "the upload answer names other bytes"));
    }
    let url = v.member("url").and_then(Value::str).filter(|u| file::fetchable(u)).map(str::to_string);
    Ok(url.unwrap_or_else(|| format!("{}/{}", server.trim_end_matches('/'), hexs::lower(&x))))
}

pub async fn fetch_over<W: Wire>(w: &W, url: &str, bytes: u64, retry_key: Option<(&[u8; 32], &[u8; 32], u64)>) -> R<Vec<u8>> {
    let asked = observe::ask(url, Role::Files, observe::FETCH);
    let r = fetched(w, url, bytes, retry_key).await;
    observe::done(asked, &r);
    r
}

async fn fetched<W: Wire>(w: &W, url: &str, bytes: u64, retry_key: Option<(&[u8; 32], &[u8; 32], u64)>) -> R<Vec<u8>> {
    if !file::fetchable(url) {
        return Err(Refusal::new(refuse::URL, format!("not fetched: {url}")));
    }
    let mut got = w.get(url, None, bytes, GET_WITHIN).await.map_err(|why| down(url, why))?;
    if got.status == 401
        && let Some((sk, x, now)) = retry_key
    {
        let auth = token(sk, "get", x, url, now)?;
        got = w.get(url, Some(&auth), bytes, GET_WITHIN).await.map_err(|why| down(url, why))?;
    }
    if got.status == 200 { Ok(got.body) } else { Err(fetch_refusal(url, got.status)) }
}

fn fetch_refusal(url: &str, status: u16) -> Refusal {
    match status {
        404 | 410 => Refusal::new(refuse::FILE_GONE, format!("{url} answered {status}: the server no longer holds the file")),
        s => Refusal::new(refuse::FILES_DOWN, format!("{url} answered {s}")),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    Yes,
    MediaOnly,
    Refused,
    Down,
}

impl Takes {
    pub fn word(self) -> &'static str {
        match self {
            Takes::Yes => "ok",
            Takes::MediaOnly => "mediaOnly",
            Takes::Refused => "refused",
            Takes::Down => "unreachable",
        }
    }
}

const SAMPLE: usize = 1024;

pub async fn probe_over<W: Wire>(w: &W, server: &str, sk: &[u8; 32], now: u64) -> Takes {
    let asked = observe::ask(server, Role::Files, observe::PROBE);
    let t = probed(w, server, sk, now).await;
    if let Some(a) = asked {
        match t {
            Takes::Yes => observe::said(a, observe::ANSWERED, None),
            Takes::MediaOnly => observe::said(a, observe::REFUSED, Some(refuse::FILES_MEDIA)),
            Takes::Refused => observe::said(a, observe::REFUSED, Some(refuse::FILES_REFUSED)),
            Takes::Down => observe::said(a, observe::DOWN, Some(refuse::FILES_DOWN)),
        }
    }
    t
}

fn upload_at(t: &crate::address::Target) -> String {
    format!("{}://{}{}/upload", t.scheme.as_str(), t.authority(), t.path.trim_end_matches('/'))
}

async fn probed<W: Wire>(w: &W, server: &str, sk: &[u8; 32], now: u64) -> Takes {
    let Ok(t) = file::files_target(server) else { return Takes::Down };
    let x = file::sha256(&[0u8; SAMPLE]);
    let Ok(auth) = token(sk, "upload", &x, server, now) else { return Takes::Down };
    match w.head(&upload_at(&t), &auth, &hexs::lower(&x), SAMPLE as u64, HEAD_WITHIN).await {
        Ok(Some(200..=299)) => Takes::Yes,
        Ok(Some(415)) => Takes::MediaOnly,
        Ok(Some(401 | 403)) => Takes::Refused,
        Ok(_) | Err(_) => Takes::Down,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_carries_each_part_and_reads_back_without_padding() {
        let t = token(&[9u8; 32], "upload", &[1; 32], "https://Files.Example/up", 1000).unwrap();
        let body = t.strip_prefix("Nostr ").unwrap();
        assert!(!body.contains('='), "url alphabet, no padding");
        let e = crate::event::Event::read(&String::from_utf8(crate::b64::url_decode(body).unwrap()).unwrap()).unwrap();
        assert!(e.verify());
        assert_eq!(e.kind, crate::KIND_FILE_AUTH);
        let get = |n: &str| e.tag(n).first().and_then(|t| t.get(1)).cloned().unwrap_or_default();
        assert_eq!((get("t"), get("expiration"), get("server")), ("upload".into(), "1300".into(), "files.example".into()), "victim: a token replayed at another server");
        assert_eq!(get("x"), hexs::lower(&[1; 32]));
    }

    #[test]
    fn each_refused_upload_has_its_name() {
        assert_eq!(status_refusal("s", 415, "").name, refuse::FILES_MEDIA);
        assert_eq!(status_refusal("s", 413, "").name, refuse::FILES_TOO_LARGE);
        assert_eq!(status_refusal("s", 401, "").name, refuse::FILES_REFUSED);
        assert_eq!(status_refusal("s", 500, "").name, refuse::FILES_DOWN);
        assert_eq!(fetch_refusal("u", 404).name, refuse::FILE_GONE);
    }
}
