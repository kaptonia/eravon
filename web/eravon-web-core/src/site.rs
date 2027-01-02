use crate::say::{arr_of, bool_of, str_of};
use eravon_casepost::file;
use eravon_literals::json::Raw;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    pub id: u64,
    pub name: String,
    pub nodes: Vec<String>,
    pub logs: Option<String>,
    pub sells: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub chains: Vec<Chain>,
    pub trading: bool,
    pub receipts: Option<String>,
    pub orders: Option<String>,
    pub notify: Option<String>,
    pub market: Option<String>,
    pub back: Vec<String>,
    pub home: Option<String>,
    pub relays: Vec<String>,
    pub files: Vec<String>,
}

impl Site {
    pub fn read(v: &Raw) -> Option<Site> {
        let Raw::Obj(chains) = v.get("chains")? else { return None };
        let chains = chains
            .iter()
            .map(|(id, c)| {
                let id = id.parse().ok()?;
                let nodes = arr_of(c, "rpc").iter().filter_map(|n| n.as_str().map(str::to_string)).collect();
                let logs = str_of(c, "logs").filter(|u| !u.trim().is_empty());
                Some(Chain { id, name: str_of(c, "name").unwrap_or_else(|| chain_name(id)), nodes, logs, sells: bool_of(c, "sells").unwrap_or(true) })
            })
            .collect::<Option<Vec<_>>>()?;
        let stations = |k: &str, relay: bool| -> Option<Vec<String>> {
            let all = match v.get(k) {
                None | Some(Raw::Null) => return Some(Vec::new()),
                Some(Raw::Arr(a)) => a,
                _ => return None,
            };
            let mut out: Vec<String> = Vec::new();
            for u in all {
                let u = if relay { file::relay_url(u.as_str()?) } else { file::files_url(u.as_str()?) }.ok()?;
                if !out.contains(&u) {
                    out.push(u);
                }
            }
            Some(out)
        };
        let (relays, files) = (stations("relays", true)?, stations("fileHosts", false)?);
        let api = |k: &str| v.get("api").and_then(|a| str_of(a, k)).filter(|u| !u.trim().is_empty());
        let site = Site { chains, trading: bool_of(v, "trading").unwrap_or(true), receipts: api("receipts"), orders: api("orders"), notify: None, market: str_of(v, "market").and_then(|u| market_of(&u)), home: str_of(v, "home").filter(|u| u.starts_with("https://")), back: arr_of(v, "back").iter().filter_map(|u| u.as_str().map(str::to_string)).collect(), relays, files };
        let notify = api("notifyBind").filter(|u| site.goes_back_to(u));
        Some(Site { notify, ..site })
    }

    pub fn goes_back_to(&self, url: &str) -> bool {
        let Some((host, path)) = placed(url) else { return false };
        self.back.iter().filter_map(|b| placed(b)).any(|(h, p)| h == host && (path == p || path.starts_with(&if p.ends_with('/') { p } else { format!("{p}/") })))
    }

    pub fn serves(&self, chain: u64) -> bool {
        self.chain(chain).is_some_and(|c| c.sells)
    }

    pub fn chain(&self, chain: u64) -> Option<&Chain> {
        self.chains.iter().find(|c| c.id == chain)
    }
}

fn market_of(u: &str) -> Option<String> {
    let u = u.trim().trim_end_matches('/');
    let near = u.strip_prefix("http://").is_some_and(|h| h.starts_with("127.0.0.1:"));
    let host = u.split_once("://")?.1;
    ((near || u.starts_with("https://")) && !host.is_empty() && !host.contains(['/', '?', '#', '@'])).then(|| u.to_string())
}

fn placed(url: &str) -> Option<(String, String)> {
    eravon_buyer::deskops::back::back_ok(url).ok()?;
    let rest = url.get(..8).filter(|s| s.eq_ignore_ascii_case("https://")).and(url.get(8..))?;
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (host, path) = rest.split_once('/').map_or((rest, String::from("/")), |(h, p)| (h, format!("/{p}")));
    let low = path.to_ascii_lowercase().replace("%2e", ".");
    let plain = !path.contains('\\') && !low.split('/').any(|s| s == "." || s == "..");
    plain.then(|| (host.to_ascii_lowercase().trim_end_matches(":443").to_string(), path))
}

pub fn chain_name(id: u64) -> String {
    eravon_literals::constants::network_of(id).map_or_else(|| id.to_string(), |n| n.name.to_string())
}
