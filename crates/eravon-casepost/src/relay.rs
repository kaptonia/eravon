use crate::event::{self, Event};
use crate::json::{self, Value};
use crate::observe::{self, Role};
use crate::refuse::{self, Refusal, R};
use crate::wire::{Line, Stop, Wire};
use std::time::Duration;

#[cfg(feature = "net")]
pub use crate::net::{Live, Relay};

pub const OPEN_WITHIN: Duration = Duration::from_secs(10);
pub const ANSWER_WITHIN: Duration = Duration::from_secs(10);

pub struct Talk<L: Line> {
    pub url: String,
    line: L,
    challenge: Option<String>,
    authed: Vec<[u8; 32]>,
    pub refused_keys: Vec<[u8; 32]>,
    sub: u32,
    role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Event(String, Event),
    Ok(String, bool, String),
    Eose(String),
    Closed(String, String),
    Notice(String),
    Auth(String),
}

pub fn said(text: &str) -> Option<Said> {
    let v = json::parse(text.as_bytes())?;
    let a = v.arr()?;
    let s = |i: usize| a.get(i).and_then(Value::str).map(str::to_string);
    Some(match a.first()?.str()? {
        "EVENT" => Said::Event(s(1)?, Event::of(a.get(2)?)?),
        "OK" => Said::Ok(s(1)?, a.get(2)?.bool()?, s(3).unwrap_or_default()),
        "EOSE" => Said::Eose(s(1)?),
        "CLOSED" => Said::Closed(s(1)?, s(2).unwrap_or_default()),
        "NOTICE" => Said::Notice(s(1).unwrap_or_default()),
        "AUTH" => Said::Auth(s(1)?),
        _ => return None,
    })
}

fn down(url: &str, why: impl std::fmt::Display) -> Refusal {
    Refusal::new(refuse::RELAY_DOWN, format!("{url}: {why}"))
}

fn closed_or(url: &str, s: Stop) -> Refusal {
    match s {
        Stop::Closed => down(url, "the program is closing"),
        Stop::Broke(w) => down(url, w),
    }
}

pub fn closing(r: &Refusal) -> bool {
    r.name == refuse::RELAY_DOWN && r.detail.ends_with("the program is closing")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Put {
    Taken,
    Refused(String),
}

pub fn unanswered(url: &str, e: &Refusal, now_ms: u64) {
    if e.name == refuse::RELAY_DOWN && !closing(e) {
        crate::resting::silent(url, now_ms);
    }
}

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

impl<L: Line> Talk<L> {
    pub async fn open<W: Wire<Line = L>>(w: &W, url: &str, role: Role) -> R<Talk<L>> {
        let asked = observe::ask(url, role, observe::OPEN);
        let r = Talk::opened(w, url, role).await;
        if let Err(e) = &r {
            unanswered(url, e, w.now_ms());
        }
        observe::done(asked, &r);
        r
    }

    async fn opened<W: Wire<Line = L>>(w: &W, url: &str, role: Role) -> R<Talk<L>> {
        if crate::halt::on() {
            return Err(down(url, "the program is locking"));
        }
        crate::file::ws_target(url)?;
        let line = w.open(url, OPEN_WITHIN).await.map_err(|s| closed_or(url, s))?;
        Ok(Talk { url: url.to_string(), line, challenge: None, authed: Vec::new(), refused_keys: Vec::new(), sub: 0, role })
    }

    fn until(&self, wait: Duration) -> u64 {
        self.line.now_ms().saturating_add(millis(wait))
    }

    fn left(&self, until: u64) -> Duration {
        Duration::from_millis(until.saturating_sub(self.line.now_ms()))
    }

    async fn send(&mut self, v: &Value) -> R<()> {
        let text = json::wire(v);
        if text.len() > crate::MESSAGE_MAX {
            return Err(Refusal::new(refuse::TOO_LONG, format!("{} bytes pass the relay bound of {}", text.len(), crate::MESSAGE_MAX)));
        }
        self.line.send(&text).await.map_err(|w| down(&self.url, w))
    }

    async fn hear(&mut self, wait: Duration) -> R<Option<Said>> {
        match self.line.recv(wait).await {
            Ok(Some(t)) => {
                let s = said(&t);
                if let Some(Said::Auth(c)) = &s {
                    self.challenge = Some(c.clone());
                    self.authed.clear();
                }
                Ok(s)
            }
            Ok(None) => Ok(None),
            Err(s) => Err(closed_or(&self.url, s)),
        }
    }

    pub async fn auth(&mut self, sk: &[u8; 32], now: u64) -> R<bool> {
        let asked = observe::ask(&self.url, self.role, observe::AUTH);
        let r = self.authed_by(sk, now).await;
        match (&r, asked) {
            (Ok(false), Some(a)) => observe::said(a, observe::REFUSED, Some(refuse::AUTH_REFUSED)),
            (_, a) => observe::done(a, &r),
        }
        r
    }

    async fn authed_by(&mut self, sk: &[u8; 32], now: u64) -> R<bool> {
        let me = event::xonly(sk)?;
        if self.authed.contains(&me) {
            return Ok(true);
        }
        let until = self.until(ANSWER_WITHIN);
        while self.challenge.is_none() {
            let left = self.left(until);
            if left.is_zero() {
                return Ok(false);
            }
            self.hear(left.min(Duration::from_millis(500))).await?;
        }
        let c = self.challenge.clone().unwrap_or_default();
        let e = event::sign(sk, now, crate::KIND_AUTH, vec![vec!["relay".into(), self.url.clone()], vec!["challenge".into(), c]], String::new())?;
        let id = e.id_hex();
        self.send(&Value::Arr(vec![Value::s("AUTH"), e.value()])).await?;
        loop {
            let left = self.left(until);
            if left.is_zero() {
                return Ok(false);
            }
            if let Some(Said::Ok(i, ok, _)) = self.hear(left).await?
                && i == id
            {
                if ok {
                    self.authed.push(me);
                } else if !self.refused_keys.contains(&me) {
                    self.refused_keys.push(me);
                }
                return Ok(ok);
            }
        }
    }

    pub async fn publish(&mut self, e: &Event, auth: Option<&[u8; 32]>, now: u64) -> R<Put> {
        let asked = observe::ask(&self.url, self.role, observe::PUBLISH);
        let r = self.published(e, auth, now).await;
        if r.is_ok() {
            crate::resting::answered(&self.url);
        }
        match (&r, asked) {
            (Ok(Put::Refused(_)), Some(a)) => observe::said(a, observe::REFUSED, Some(refuse::RELAY_REFUSED)),
            (_, a) => observe::done(a, &r),
        }
        r
    }

    async fn published(&mut self, e: &Event, auth: Option<&[u8; 32]>, now: u64) -> R<Put> {
        let mut tried_auth = false;
        loop {
            self.send(&Value::Arr(vec![Value::s("EVENT"), e.value()])).await?;
            let until = self.until(ANSWER_WITHIN);
            let answer = loop {
                let left = self.left(until);
                if left.is_zero() {
                    return Err(down(&self.url, "no OK for the event in time"));
                }
                if let Some(Said::Ok(i, ok, msg)) = self.hear(left).await?
                    && i == e.id_hex()
                {
                    break (ok, msg);
                }
            };
            match answer {
                (true, _) => return Ok(Put::Taken),
                (false, m) if m.starts_with("duplicate:") => return Ok(Put::Taken),
                (false, m) if m.starts_with("auth-required:") && !tried_auth => {
                    tried_auth = true;
                    let Some(k) = auth else { return Ok(Put::Refused(m)) };
                    if !self.auth(k, now).await? {
                        return Ok(Put::Refused(m));
                    }
                }
                (false, m) => return Ok(Put::Refused(m)),
            }
        }
    }

    pub async fn query(&mut self, filter: Value, keys: &[[u8; 32]], now: u64, wait: Duration) -> R<(Vec<Event>, bool)> {
        let asked = observe::ask(&self.url, self.role, observe::QUERY);
        let r = self.queried(filter, keys, now, wait).await;
        if r.as_ref().is_ok_and(|(_, whole)| *whole) {
            crate::resting::answered(&self.url);
        }
        observe::done(asked, &r);
        r
    }

    async fn queried(&mut self, filter: Value, keys: &[[u8; 32]], now: u64, wait: Duration) -> R<(Vec<Event>, bool)> {
        let mut tried_auth = false;
        loop {
            self.sub += 1;
            let id = format!("q{}", self.sub);
            self.send(&Value::Arr(vec![Value::s("REQ"), Value::s(&id), filter.clone()])).await?;
            let until = self.until(wait);
            let mut got: Vec<Event> = Vec::new();
            let closed = loop {
                let left = self.left(until);
                if left.is_zero() {
                    let _ = self.send(&Value::Arr(vec![Value::s("CLOSE"), Value::s(&id)])).await;
                    return Ok((got, false));
                }
                match self.hear(left).await? {
                    Some(Said::Event(s, e)) if s == id => {
                        if got.len() < 5000 {
                            got.push(e);
                        }
                    }
                    Some(Said::Eose(s)) if s == id => {
                        let _ = self.send(&Value::Arr(vec![Value::s("CLOSE"), Value::s(&id)])).await;
                        return Ok((got, true));
                    }
                    Some(Said::Closed(s, why)) if s == id => break why,
                    _ => {}
                }
            };
            if closed.starts_with("auth-required:") && !tried_auth && !keys.is_empty() {
                tried_auth = true;
                let mut any = false;
                for k in keys {
                    any |= self.auth(k, now).await?;
                }
                if any {
                    continue;
                }
            }
            if closed.starts_with("restricted:") || closed.starts_with("auth-required:") {
                return Err(Refusal::new(refuse::AUTH_REFUSED, format!("{}: {closed}", self.url)));
            }
            return Err(Refusal::new(refuse::RELAY_REFUSED, format!("{}: {closed}", self.url)));
        }
    }

    pub async fn subscribe(&mut self, filter: &Value) -> R<String> {
        let asked = observe::ask(&self.url, self.role, observe::SUBSCRIBE);
        self.sub += 1;
        let id = format!("s{}", self.sub);
        let r = self.send(&Value::Arr(vec![Value::s("REQ"), Value::s(&id), filter.clone()])).await.map(|()| id);
        observe::done(asked, &r);
        r
    }

    pub fn close(self) {
        self.line.close();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Wrap(Event),
    CaughtUp,
}

pub struct Ear<L: Line> {
    pub relay: Talk<L>,
    filter: Value,
    keys: Vec<[u8; 32]>,
    sub: String,
    tried_auth: bool,
    now: u64,
}

impl<L: Line> Ear<L> {
    pub async fn open<W: Wire<Line = L>>(w: &W, url: &str, filter: Value, keys: Vec<[u8; 32]>, now: u64) -> R<Ear<L>> {
        let mut relay = Talk::open(w, url, Role::Inbox).await?;
        let sub = relay.subscribe(&filter).await?;
        Ok(Ear { relay, filter, keys, sub, tried_auth: false, now })
    }

    pub async fn take(&mut self, wait: Duration) -> R<Vec<Heard>> {
        let mut out = Vec::new();
        let until = self.relay.until(wait);
        loop {
            let left = self.relay.left(until);
            let heard = self.relay.hear(if out.is_empty() { left } else { Duration::ZERO }).await?;
            match heard {
                Some(Said::Event(s, e)) if s == self.sub => out.push(Heard::Wrap(e)),
                Some(Said::Eose(s)) if s == self.sub => {
                    crate::resting::answered(&self.relay.url);
                    out.push(Heard::CaughtUp)
                }
                Some(Said::Closed(s, why)) if s == self.sub => {
                    if why.starts_with("auth-required:") && !self.tried_auth && !self.keys.is_empty() {
                        self.tried_auth = true;
                        let mut any = false;
                        for k in self.keys.clone() {
                            any |= self.relay.auth(&k, self.now).await?;
                        }
                        if any {
                            self.sub = self.relay.subscribe(&self.filter).await?;
                            continue;
                        }
                    }
                    let name = if why.starts_with("restricted:") || why.starts_with("auth-required:") { refuse::AUTH_REFUSED } else { refuse::RELAY_REFUSED };
                    return Err(Refusal::new(name, format!("{}: {why}", self.relay.url)));
                }
                Some(_) => {}
                None => return Ok(out),
            }
            if self.relay.left(until).is_zero() && !out.is_empty() {
                return Ok(out);
            }
        }
    }

    pub fn close(self) {
        self.relay.close();
    }
}

pub fn filter(kinds: &[u32], authors: &[String], tags: &[(&str, Vec<String>)], since: Option<u64>) -> Value {
    let mut m = vec![("kinds".to_string(), Value::Arr(kinds.iter().map(|k| Value::n(u64::from(*k))).collect()))];
    if !authors.is_empty() {
        m.push(("authors".into(), Value::Arr(authors.iter().map(|a| Value::s(a)).collect())));
    }
    for (t, vals) in tags {
        m.push((format!("#{t}"), Value::Arr(vals.iter().map(|x| Value::s(x)).collect())));
    }
    if let Some(s) = since {
        m.push(("since".into(), Value::n(s)));
    }
    Value::Obj(m)
}

pub fn until(filter: Value, at: u64) -> Value {
    match filter {
        Value::Obj(mut m) => {
            m.push(("until".into(), Value::n(at)));
            Value::Obj(m)
        }
        v => v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_messages_read_by_their_leading_members_and_extra_members_are_kept_out() {
        assert_eq!(said(r#"["OK","ab",false,"rate-limited: slow down","1500"]"#), Some(Said::Ok("ab".into(), false, "rate-limited: slow down".into())));
        assert_eq!(said(r#"["EOSE","q1"]"#), Some(Said::Eose("q1".into())));
        assert_eq!(said(r#"["CLOSED","q1","auth-required: sign in"]"#), Some(Said::Closed("q1".into(), "auth-required: sign in".into())));
        assert_eq!(said(r#"["AUTH","c1"]"#), Some(Said::Auth("c1".into())));
        assert_eq!(said(r#"["WHAT"]"#), None);
        assert_eq!(said("not json"), None);
    }

    #[test]
    fn a_filter_lists_each_part_once() {
        let f = filter(&[1059], &[], &[("p", vec!["aa".into()])], Some(5));
        assert_eq!(json::wire(&f), r##"{"kinds":[1059],"#p":["aa"],"since":5}"##);
    }
}
