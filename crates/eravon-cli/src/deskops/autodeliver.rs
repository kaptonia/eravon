use eravon_goods::goods::auto::{self, Content, File, Mode, Plan, Settings, State, Unit};
use eravon_goods::goods::{self as g1, limit};

pub const E_AUTO_COMPANY: &str = "E_AUTO_COMPANY";
pub const E_AUTO_EMPTY: &str = "E_AUTO_EMPTY";
pub const E_AUTO_FILE: &str = "E_AUTO_FILE";
pub const E_AUTO_TEXT: &str = "E_AUTO_TEXT";
pub const E_AUTO_MANY: &str = "E_AUTO_MANY";
pub const NAMES: [&str; 5] = [E_AUTO_COMPANY, E_AUTO_EMPTY, E_AUTO_FILE, E_AUTO_TEXT, E_AUTO_MANY];

pub const NOTE: &str = "自动交付";
pub const SOON: u64 = 86_400;

pub type Said = (String, String);

fn no<T>(name: &str, detail: impl Into<String>) -> Result<T, Said> {
    Err((name.to_string(), detail.into()))
}

pub struct Desk<'a> {
    pub data: &'a str,
    pub writer: &'a str,
    pub me: &'a str,
    pub now: u64,
}

pub enum Item {
    Text(String),
    File(String, Vec<u8>),
}

fn group_of(data: &str, me: &str, id: &str) -> Result<String, Said> {
    g1::record(data, me, id).map(|r| g1::group_of(&r)).map_err(|e| e.said())
}

fn text_ok(t: &str) -> Result<(), Said> {
    let n = t.chars().count();
    if n > auto::TEXT_MAX { no(E_AUTO_TEXT, format!("{n} characters; at most {}", auto::TEXT_MAX)) } else { Ok(()) }
}

fn file_ok(name: &str, bytes: &[u8]) -> Result<(), Said> {
    if bytes.len() as u64 > auto::FILE_MAX {
        return no(E_AUTO_FILE, format!("{name}: over 16 MiB"));
    }
    if name.trim().is_empty() { no(E_AUTO_FILE, "a file without a name") } else { Ok(()) }
}

pub fn view(data: &str, me: &str, id: &str) -> Result<Settings, Said> {
    auto::load(data, me, &group_of(data, me, id)?).map_err(|e| e.said())
}

fn opened(data: &str, me: &str, group: &str) -> Vec<eravon_watch::order::Order> {
    let docs = limit::docs(data, me).unwrap_or_default().into_iter().find(|(g, _)| g == group).map(|(_, d)| d).unwrap_or_default();
    eravon_watch::order::all(data, me)
        .unwrap_or_default()
        .into_iter()
        .filter(|o| o.state == eravon_watch::order::State::Deployed)
        .filter(|o| eravon_watch::limit::terms_of(data, me, o).is_some_and(|h| docs.contains(&h)))
        .collect()
}

struct Book<'a> {
    data: &'a str,
    me: &'a str,
    ended: eravon_orders::ended::Record,
}

impl<'a> Book<'a> {
    fn of(data: &'a str, me: &'a str) -> Book<'a> {
        Book { data, me, ended: eravon_orders::ended::known() }
    }

    fn over(&self, x: &Settings, o: &eravon_watch::order::Order) -> bool {
        x.gone.contains(&o.id) || self.ended.contains_key(&(eravon_watch::poll::order_chain(self.data, self.me, o), o.instance.to_ascii_lowercase())) || eravon_deliver::deliver::delivery(self.data, self.me, o).is_some()
    }

    fn takes(&self, x: &Settings, o: &eravon_watch::order::Order) -> bool {
        !x.units.iter().any(|u| u.order == o.id)
            && !self.over(x, o)
            && match auto::plan(self.data, self.me, &o.id) {
                Ok(Some(p)) => !p.state.over() && !p.fixed(),
                _ => !x.skip.contains(&o.id),
            }
    }

    fn count(&self, x: &mut Settings, open: &[eravon_watch::order::Order]) -> Vec<String> {
        let waits: Vec<String> = open.iter().filter(|o| self.takes(x, o)).map(|o| o.id.clone()).collect();
        x.before = open.iter().filter(|o| !waits.contains(&o.id) && !x.units.iter().any(|u| u.order == o.id)).count() as u64;
        waits
    }
}

fn unwritten(data: &str, me: &str) -> Vec<Stood> {
    let sets: Vec<Settings> = auto::on(data, me).unwrap_or_default().into_iter().filter(|x| x.mode == Mode::Each).collect();
    if sets.is_empty() {
        return Vec::new();
    }
    let missed = |p: &Plan| sets.iter().any(|x| x.group == p.group && !x.gone.contains(&p.order) && !x.units.iter().any(|u| u.order == p.order));
    auto::plans(data, me).unwrap_or_default().into_iter().filter(|p| p.state == State::Closed && missed(p)).map(|p| Stood { group: p.group, order: p.order, over: true }).collect()
}

#[derive(Clone)]
pub struct Stood {
    pub group: String,
    pub order: String,
    pub over: bool,
}

pub fn stood(data: &str, writer: &str, me: &str, now: u64, seen: &[Stood]) {
    let mut all = seen.to_vec();
    all.extend(unwritten(data, me).into_iter().filter(|u| !seen.iter().any(|s| s.order == u.order)));
    let mut groups: Vec<&str> = all.iter().map(|s| s.group.as_str()).collect();
    groups.sort_unstable();
    groups.dedup();
    let book = Book::of(data, me);
    for g in groups {
        let mine: Vec<&Stood> = all.iter().filter(|s| s.group == g).collect();
        let open = opened(data, me, g);
        let settle = |x: &mut Settings| {
            for s in &mine {
                x.gone.retain(|o| *o != s.order);
                if s.over && !x.units.iter().any(|u| u.order == s.order) {
                    x.gone.push(s.order.clone());
                }
                x.ask.retain(|o| *o != s.order);
            }
            x.gone.sort();
            if x.mode == Mode::Each {
                book.count(x, &open);
            }
        };
        let Ok(was) = auto::load(data, me, g) else { continue };
        let mut next = was.clone();
        settle(&mut next);
        if was.mode != Mode::Off && next != was {
            let _ = auto::change(data, writer, me, now, g, |x| {
                settle(x);
                Ok::<(), g1::Fault>(())
            });
        }
    }
}

impl Desk<'_> {
    fn change(&self, id: &str, f: impl FnOnce(&mut Settings) -> Result<(), Said>) -> Result<Settings, Said> {
        if super::buyerpage::company_mode(self.data, self.me).is_some() {
            return no(E_AUTO_COMPANY, "a company seat has no messaging key, so nothing can be sent for it");
        }
        struct Why(Said);
        impl From<g1::Fault> for Why {
            fn from(e: g1::Fault) -> Why {
                Why(e.said())
            }
        }
        let group = group_of(self.data, self.me, id)?;
        auto::change(self.data, self.writer, self.me, self.now, &group, |x| {
            let was = (x.ready(), x.mode);
            f(x).map_err(Why)?;
            if x.ready() && was != (true, x.mode) {
                let open = opened(self.data, self.me, &x.group);
                if !was.0 {
                    x.skip = open.iter().filter(|o| !auto::plan(self.data, self.me, &o.id).is_ok_and(|p| p.is_some_and(|p| p.fixed()))).map(|o| o.id.clone()).collect();
                }
                x.ask = Book::of(self.data, self.me).count(x, &open);
            }
            Ok(())
        })
        .map_err(|w: Why| w.0)
    }

    pub fn mode(&self, id: &str, mode: Mode) -> Result<Settings, Said> {
        self.change(id, |x| {
            x.mode = mode;
            Ok(())
        })
    }

    fn keep(&self, name: &str, bytes: &[u8]) -> Result<File, Said> {
        file_ok(name, bytes)?;
        auto::keep_file(self.data, self.writer, self.me, self.now, name, bytes).map_err(|e| e.said())
    }

    pub fn text(&self, id: &str, text: &str) -> Result<Settings, Said> {
        text_ok(text)?;
        self.change(id, |x| {
            x.content.text = text.to_string();
            Ok(())
        })
    }

    pub fn files(&self, id: &str, files: Vec<(String, Vec<u8>)>, add: bool) -> Result<Settings, Said> {
        self.change(id, |x| {
            let mut all = if add { x.content.files.clone() } else { Vec::new() };
            for (name, bytes) in files {
                if all.iter().any(|f| f.name == name) {
                    return no(E_AUTO_FILE, format!("{name}: already there"));
                }
                if all.len() >= auto::FILES_MAX {
                    return no(E_AUTO_MANY, format!("at most {} files", auto::FILES_MAX));
                }
                all.push(self.keep(&name, &bytes)?);
            }
            x.content.files = all;
            Ok(())
        })
    }

    pub fn drop_file(&self, id: &str, name: &str) -> Result<Settings, Said> {
        self.change(id, |x| {
            x.content.files.retain(|f| f.name != name);
            Ok(())
        })
    }

    pub fn units(&self, id: &str, items: Vec<Item>, add: bool) -> Result<(Settings, usize), Said> {
        let mut same = 0;
        let x = self.change(id, |x| {
            if !add {
                x.units.retain(|u| !u.order.is_empty());
            }
            for it in items {
                let what = match it {
                    Item::Text(t) => {
                        text_ok(&t)?;
                        Content { text: t, files: Vec::new() }
                    }
                    Item::File(name, bytes) => Content { text: String::new(), files: vec![self.keep(&name, &bytes)?] },
                };
                let twin = |u: &Unit| u.what.text == what.text && u.what.files.first().map(|f| &f.sha256) == what.files.first().map(|f| &f.sha256);
                if x.units.iter().any(twin) {
                    same += 1;
                    continue;
                }
                if x.units.len() >= auto::UNITS_MAX {
                    return no(E_AUTO_MANY, format!("at most {}", auto::UNITS_MAX));
                }
                x.units.push(Unit { what, order: String::new(), at: 0 });
            }
            Ok(())
        })?;
        Ok((x, same))
    }
}

pub fn lines(text: &str) -> Vec<Item> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| Item::Text(l.to_string())).collect()
}

pub fn folder(path: &str) -> Result<Vec<Item>, Said> {
    let at = |e: std::io::Error| (E_AUTO_FILE.to_string(), format!("{path}: {e}"));
    let mut out: Vec<(String, std::path::PathBuf)> = Vec::new();
    for e in std::fs::read_dir(path).map_err(at)? {
        let e = e.map_err(at)?;
        let name = e.file_name().to_string_lossy().to_string();
        if !name.starts_with('.') && e.file_type().map_err(at)?.is_file() {
            out.push((name, e.path()));
        }
    }
    out.sort();
    out.into_iter().map(|(n, p)| read(&p).map(|b| Item::File(n, b))).collect()
}

fn read(p: &std::path::Path) -> Result<Vec<u8>, Said> {
    let at = |e: std::io::Error| (E_AUTO_FILE.to_string(), format!("{}: {e}", p.display()));
    if std::fs::metadata(p).map_err(at)?.len() > auto::FILE_MAX {
        return no(E_AUTO_FILE, format!("{}: over 16 MiB", p.display()));
    }
    std::fs::read(p).map_err(at)
}

pub fn file(path: &str) -> Result<(String, Vec<u8>), Said> {
    let p = std::path::Path::new(path);
    let name = p.file_name().and_then(|n| n.to_str()).map(str::to_string).ok_or_else(|| (E_AUTO_FILE.to_string(), path.to_string()))?;
    Ok((name, read(p)?))
}

const TEXTS: [&str; 3] = ["delivery.txt", "delivery-text.txt", "delivery-text-1.txt"];

pub fn files_of(data: &str, me: &str, p: &Plan) -> Result<Vec<eravon_zikaron::origins::File>, Said> {
    let mut out: Vec<eravon_zikaron::origins::File> = Vec::new();
    for (i, f) in p.files().into_iter().enumerate() {
        let own = eravon_dispute::evidence::packed_name(i, &f.name);
        let name = if out.iter().any(|(n, _, _)| *n == own) { format!("{i}-{own}") } else { own };
        out.push((name, eravon_deliver::deliver::MEDIA.to_string(), auto::bytes_of(data, me, &f).map_err(|e| e.said())?));
    }
    let text = p.text();
    if !text.is_empty() {
        let name = TEXTS.into_iter().find(|n| !out.iter().any(|(x, _, _)| x == n)).unwrap_or(TEXTS[0]);
        out.push((name.to_string(), eravon_deliver::deliver::MEDIA.to_string(), text.into_bytes()));
    }
    Ok(out)
}

pub fn save_originals(data: &str, me: &str, order: &str, d: &eravon_deliver::deliver::Delivered, dir: &str) -> Result<Vec<String>, Said> {
    let kept = if d.origins.is_empty() { auto::plan(data, me, order).ok().flatten().filter(|p| p.state == State::Claimed) } else { None };
    let Some(p) = kept else { return eravon_deliver::deliver::save_originals(d, dir) };
    let at = |e: std::io::Error| ("E_DELIVER_ORIGINAL".to_string(), format!("{dir}: {e}"));
    std::fs::create_dir_all(dir).map_err(at)?;
    let mut out = Vec::new();
    for (name, _, b) in files_of(data, me, &p)? {
        let to = eravon_literals::seam::named_under(std::path::Path::new(dir), &name).map_err(|w| ("E_DELIVER_ORIGINAL".to_string(), w))?;
        std::fs::write(&to, b).map_err(at)?;
        out.push(to.to_string_lossy().to_string());
    }
    Ok(out)
}

pub struct Row {
    pub id: String,
    pub state: State,
    pub why: String,
}

impl Row {
    pub fn out(&self) -> eravon_literals::json::Out {
        use eravon_literals::json::Out;
        Out::O(vec![("id", Out::S(self.id.clone())), ("state", Out::S(self.state.word().into())), ("why", Out::S(self.why.clone()))])
    }
}

pub trait Ways {
    fn wire(&self, chain: u64) -> Result<crate::shared::Wire, Said>;
    fn post(&self, chain: u64, w: &crate::shared::Wire, go: &mut dyn FnMut(&mut dyn eravon_watch::send::Post));
}

pub struct Round<'a> {
    pub data: &'a str,
    pub writer: &'a str,
    pub me: &'a str,
    pub now: u64,
    pub session: &'a eravon_vault::session::Session,
    pub ways: &'a dyn Ways,
}

pub type Runner = fn(&Round<'_>) -> Vec<Row>;

static RUNNER: std::sync::OnceLock<Runner> = std::sync::OnceLock::new();

pub fn runs_by(r: Runner) {
    let _ = RUNNER.set(r);
}

pub fn round(r: &Round<'_>) -> Vec<Row> {
    RUNNER.get().map(|f| f(r)).unwrap_or_default()
}

pub fn due(data: &str, me: &str) -> Vec<(eravon_watch::order::Order, Settings)> {
    let sets = auto::on(data, me).unwrap_or_default();
    let open: Vec<Plan> = auto::plans(data, me).unwrap_or_default().into_iter().filter(|p| !p.state.over()).collect();
    if sets.is_empty() && open.is_empty() {
        return Vec::new();
    }
    let docs = limit::docs(data, me).unwrap_or_default();
    let over: Vec<String> = auto::plans(data, me).unwrap_or_default().into_iter().filter(|p| p.state.over()).map(|p| p.order).collect();
    eravon_watch::order::all(data, me)
        .unwrap_or_default()
        .into_iter()
        .filter(|o| o.state == eravon_watch::order::State::Deployed && !over.contains(&o.id))
        .filter_map(|o| {
            let h = eravon_watch::limit::terms_of(data, me, &o)?;
            let (group, _) = docs.iter().find(|(_, d)| d.contains(&h))?;
            let on = sets.iter().find(|s| s.group == *group && s.ready() && !s.skip.contains(&o.id)).cloned();
            on.or_else(|| open.iter().any(|p| p.order == o.id).then(|| Settings { group: group.clone(), ..Settings::default() })).map(|s| (o, s))
        })
        .collect()
}

pub fn notes(data: &str, me: &str) -> Vec<eravon_home::notes::Goods> {
    let gone = spent(data, me);
    if gone.is_empty() {
        return Vec::new();
    }
    let rows = g1::list(data, me, "").unwrap_or_default();
    gone.into_iter()
        .filter_map(|g| {
            let r = rows.iter().find(|r| r.group == g && !r.draft)?;
            Some(eravon_home::notes::Goods { id: r.id.clone(), name: r.name.clone(), why: eravon_home::notes::AUTO_OUT.into(), expiry: auto::load(data, me, &g).map_or(0, |s| s.units.len() as u64) })
        })
        .collect()
}

pub fn spent(data: &str, me: &str) -> Vec<String> {
    auto::on(data, me).unwrap_or_default().into_iter().filter(|s| s.mode == Mode::Each && s.left() == 0 && !s.units.is_empty()).map(|s| s.group).collect()
}
