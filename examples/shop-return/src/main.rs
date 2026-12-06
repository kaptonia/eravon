use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

const STATUS_SELECTOR: &str = "0x200d2ed2";
const BALANCE_SELECTOR: &str = "0x70a08231";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Back {
    status: String,
    receipt: String,
    chain: String,
    order: String,
    open_tx: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Pasted {
    instance: String,
    case_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum State {
    Waiting,
    Checked(Back),
    Refused(String),
}

trait Seller {
    fn paste(&self, receipt: &str) -> Result<Pasted, String>;
}

trait Chain {
    fn phase(&self, at: &str) -> Result<u64, String>;
    fn balance(&self, token: &str, at: &str) -> Result<u128, String>;
    fn opened_by(&self, tx: &str, case_id: &str) -> Result<bool, String>;
}

struct Shop {
    public: String,
    link: String,
    token: String,
    price: u128,
    chain_id: String,
}

fn check(back: &Back, shop: &Shop, seller: &dyn Seller, chain: &dyn Chain) -> Result<(), String> {
    if back.chain != shop.chain_id {
        return Err(format!("the return names chain {}, the shop sells on {}", back.chain, shop.chain_id));
    }
    let p = seller.paste(&back.receipt)?;
    if !p.instance.eq_ignore_ascii_case(&back.order) {
        return Err(format!("the receipt derives {}, the return says {}", p.instance, back.order));
    }
    match back.status.as_str() {
        "opened" => {
            if chain.phase(&back.order)? == 0 {
                return Err("the order contract is not opened on chain".into());
            }
            if !back.open_tx.is_empty() && !chain.opened_by(&back.open_tx, &p.case_id)? {
                return Err("the opening transaction does not carry this case".into());
            }
            Ok(())
        }
        "paid" => {
            let held = chain.balance(&shop.token, &back.order)?;
            if held < shop.price {
                return Err(format!("the budget address holds {held}, the price is {}", shop.price));
            }
            Ok(())
        }
        other => Err(format!("unknown status {other:?}")),
    }
}

fn pasted_of(answer: &str) -> Result<Pasted, String> {
    let field = |k: &str| answer.split(&format!("\"{k}\":\"")).nth(1).and_then(|x| x.split('"').next()).map(str::to_string);
    match (field("instance"), field("caseId")) {
        (Some(instance), Some(case_id)) if answer.contains("\"ok\":true") => Ok(Pasted { instance, case_id }),
        _ => Err(format!("seller-receipt-paste refused the receipt: {answer}")),
    }
}

struct Cli {
    eravon: String,
    data: String,
    passcode_file: String,
}

impl Seller for Cli {
    fn paste(&self, receipt: &str) -> Result<Pasted, String> {
        let out = std::process::Command::new(&self.eravon)
            .args(["seller-receipt-paste", "--data", &self.data, "--passcode-file", &self.passcode_file, "--receipt", receipt])
            .output()
            .map_err(|e| format!("eravon does not run: {e}"))?;
        pasted_of(&String::from_utf8_lossy(&out.stdout))
    }
}

struct Rpc {
    url: String,
}

impl Rpc {
    fn call(&self, method: &str, params: &str) -> Result<String, String> {
        let rest = self.url.strip_prefix("http://").ok_or("the example reads a plain http node")?;
        let (host, path) = match rest.split_once('/') {
            Some((h, p)) => (h, format!("/{p}")),
            None => (rest, "/".to_string()),
        };
        let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#);
        let mut s = TcpStream::connect(host).map_err(|e| format!("{host}: {e}"))?;
        write!(s, "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).map_err(|e| e.to_string())?;
        let mut got = String::new();
        s.read_to_string(&mut got).map_err(|e| e.to_string())?;
        let answer = got.split_once("\r\n\r\n").map(|x| x.1).unwrap_or_default();
        if answer.contains("\"error\"") {
            return Err(format!("{method}: {answer}"));
        }
        Ok(answer.to_string())
    }

    fn result(&self, method: &str, params: &str) -> Result<String, String> {
        let a = self.call(method, params)?;
        a.split("\"result\":\"").nth(1).and_then(|x| x.split('"').next()).map(str::to_string).ok_or_else(|| format!("{method}: {a}"))
    }
}

fn word(hex: &str, i: usize) -> Option<&str> {
    hex.trim_start_matches("0x").get(i * 64..(i + 1) * 64)
}

impl Chain for Rpc {
    fn phase(&self, at: &str) -> Result<u64, String> {
        let r = self.result("eth_call", &format!(r#"[{{"to":"{at}","data":"{STATUS_SELECTOR}"}},"latest"]"#))?;
        word(&r, 0).and_then(|w| u64::from_str_radix(&w[48..], 16).ok()).ok_or_else(|| format!("status() of {at} reads {r}"))
    }

    fn balance(&self, token: &str, at: &str) -> Result<u128, String> {
        let data = format!("{BALANCE_SELECTOR}{:0>64}", at.trim_start_matches("0x"));
        let r = self.result("eth_call", &format!(r#"[{{"to":"{token}","data":"{data}"}},"latest"]"#))?;
        word(&r, 0).and_then(|w| u128::from_str_radix(&w[32..], 16).ok()).ok_or_else(|| format!("balanceOf reads {r}"))
    }

    fn opened_by(&self, tx: &str, case_id: &str) -> Result<bool, String> {
        let r = self.call("eth_getTransactionReceipt", &format!(r#"["{tx}"]"#))?.to_ascii_lowercase();
        Ok(r.contains("\"status\":\"0x1\"") && r.contains(case_id.trim_start_matches("0x").to_ascii_lowercase().as_str()))
    }
}

fn b64url(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..c.len() + 1 {
            out.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

fn call_form(link: &str, back: &str) -> Option<String> {
    let e = link.trim().strip_prefix("eravon://open?e=")?;
    Some(format!("eravon://launch?e={e}&back={}", b64url(back.as_bytes())))
}

fn unescape(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(x)) => {
                out.push(x);
                i += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                i += 1;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query(target: &str) -> (String, BTreeMap<String, String>) {
    let (path, q) = target.split_once('?').unwrap_or((target, ""));
    let map = q.split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (unescape(k), unescape(v))).collect();
    (path.to_string(), map)
}

fn back_of(q: &BTreeMap<String, String>) -> Back {
    let g = |k: &str| q.get(k).cloned().unwrap_or_default();
    Back { status: g("eravon_status"), receipt: g("eravon_receipt"), chain: g("eravon_chain"), order: g("eravon_order"), open_tx: g("eravon_open_tx") }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn page(title: &str, refresh: bool, body: &str) -> String {
    let meta = if refresh { r#"<meta http-equiv="refresh" content="3">"# } else { "" };
    format!("<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title>{meta}</head><body style=\"font-family:sans-serif;max-width:40em;margin:2em auto\">{body}</body></html>", escape(title))
}

struct Server {
    shop: Shop,
    seller: Box<dyn Seller + Send + Sync>,
    chain: Box<dyn Chain + Send + Sync>,
    orders: Mutex<BTreeMap<u64, State>>,
}

impl Server {
    fn answer(&self, target: &str) -> (u16, String, Option<String>) {
        let (path, q) = query(target);
        let n = q.get("o").and_then(|x| x.parse::<u64>().ok());
        let mut orders = self.orders.lock().unwrap_or_else(|e| e.into_inner());
        match (path.as_str(), n) {
            ("/", _) => {
                let n = orders.keys().last().map_or(1, |k| k + 1);
                orders.insert(n, State::Waiting);
                (303, String::new(), Some(format!("/order?o={n}")))
            }
            ("/order", Some(n)) => match orders.get(&n) {
                None => (404, page("Not found", false, "<p>No such order.</p>"), None),
                Some(State::Waiting) => {
                    let back = format!("{}/paid?o={n}", self.shop.public);
                    let href = call_form(&self.shop.link, &back).unwrap_or_default();
                    (200, page("Order", true, &format!("<h1>Order {n}</h1><p>Price {}</p><p><a href=\"{}\">Pay with Eravon</a></p><p>Waiting for payment.</p>", self.shop.price, escape(&href))), None)
                }
                Some(State::Checked(b)) => (200, page("Paid", false, &format!("<h1>Order {n}: checked on chain</h1><p>{}</p><p>Order contract {}</p>", if b.status == "opened" { "Paid and opened" } else { "Paid; waiting to open" }, escape(&b.order))), None),
                Some(State::Refused(why)) => (200, page("Not checked", false, &format!("<h1>Order {n}: not checked</h1><p>{}</p>", escape(why))), None),
            },
            ("/paid", Some(n)) if orders.contains_key(&n) => {
                let back = back_of(&q);
                let state = match check(&back, &self.shop, self.seller.as_ref(), self.chain.as_ref()) {
                    Ok(()) => State::Checked(back.clone()),
                    Err(why) => State::Refused(why),
                };
                orders.insert(n, state);
                (303, String::new(), Some(format!("/order?o={n}")))
            }
            _ => (404, page("Not found", false, "<p>Not found.</p>"), None),
        }
    }
}

fn serve(server: Arc<Server>, mut s: TcpStream) {
    let mut buf = [0u8; 8192];
    let n = s.read(&mut buf).unwrap_or(0);
    let head = String::from_utf8_lossy(&buf[..n]);
    let target = head.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("/").to_string();
    let (code, body, to) = server.answer(&target);
    let reason = match code {
        200 => "OK",
        303 => "See Other",
        _ => "Not Found",
    };
    let location = to.map(|t| format!("Location: {t}\r\n")).unwrap_or_default();
    let _ = write!(s, "HTTP/1.1 {code} {reason}\r\n{location}Content-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let need = |name: &str| flag(&args, name).unwrap_or_else(|| {
        eprintln!("usage: shop-return --listen <addr> --public <https base> --link <payment link> --token <address> --price <units> --chain <id> --rpc <http node> --eravon <path> --data <seller data root> --passcode-file <file>; missing {name}");
        std::process::exit(2)
    });
    let shop = Shop { public: need("--public"), link: need("--link"), token: need("--token"), price: need("--price").parse().unwrap_or(0), chain_id: need("--chain") };
    let server = Arc::new(Server {
        shop,
        seller: Box::new(Cli { eravon: need("--eravon"), data: need("--data"), passcode_file: need("--passcode-file") }),
        chain: Box::new(Rpc { url: need("--rpc") }),
        orders: Mutex::new(BTreeMap::new()),
    });
    let listen = need("--listen");
    let l = TcpListener::bind(&listen).unwrap_or_else(|e| {
        eprintln!("cannot listen on {listen}: {e}");
        std::process::exit(1)
    });
    for s in l.incoming().flatten() {
        let server = server.clone();
        std::thread::spawn(move || serve(server, s));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        instance: String,
        phase: u64,
        balance: u128,
        opened: bool,
    }

    impl Seller for Fake {
        fn paste(&self, receipt: &str) -> Result<Pasted, String> {
            if receipt.starts_with("eravon-receipt:") { Ok(Pasted { instance: self.instance.clone(), case_id: "0xc0".into() }) } else { Err("not a receipt".into()) }
        }
    }

    impl Chain for Fake {
        fn phase(&self, _at: &str) -> Result<u64, String> {
            Ok(self.phase)
        }
        fn balance(&self, _token: &str, _at: &str) -> Result<u128, String> {
            Ok(self.balance)
        }
        fn opened_by(&self, _tx: &str, _case_id: &str) -> Result<bool, String> {
            Ok(self.opened)
        }
    }

    fn shop() -> Shop {
        Shop { public: "https://shop.example".into(), link: "eravon://open?e=AAAA".into(), token: "0xt".into(), price: 100, chain_id: "1".into() }
    }

    fn back(status: &str) -> Back {
        Back { status: status.into(), receipt: "eravon-receipt:AAAA".into(), chain: "1".into(), order: "0xA1".into(), open_tx: if status == "opened" { "0xo".into() } else { String::new() } }
    }

    #[test]
    fn a_return_is_taken_only_when_the_receipt_and_the_chain_agree() {
        let good = Fake { instance: "0xa1".into(), phase: 1, balance: 100, opened: true };
        assert_eq!(check(&back("opened"), &shop(), &good, &good), Ok(()));
        assert_eq!(check(&back("paid"), &shop(), &good, &good), Ok(()));
        let other = Fake { instance: "0xa2".into(), ..good };
        assert!(check(&back("opened"), &shop(), &other, &other).is_err(), "the receipt derives another order");
        let closed = Fake { instance: "0xa1".into(), phase: 0, balance: 100, opened: true };
        assert!(check(&back("opened"), &shop(), &closed, &closed).is_err(), "said opened, not opened on chain");
        let short = Fake { instance: "0xa1".into(), phase: 0, balance: 99, opened: false };
        assert!(check(&back("paid"), &shop(), &short, &short).is_err(), "said paid, the budget address holds less");
        let wrong_tx = Fake { instance: "0xa1".into(), phase: 1, balance: 100, opened: false };
        assert!(check(&back("opened"), &shop(), &wrong_tx, &wrong_tx).is_err(), "the opening transaction is another case's");
        let mut forged = back("paid");
        forged.receipt = "made up".into();
        assert!(check(&forged, &shop(), &short, &short).is_err());
        let mut elsewhere = back("paid");
        elsewhere.chain = "10".into();
        assert!(check(&elsewhere, &shop(), &short, &short).is_err());
    }

    #[test]
    fn the_return_page_takes_the_parameters_eravon_adds() {
        let (path, q) = query("/paid?o=7&eravon_status=opened&eravon_receipt=eravon-receipt:AB-_&eravon_chain=1&eravon_order=0xa1&eravon_open_tx=0xo");
        assert_eq!(path, "/paid");
        assert_eq!(q.get("o").map(String::as_str), Some("7"));
        assert_eq!(back_of(&q), Back { status: "opened".into(), receipt: "eravon-receipt:AB-_".into(), chain: "1".into(), order: "0xa1".into(), open_tx: "0xo".into() });
        assert_eq!(query("/paid?eravon_receipt=eravon-receipt%3AAB").1.get("eravon_receipt").map(String::as_str), Some("eravon-receipt:AB"));
    }

    #[test]
    fn the_pay_key_carries_the_link_and_this_order_as_the_return_address() {
        assert_eq!(call_form("eravon://open?e=AAAA", "https://shop.example/paid?o=7").as_deref(), Some("eravon://launch?e=AAAA&back=aHR0cHM6Ly9zaG9wLmV4YW1wbGUvcGFpZD9vPTc"));
        assert_eq!(call_form("not a link", "x"), None);
    }

    #[test]
    fn an_order_goes_from_waiting_to_checked_through_the_return_page() {
        let s = Server { shop: shop(), seller: Box::new(Fake { instance: "0xa1".into(), phase: 1, balance: 100, opened: true }), chain: Box::new(Fake { instance: "0xa1".into(), phase: 1, balance: 100, opened: true }), orders: Mutex::new(BTreeMap::new()) };
        assert_eq!(s.answer("/").2.as_deref(), Some("/order?o=1"));
        assert!(s.answer("/order?o=1").1.contains("eravon://launch?e=AAAA&amp;back="));
        assert_eq!(s.answer("/paid?o=1&eravon_status=opened&eravon_receipt=eravon-receipt:AA&eravon_chain=1&eravon_order=0xa1&eravon_open_tx=0xo").2.as_deref(), Some("/order?o=1"));
        assert!(s.answer("/order?o=1").1.contains("checked on chain"));
        assert_eq!(s.answer("/paid?o=9&eravon_status=opened").0, 404, "a return for an order the shop never made");
    }
}
