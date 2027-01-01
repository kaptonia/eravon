use crate::say::{maybe, num_of, obj, str_of, text};
use crate::web::{Go, Standing, Web};
use eravon_link::link::Link;
use eravon_literals::json::{write, Out, Raw};
use eravon_literals::literals as lit;

#[derive(Clone, Debug, Default)]
pub enum Arrival {
    #[default]
    Nobody,
    Refused(&'static str, String),
    With(Link),
}

impl Arrival {
    pub fn read(entry: Option<&Raw>) -> Arrival {
        let Some(entry) = entry.filter(|e| str_of(e, "state").is_some_and(|s| s != "none")) else { return Arrival::Nobody };
        let refused = |kind, why: String| Arrival::Refused(kind, why);
        let Some(p) = entry.get("pointer").filter(|p| !p.is_null()) else { return refused("link", "no link".to_string()) };
        match str_of(p, "v") {
            Some(v) if v == lit::DOC_LINK => {}
            Some(v) if lit::DOCUMENT_VERSIONS.contains(&v.as_str()) => return refused("notpay", v),
            other => return refused("link", other.unwrap_or_default()),
        }
        let text = |k| str_of(p, k).unwrap_or_default();
        let doc = Out::O(vec![("chainId", maybe(num_of(p, "chainId"), Out::N)), ("hash", Out::S(text("hash"))), ("tx", Out::S(text("tx"))), ("v", Out::S(text("v")))]);
        match eravon_link::link::link(&write(&doc)) {
            Ok(l) => Arrival::With(l),
            Err(f) => refused("link", f.token.name().to_string()),
        }
    }

    pub fn title(&self) -> Option<String> {
        match self {
            Arrival::With(l) => Some(format!("{}…{}", &l.hash[..6], &l.hash[l.hash.len() - 4..])),
            _ => None,
        }
    }
}

pub fn link_bytes(l: &Link) -> Vec<u8> {
    write(&Out::O(vec![("chainId", Out::N(l.chain_id)), ("hash", Out::S(l.hash.clone())), ("tx", Out::S(l.tx.clone())), ("v", Out::S(lit::DOC_LINK.to_string()))]))
}

impl Web {
    fn stopped(&self) -> Option<(&'static str, String)> {
        match &self.arrival {
            Arrival::Nobody => Some(("link", "no link".to_string())),
            Arrival::Refused(kind, why) => Some((kind, why.clone())),
            Arrival::With(l) if self.site.as_ref().is_none_or(|s| !s.serves(l.chain_id)) => Some(("chain", format!("chain {}", l.chain_id))),
            Arrival::With(_) => None,
        }
    }

    pub(crate) fn entry_state(&self) -> Option<&'static str> {
        match (self.stopped(), self.standing()) {
            (Some(("chain", _)), _) => Some("fail-chain"),
            (Some(("notpay", _)), _) => Some("fail-notpay"),
            (Some(_), _) => Some("fail-link"),
            (None, Standing::Absent) => Some("need-key"),
            (None, Standing::Open) => Some(match self.entry_fail.as_ref().map(|(k, _)| *k) {
                Some("nonode") => "fail-nonode",
                Some("down") => "fail-down",
                Some("one") => "fail-one",
                Some("split") => "fail-split",
                Some("wrongchain") => "fail-wrongchain",
                Some("unposted") => "fail-unposted",
                Some(_) => "fail-listing",
                None => "opening",
            }),
            (None, _) => None,
        }
    }

    pub(crate) fn entry_field(&self) -> Out {
        let stopped = self.stopped().or_else(|| self.entry_fail.clone().filter(|_| self.standing() == Standing::Open));
        let chain = match &self.arrival {
            Arrival::With(l) => Some(obj(vec![("name", text(self.name_on(l.chain_id)))])),
            _ => None,
        };
        let state = match (&stopped, self.standing()) {
            (Some(_), _) => "fail",
            (None, Standing::Absent) => "need-key",
            (None, _) => "opening",
        };
        obj(vec![("chain", maybe(chain, |c| c)), ("kind", maybe(stopped.as_ref().map(|(k, _)| *k), text)), ("raw", maybe(stopped.map(|(_, r)| r), text)), ("state", text(state))])
    }

    pub(crate) fn entered(&mut self, here: &str, name: &str) -> Option<Go> {
        if here != "entry" || name != "pl-open" {
            return None;
        }
        self.entry_fail = None;
        let sub = self.entry_state()?;
        let Arrival::With(link) = &self.arrival else {
            return Some(Go::Done(self.go("entry", sub, crate::web::How::Replace, Default::default()).failed()));
        };
        if sub != "opening" {
            return Some(Go::Done(self.go("entry", sub, crate::web::How::Replace, Default::default()).failed()));
        }
        let link = link.clone();
        self.opens_link(link)
    }
}
