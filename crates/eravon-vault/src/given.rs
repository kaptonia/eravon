use std::sync::Mutex;

static NODES: Mutex<Option<(u64, Vec<String>)>> = Mutex::new(None);

pub fn ask_only(chain: u64, nodes: Vec<String>) {
    *NODES.lock().unwrap_or_else(|e| e.into_inner()) = (!nodes.is_empty()).then_some((chain, nodes));
}

pub fn nodes_on(chain: u64) -> Option<Vec<String>> {
    NODES.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|(c, _)| *c == chain).map(|(_, n)| n.clone())
}
