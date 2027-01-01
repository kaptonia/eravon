use eravon_literals::json::{write, Out};
use eravon_web_core::say::{list, maybe, obj, text, Lang};
use eravon_web_core::web::Stepped;
use eravon_web_core::{Ask, Done, Turn, What};

pub struct Said {
    pub json: Vec<u8>,
    pub held: Vec<Vec<u8>>,
}

fn part(held: &mut Vec<Vec<u8>>, bytes: Vec<u8>) -> [(&'static str, Out); 2] {
    held.push(bytes);
    let b = held.last().map(Vec::as_slice).unwrap_or_default();
    [("at", Out::N(b.as_ptr() as usize as u64)), ("len", Out::N(b.len() as u64))]
}

pub fn page(v: Out) -> Said {
    Said { json: write(&v), held: Vec::new() }
}

pub fn stepped(s: &Stepped, lang: Lang) -> Said {
    let mut m = s.reply.out(lang);
    m.push(("more", Out::B(s.more)));
    page(Out::O(m))
}

fn asked(held: &mut Vec<Vec<u8>>, a: Ask) -> Out {
    let head = |h: Vec<(&'static str, String)>| list(h, |(k, v)| Out::A(vec![text(k), text(v)]));
    let mut m = match a.what {
        What::Purse { chain, moves, whole, from } => vec![("chain", Out::N(chain)), ("do", text("purse")), ("from", from.map_or(Out::Null, text)), ("moves", list(moves, |x| obj(vec![("data", text(x.data)), ("to", text(x.to)), ("value", text(x.value))]))), ("whole", Out::B(whole))],
        What::Say { line, text: said } => return obj(vec![("do", text("say")), ("line", Out::N(line)), ("text", text(said))]),
        What::Open { url, within_ms } => vec![("do", text("open")), ("url", text(url)), ("withinMs", Out::N(within_ms))],
        What::Put { url, headers, body, within_ms } => {
            let mut m = vec![("do", text("put")), ("headers", head(headers)), ("url", text(url)), ("withinMs", Out::N(within_ms))];
            m.extend(part(held, body));
            m
        }
        What::Post { url, headers, body, most, within_ms } => {
            let mut m = vec![("do", text("post")), ("headers", head(headers)), ("most", Out::N(most)), ("url", text(url)), ("withinMs", Out::N(within_ms))];
            m.extend(part(held, body));
            m
        }
        What::Get { url, headers, most, idle_ms } => vec![("do", text("get")), ("headers", head(headers)), ("idleMs", Out::N(idle_ms)), ("most", Out::N(most)), ("url", text(url))],
        What::Head { url, headers, within_ms } => vec![("do", text("head")), ("headers", head(headers)), ("url", text(url)), ("withinMs", Out::N(within_ms))],
    };
    m.push(("ticket", Out::N(a.ticket)));
    m.sort_by(|x, y| x.0.cmp(y.0));
    Out::O(m)
}

pub fn turn(t: Turn, lang: Lang) -> Said {
    let mut held = Vec::new();
    let save = maybe(t.save, |s| {
        let mut changes = Vec::new();
        for (key, bytes) in s.changes {
            let mut m = vec![("key", text(key))];
            match bytes {
                Some(b) => m.extend(part(&mut held, b)),
                None => m.push(("at", Out::Null)),
            }
            changes.push(Out::O(m));
        }
        obj(vec![("changes", Out::A(changes)), ("id", Out::N(s.id))])
    });
    let give = maybe(t.give, |g| {
        let mut m = vec![("id", Out::N(g.id)), ("name", text(g.name)), ("type", text(g.kind))];
        m.extend(part(&mut held, g.bytes));
        Out::O(m)
    });
    let done = match t.done {
        Done::No => Out::Null,
        Done::Yes => Out::B(true),
        Done::Said(r) => Out::O(r.out(lang)),
    };
    let ask = t.ask.into_iter().map(|a| asked(&mut held, a)).collect();
    let v = obj(vec![("ask", Out::A(ask)), ("done", done), ("drop", list(t.drop, Out::N)), ("give", give), ("save", save), ("stir", Out::B(t.stir)), ("wakeMs", maybe(t.wake_ms, Out::N))]);
    Said { json: write(&v), held }
}
