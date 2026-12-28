use eravon::json::Value;
use zikaron_anchor::rpc::Endpoint;
use zikaron_anchor::scan as family;
use zikaron_anchor::settled::Settling;
use zikaron_anchor::wire::W;

pub use zikaron_anchor::scan::*;

fn floor(chain: u64, filter: &LogFilter, from: u64) -> u64 {
    crate::deploy::logs_from(chain, &filter.addresses, from)
}

pub fn logs_agreed(nodes: Vec<Box<dyn Endpoint + Send>>, chain: u64, filter: &LogFilter, from: u64, to: u64) -> AgreedLogs {
    crate::seam();
    family::logs_agreed(nodes, chain, filter, floor(chain, filter, from), to)
}

pub fn logs_judged_over(ep: &mut dyn Endpoint, chain: u64, filter: &LogFilter, from: u64, to: u64, nodes: &str) -> Result<Vec<W>, Refusal> {
    crate::seam();
    family::logs_judged_over(ep, chain, filter, floor(chain, filter, from), to, nodes)
}

pub fn logs_ahead<'e>(nodes: &mut [&mut (dyn Endpoint + Send + 'e)], chain: u64, reads: &[(&LogFilter, u64, u64)], nodes_list: Option<&str>) {
    crate::seam();
    let reads: Vec<(&LogFilter, u64, u64)> = reads.iter().map(|(f, from, to)| (*f, floor(chain, f, *from), *to)).collect();
    family::logs_ahead(nodes, chain, &reads, nodes_list)
}

#[allow(clippy::type_complexity)]
pub fn run_picked(basis_bytes: &[u8], endpoints: &mut Vec<(u64, &mut (dyn Endpoint + Send))>, known: &Known, nodes: &[(u64, String)], pick: &Pick) -> Result<Result<(Scanned, Emitters, Sightings, Vec<Settling>), Value>, Refusal> {
    crate::seam();
    family::run_picked(basis_bytes, endpoints, known, nodes, pick)
}

pub fn fragment(s: &Scanned) -> Value {
    crate::seam();
    family::fragment(s)
}
