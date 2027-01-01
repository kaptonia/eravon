use eravon_literals::json::{read, write, write_in, In, Out};

pub type Refused = (String, String);

pub struct Ask {
    pub key: [u8; 32],
    pub buyer: String,
    pub payout: String,
    pub link: Vec<u8>,
    pub listing: Vec<u8>,
    pub candidate: u64,
    pub seq: Option<u64>,
    pub open_by: u64,
    pub prev: String,
    pub begun: bool,
    pub attachments: Vec<String>,
}

pub struct Got {
    pub offer_digest: String,
    pub order_digest: String,
    pub instance: String,
    pub case_id: String,
    pub sig: String,
    pub receipt: Vec<u8>,
    pub receipt_text: String,
    pub pack: Vec<u8>,
}

pub struct Key {
    pub path: String,
    pub address: String,
    pub key: [u8; 32],
}

pub struct Side {
    pub key: fn(&str) -> Key,
    pub signed: fn(&Ask) -> Result<Got, Refused>,
    pub open_by: fn(u64, u64, u64) -> Result<u64, Refused>,
    pub payout: fn(&str) -> Result<String, Refused>,
    pub passcode: fn(&str) -> &'static str,
}

fn str_of(v: &In, k: &str) -> String {
    v.get(k).and_then(In::as_str).unwrap_or_else(|| panic!("the case names {k}")).to_string()
}

fn int_of(v: &In, k: &str) -> Option<u64> {
    match v.get(k) {
        Some(In::Int(n)) => u64::try_from(*n).ok(),
        _ => None,
    }
}

fn need(v: &In, k: &str) -> u64 {
    int_of(v, k).unwrap_or_else(|| panic!("the case names {k}"))
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).expect("a document is UTF-8")
}

fn refused((name, says): Refused) -> Out {
    Out::O(vec![("refused", Out::S(name)), ("says", Out::S(says))])
}

fn order(side: &Side, me: &Key, ask: &In) -> Out {
    let a = Ask {
        key: me.key,
        buyer: me.address.clone(),
        payout: str_of(ask, "payout"),
        link: str_of(ask, "link").into_bytes(),
        listing: str_of(ask, "listing").into_bytes(),
        candidate: need(ask, "candidate"),
        seq: int_of(ask, "seq"),
        open_by: need(ask, "openBy"),
        prev: str_of(ask, "prev"),
        begun: ask.get("begun") == Some(&In::Bool(true)),
        attachments: ask.get("attachments").and_then(In::as_arr).unwrap_or_default().iter().map(|x| x.as_str().expect("a text").to_string()).collect(),
    };
    match (side.signed)(&a) {
        Err(r) => refused(r),
        Ok(g) => Out::O(vec![
            ("caseId", Out::S(g.case_id)),
            ("instance", Out::S(g.instance)),
            ("offerDigest", Out::S(g.offer_digest)),
            ("orderDigest", Out::S(g.order_digest)),
            ("pack", Out::S(text(&g.pack))),
            ("receipt", Out::S(text(&g.receipt))),
            ("receiptText", Out::S(g.receipt_text)),
            ("sig", Out::S(g.sig)),
        ]),
    }
}

fn answer(side: &Side, me: &Key, group: &str, ask: &In) -> Out {
    match group {
        "orders" => order(side, me, ask),
        "openBy" => (side.open_by)(need(ask, "expiry"), need(ask, "openWindow"), need(ask, "now")).map_or_else(refused, Out::N),
        "payouts" => (side.payout)(&str_of(ask, "typed")).map_or_else(refused, Out::S),
        "passcodes" => Out::S((side.passcode)(&str_of(ask, "typed")).to_string()),
        "keys" => {
            let k = (side.key)(&str_of(ask, "phrase"));
            Out::O(vec![("address", Out::S(k.address)), ("path", Out::S(k.path))])
        }
        other => panic!("no such group: {other}"),
    }
}

pub fn check(file: &[u8], side: &Side) -> (usize, Vec<String>) {
    let (rows, _) = answered(file, side);
    let mut out = Vec::new();
    for (group, name, had, got) in &rows {
        if had == got {
            continue;
        }
        let cells = match (had, got) {
            (In::Obj(a), In::Obj(b)) => {
                let mut keys: Vec<&String> = a.iter().chain(b).map(|(k, _)| k).collect();
                keys.sort();
                keys.dedup();
                keys.into_iter().filter(|k| had.get(k) != got.get(k)).cloned().collect::<Vec<_>>().join(" ")
            }
            _ => String::new(),
        };
        out.push(format!("{group}/{name}: {cells}\n  frozen {}\n  now    {}", text(&write_in(had)), text(&write_in(got))));
    }
    (rows.len(), out)
}

type Row = (String, String, In, In);

pub fn answered(file: &[u8], side: &Side) -> (Vec<Row>, Vec<u8>) {
    let whole = read(file.strip_suffix(b"\n").unwrap_or(file)).expect("the frozen answers read");
    let me = (side.key)(&str_of(&whole, "phrase"));
    let In::Obj(groups) = whole else { panic!("the frozen answers are one object") };
    let (mut rows, mut next) = (Vec::new(), Vec::new());
    for (group, cases) in groups {
        let In::Arr(cases) = cases else {
            next.push((group, cases));
            continue;
        };
        let mut done = Vec::new();
        for case in cases {
            let ask = case.get("ask").expect("a case asks").clone();
            let name = str_of(&case, "name");
            let got = read(&write(&answer(side, &me, &group, &ask))).expect("an answer reads back");
            rows.push((group.clone(), name.clone(), case.get("answer").cloned().unwrap_or(In::Null), got.clone()));
            done.push(In::Obj(vec![("answer".into(), got), ("ask".into(), ask), ("name".into(), In::Str(name))]));
        }
        next.push((group, In::Arr(done)));
    }
    let mut out = write_in(&In::Obj(next));
    out.push(b'\n');
    (rows, out)
}
