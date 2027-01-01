use crate::house::post::ops;
use eravon_cli::agent::{self, Handed, Pair, Terms};
use eravon_cli::agentverbs::{Asked, Step};
use eravon_cli::fault::{Fault as Cf, R};
use eravon_literals::json::{read_raw, write, Out, Raw};
use eravon_store::lock::Mode;
use eravon_store::vault::Seat;
use eravon_store::writer;
use eravon_vault::bound::{self, Bound};
use eravon_vault::session::Session;
use eravon_vault::{agent as kept, chains, onboard, vault};

const LABEL: &str = "Grok Bot";
const WITHIN: std::time::Duration = std::time::Duration::from_secs(15);
const RECEIPT_PAGES: usize = 20;
pub const E_KEY_PASSCODE: &str = "E_KEY_PASSCODE";

fn no(token: &str, why: impl Into<String>) -> Cf {
    Cf::Down { layer: "agent", token: token.to_string(), why: why.into() }
}

fn said(n: agent::No) -> Cf {
    no(n.name, n.why)
}

fn down(e: eravon_vault::vfault::Fault) -> Cf {
    eravon_cli::home::down(e)
}

fn words(zh: &'static str, en: &'static str) -> String {
    eravon_cli::out::Said::Words(zh, en).text().to_string()
}

pub fn run(a: &Asked) -> R<Out> {
    match &a.step {
        Step::Pair { wallet, seat } => pair(a, wallet, *seat),
        Step::Import { line } => import(a, line),
    }
}

struct Pairing {
    secret: [u8; 32],
    pair: Pair,
    wallet: String,
}

impl Drop for Pairing {
    fn drop(&mut self) {
        self.secret.iter_mut().for_each(|b| *b = 0);
    }
}

impl Pairing {
    fn bytes(&self) -> Vec<u8> {
        let s = |x: &str| Out::S(x.to_string());
        write(&Out::O(vec![("id", s(&self.pair.id)), ("seat", s(self.pair.seat.word())), ("secret", s(&eravon_terms::form::b64url_encode(&self.secret))), ("until", Out::N(self.pair.until)), ("wallet", s(&self.wallet))]))
    }

    fn read(b: &[u8]) -> Option<Pairing> {
        let v = read_raw(b).ok()?;
        let s = |k: &str| v.get(k).and_then(Raw::as_str).map(str::to_string);
        let secret: [u8; 32] = eravon_terms::form::b64url_decode(&s("secret")?)?.try_into().ok()?;
        Some(Pairing { pair: Pair { half: agent::half(&secret)?, id: s("id")?, seat: agent::seat_of(&s("seat")?)?, until: v.get("until")?.as_u64()? }, secret, wallet: s("wallet")? })
    }

    fn fresh(wallet: &str, seat: Seat, now: u64) -> R<Pairing> {
        let bad = |r: eravon_casepost::refuse::Refusal| no(agent::E_KEY_PAIRING, r.detail);
        let secret = agent::fresh().map_err(bad)?;
        let mut id = [0u8; 8];
        eravon_casepost::refuse::random(&mut id).map_err(bad)?;
        let half = agent::half(&secret).ok_or_else(|| no(agent::E_KEY_PAIRING, "key"))?;
        Ok(Pairing { secret, pair: Pair { half, id: eravon_casepost::hexs::lower(&id), seat, until: now + agent::PAIR_SECS }, wallet: wallet.to_string() })
    }

    fn of(data: &str) -> R<Option<Pairing>> {
        Ok(kept::pairing(data).map_err(down)?.and_then(|b| Pairing::read(&b)))
    }
}

fn passcode_read(at: &str) -> R<Option<String>> {
    let p = std::path::Path::new(at);
    if !p.exists() {
        return Ok(None);
    }
    if !eravon_os::is_owner_only(p).unwrap_or(false) {
        return Err(no(E_KEY_PASSCODE, words("口令档要只有本人可读(权限 600)", "the passcode file must be readable by its owner only (mode 600)")));
    }
    let text = std::fs::read_to_string(p).map_err(|e| no(E_KEY_PASSCODE, format!("{at}: {e}")))?;
    Ok(Some(text.trim().to_string()))
}

fn passcode_made(at: &str) -> R<String> {
    const CHARS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let pin = loop {
        let mut b = [0u8; 64];
        eravon_casepost::refuse::random(&mut b).map_err(|r| no(E_KEY_PASSCODE, r.detail))?;
        let all: String = b.iter().filter(|x| usize::from(**x) < CHARS.len() * 8).map(|x| char::from(CHARS[usize::from(*x) % CHARS.len()])).take(8).collect();
        if all.len() == 8 && eravon_seal::keybox::pin_trouble(&all).is_none() {
            break all;
        }
    };
    if let Some(dir) = std::path::Path::new(at).parent() {
        std::fs::create_dir_all(dir).map_err(|e| no(E_KEY_PASSCODE, format!("{at}: {e}")))?;
    }
    eravon_cli::home::words_out(at, &pin)?;
    Ok(pin)
}

fn dedicated(data: &str, v: &vault::Vault) -> R<bool> {
    if v.identities.is_empty() {
        return Ok(Pairing::of(data)?.is_some());
    }
    let mut all = true;
    for i in &v.identities {
        all &= bound::of(data, &i.address).map_err(down)?.is_some();
    }
    Ok(all)
}

fn opens(a: &Asked, pin: &str) -> R<(Session, bool)> {
    let mut s = Session::locked(&a.data);
    s.unlock(pin).map_err(down)?;
    if !dedicated(&a.data, &s.vault().map_err(down)?)? {
        return Err(no(agent::E_KEY_HOME, words("这个数据夹里有别的身份;专用钥匙要用一个空的新数据夹", "this data folder holds another identity; a key made for an agent needs an empty folder of its own")));
    }
    match writer::take(&a.data).map_err(Cf::from)? {
        Mode::Writer if writer::other_machine(&a.data).map_err(Cf::from)?.is_none() => Ok((s, false)),
        Mode::Reader => Err(Cf::from(eravon_store::fault::Fault::Locked { holder: String::new() })),
        _ if a.take_over => {
            writer::take_over(&a.data).map_err(Cf::from)?;
            Ok((s, true))
        }
        _ => Err(Cf::from(eravon_store::fault::Fault::OtherMachine(words("这个数据夹由另一台电脑写过。云电脑换了一台、数据夹还在的,加 --take-over true 再跑一次;原来那台还在用的不要加", "another computer wrote this data folder. If this is the same agent on a new computer, run it again with --take-over true; leave it out while the other computer is still in use")))),
    }
}

fn pair(a: &Asked, wallet: &str, seat: Seat) -> R<Out> {
    let wallet = agent::wallet_origin(wallet).map_err(said)?;
    let had = vault::exists(&a.data);
    let (pin, made) = match passcode_read(&a.passcode_file)? {
        Some(p) => (p, false),
        None if had => return Err(no(E_KEY_PASSCODE, words("口令档不在了,这个数据夹打不开;请换一个新的数据夹与口令档重新配对", "the passcode file is gone, so this data folder cannot be opened; pair again with a new folder and a new passcode file"))),
        None => (passcode_made(&a.passcode_file)?, true),
    };
    if !had {
        kept::empty(&a.data, &pin).map_err(down)?;
        vault::lock_now();
    }
    let (s, took) = if had {
        opens(a, &pin)?
    } else {
        let mut s = Session::locked(&a.data);
        s.unlock(&pin).map_err(down)?;
        (s, false)
    };
    if let Some(i) = s.vault().map_err(down)?.identities.first() {
        if a.take_over {
            return Ok(eravon_cli::answer::ok(vec![("address", Out::S(i.address.clone())), ("data", Out::S(a.data.clone())), ("key", Out::S("already".into())), ("passcodeFile", Out::S(a.passcode_file.clone())), ("passcodeMade", Out::B(false)), ("seat", Out::S(i.seat.word().into())), ("takenOver", Out::B(took))]));
        }
        return Err(no(agent::E_KEY_HAVE, i.address.clone()));
    }
    let p = match Pairing::of(&a.data)?.filter(|p| p.pair.seat == seat) {
        Some(p) if p.wallet == wallet && p.pair.until > a.now => p,
        Some(mut p) => {
            p.wallet = wallet;
            p.pair.until = a.now + agent::PAIR_SECS;
            p
        }
        None => Pairing::fresh(&wallet, seat, a.now)?,
    };
    kept::keep_pairing(&a.data, &p.bytes()).map_err(down)?;
    Ok(eravon_cli::answer::ok(vec![
        ("data", Out::S(a.data.clone())),
        ("id", Out::S(p.pair.id.clone())),
        ("link", Out::S(p.pair.link(&p.wallet))),
        ("passcodeFile", Out::S(a.passcode_file.clone())),
        ("passcodeMade", Out::B(made)),
        ("seat", Out::S(seat.word().into())),
        ("until", Out::N(p.pair.until)),
        ("wallet", Out::S(p.wallet.clone())),
    ]))
}

fn unpaired() -> Cf {
    no(agent::E_KEY_PAIRING, words("这一行是给另一次配对加密的,这台电脑打不开。请重新跑 agent-pair,把新的配对链接发给本人,由本人在网页钱包里把同一把钥匙再交一次", "this line was sealed for another pairing and cannot be opened here. Run agent-pair again and send the person the new link, so that they hand over the same key once more in the web wallet"))
}

fn incomplete() -> Cf {
    no(agent::E_KEY_LINE, words("这一行不完整,请本人重新复制整行再发一次", "the line is not whole: ask the person to copy all of it and send it again"))
}

fn import(a: &Asked, line: &str) -> R<Out> {
    if !vault::exists(&a.data) {
        return Err(unpaired());
    }
    let Some(pin) = passcode_read(&a.passcode_file)? else {
        return Err(no(E_KEY_PASSCODE, words("口令档不在了,这个数据夹打不开;请换一个新的数据夹与口令档重新配对", "the passcode file is gone, so this data folder cannot be opened; pair again with a new folder and a new passcode file")));
    };
    let (s, _) = opens(a, &pin)?;
    let p = Pairing::of(&a.data)?.ok_or_else(unpaired)?;
    let h = agent::opened(line, &p.secret).map_err(|n| match n.name {
        agent::E_KEY_PAIRING => unpaired(),
        _ => incomplete(),
    })?;
    let now = s.vault().map_err(down)?.identities.first().map(|i| (i.address.clone(), i.seat));
    let (address, what) = match &h {
        Handed::Key { terms, id, owner, site, key } => {
            if *id != p.pair.id || terms.seat != p.pair.seat {
                return Err(unpaired());
            }
            let fresh = |t: &Terms| Bound { seat: t.seat, payout: t.payout.clone(), fund: t.fund.clone(), chains: t.chains.clone(), owner: owner.clone(), at: t.at, wallet: p.wallet.clone(), site: site.clone() };
            match now {
                Some((had, _)) if had.eq_ignore_ascii_case(&terms.address) => {
                    let b = registered(&a.data, &had)?;
                    let what = again(&b, terms, owner)?;
                    if what {
                        registers(a, &s, &had, &fresh(terms))?;
                    }
                    (had, if what { "changed" } else { "already" })
                }
                Some((had, _)) => return Err(no(agent::E_KEY_HAVE, had)),
                None => {
                    let address = kept::add(&s, terms.seat, LABEL, *key).map_err(down)?;
                    registers(a, &s, &address, &fresh(terms))?;
                    (address, "added")
                }
            }
        }
        Handed::Change { terms, sig } => {
            let Some((had, _)) = now else { return Err(unpaired()) };
            let b = registered(&a.data, &had)?;
            let before = Terms { address: had.to_ascii_lowercase(), seat: b.seat, payout: b.payout.clone(), fund: b.fund.clone(), chains: b.chains.clone(), at: b.at };
            let new = agent::fits_after(terms, sig, &b.owner, &before).map_err(said)?;
            if new {
                registers(a, &s, &had, &Bound { payout: terms.payout.clone(), fund: terms.fund.clone(), chains: terms.chains.clone(), at: terms.at, ..b })?;
            }
            (had, if new { "changed" } else { "already" })
        }
    };
    let b = registered(&a.data, &address)?;
    let laid = kept::lay_chains(&a.data, &address, &b.chains).map_err(down)?;
    let messages = messages(a, &s);
    let orders = if b.seat == Seat::Buyer { orders(a, &s, &address, &b) } else { Out::Null };
    let chains = laid.iter().map(|(c, n)| Out::O(vec![("chainId", Out::N(*c)), ("nodes", Out::N(*n as u64))])).collect();
    Ok(eravon_cli::answer::ok(vec![
        ("address", Out::S(address)),
        ("at", Out::N(b.at)),
        ("chains", Out::A(chains)),
        ("fund", b.fund.map_or(Out::Null, Out::S)),
        ("key", Out::S(what.into())),
        ("messages", messages),
        ("orders", orders),
        ("payout", Out::S(b.payout)),
        ("seat", Out::S(b.seat.word().into())),
        ("wallet", Out::S(b.wallet)),
    ]))
}

fn again(had: &Bound, t: &Terms, owner: &str) -> R<bool> {
    if !had.owner.eq_ignore_ascii_case(owner) {
        return Err(no(agent::E_KEY_OWNER, t.address.clone()));
    }
    if t.at < had.at {
        return Err(no(agent::E_KEY_OLDER, t.at.to_string()));
    }
    if let Some(c) = had.chains.iter().find(|c| !t.chains.contains(c)) {
        return Err(no(agent::E_KEY_CHAINS, c.to_string()));
    }
    Ok(t.at > had.at)
}

fn registered(data: &str, address: &str) -> R<Bound> {
    bound::of(data, address).map_err(down)?.ok_or_else(|| no(agent::E_KEY_HOME, address.to_string()))
}

fn registers(a: &Asked, s: &Session, address: &str, b: &Bound) -> R<()> {
    let first = b.chains.first().copied().unwrap_or_default();
    onboard::seat(s.data(), b.seat, address, chains::Ground::On(first), a.now).map_err(down)?;
    eravon_vault::store::change_identity(s.data(), address, |t| eravon_payways::ways::bind(t, b)).map_err(Cf::from)
}

fn messages(a: &Asked, s: &Session) -> Out {
    let on = match ops::write_set(&a.data, a.now, |p| {
        p.on = true;
        Ok(())
    }) {
        Ok(p) => p,
        Err(e) => return Out::O(vec![("on", Out::B(false)), ("published", Out::N(0)), ("why", Out::S(e))]),
    };
    let now = crate::house::post::clock(None);
    let all = ops::publish_every(s, &a.data, &on, now, true);
    let took = all.iter().filter(|(_, why)| why.is_none()).count() as u64;
    let why = if took == 0 { all.iter().find_map(|(u, w)| w.as_ref().map(|(n, d)| format!("{n}: {u} {d}"))).or_else(|| Some("E_MSG_RELAY_DOWN".into())) } else { None };
    Out::O(vec![("on", Out::B(true)), ("published", Out::N(took)), ("why", why.map_or(Out::Null, Out::S))])
}

struct Told {
    chain: u64,
    receipt: String,
}

fn market(b: &Bound) -> Option<String> {
    let host = b.site.as_str();
    if host.is_empty() {
        return None;
    }
    Some(format!("{}{host}/api/receipts", if host.starts_with("127.0.0.1:") { "http://" } else { "https://" }))
}

fn posted(url: &str, body: Vec<(&'static str, Out)>) -> Result<Raw, String> {
    let t = eravon_net::parse(url).ok_or_else(|| url.to_string())?;
    let limits = eravon_net::Limits { deadline: WITHIN, ..eravon_net::limits() };
    let got = eravon_net::post_json(&t, &write(&Out::O(body)), &limits, eravon_net::Ask::Once).map_err(|f| format!("{f:?}"))?;
    match got.status {
        200..=299 => read_raw(&got.body).map_err(str::to_string),
        s => Err(s.to_string()),
    }
}

fn receipts(url: &str, site: &str, s: &Session, me: &str) -> Result<Vec<Told>, String> {
    let text = |v: &Raw, k: &str| v.get(k).and_then(Raw::as_str).map(str::to_string);
    let v = posted(&format!("{url}/challenge"), vec![("address", Out::S(me.to_string()))])?;
    let nonce = text(&v, "nonce").filter(|n| n.len() == 32 && n.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("nonce")?;
    let expires = v.get("expires").and_then(Raw::as_u64).ok_or("expires")?;
    let host = site.split(':').next().unwrap_or_default();
    let sig = s.sign_text_for(me, &agent::receipts_text(host, me, &nonce, expires)).map_err(|e| e.name().to_string())?;
    let mut out = Vec::new();
    let mut after: Option<Out> = None;
    for _ in 0..RECEIPT_PAGES {
        let mut ask = vec![("address", Out::S(me.to_string())), ("expires", Out::N(expires)), ("nonce", Out::S(nonce.clone())), ("sig", Out::S(eravon::hexfmt::encode(&sig)))];
        if let Some(a) = after.take() {
            ask.insert(1, ("after", a));
        }
        let v = posted(&format!("{url}/fetch"), ask)?;
        let Some(Raw::Arr(all)) = v.get("receipts") else { return Err("receipts".into()) };
        out.extend(all.iter().filter_map(|x| Some(Told { chain: x.get("chain")?.as_u64()?, receipt: text(x, "receipt")? })));
        after = match v.get("after") {
            Some(Raw::Str(x)) => Some(Out::S(x.clone())),
            Some(x) => x.as_u64().map(Out::N),
            None => None,
        };
        if after.is_none() || !matches!(v.get("more"), Some(Raw::Bool(true))) {
            break;
        }
    }
    Ok(out)
}

fn orders(a: &Asked, s: &Session, me: &str, b: &Bound) -> Out {
    let n = |x: usize| Out::N(x as u64);
    let answer = |found: usize, kept: usize, missed: Vec<String>, why: Option<String>| Out::O(vec![("found", n(found)), ("kept", n(kept)), ("missed", Out::A(missed.into_iter().map(Out::S).collect())), ("why", why.map_or(Out::Null, Out::S))]);
    let Some(url) = market(b) else { return Out::Null };
    let all = match receipts(&url, &b.site, s, me) {
        Ok(all) => all,
        Err(why) => return answer(0, 0, Vec::new(), Some(format!("{}: {why}", b.site))),
    };
    let store = match eravon_vault::store::open_write(&a.data, "eravon", a.now) {
        Ok(x) => x,
        Err(e) => return answer(all.len(), 0, Vec::new(), Some(format!("{}: {}", e.name(), e.detail()))),
    };
    let mine = |r: &str| eravon_link::transport::decode_receipt(r.as_bytes()).is_ok_and(|(_, x)| x.buyer_key.eq_ignore_ascii_case(me));
    let (mut kept, mut missed) = (0, Vec::new());
    for t in all.iter().filter(|t| b.chains.contains(&t.chain) && mine(&t.receipt)) {
        let f = eravon_cli::shared::Flags::named(&[("address", me)]);
        let c = match s.fork() {
            Ok(x) => eravon_cli::home::session_ctx(a.data.clone(), a.now, "eravon".into(), Seat::Buyer, x),
            Err(e) => return answer(all.len(), kept, missed, Some(e.name().to_string())),
        };
        let made = eravon_cli::shared::wire_on(&f, &c, Some(me), t.chain).map_err(|e| e.name().to_string()).and_then(|w| agent::rebuilt(&w, t.receipt.as_bytes()).map_err(|x| x.name));
        match made {
            Ok(Some(pack)) => match eravon_cli::buyer::keep_pack(&store, me, &pack, a.now) {
                Ok(new) => kept += usize::from(new.is_some()),
                Err(e) => missed.push(e.name().to_string()),
            },
            Ok(None) => missed.push(eravon_cli::buyer::E_RECEIPT_NO_TERMS.to_string()),
            Err(name) => missed.push(name),
        }
    }
    answer(all.len(), kept, missed, None)
}
