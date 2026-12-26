use super::*;
use crate::deskops::autodeliver as ad;
use eravon_goods::goods::auto::{Mode, Settings};

fn down((token, why): ad::Said) -> Fault {
    Fault::Down { layer: "S1", token, why }
}

fn rows(id: &str, x: &Settings) -> Vec<(&'static str, Out)> {
    let mut m = vec![
        ("files", Out::A(x.content.files.iter().map(|f| Out::O(vec![("bytes", Out::N(f.bytes)), ("name", Out::S(f.name.clone()))])).collect())),
        ("given", Out::A(x.units.iter().filter(|u| !u.order.is_empty()).map(|u| Out::O(vec![("at", Out::N(u.at)), ("order", Out::S(u.order.clone()))])).collect())),
        ("id", Out::S(id.to_string())),
        ("left", Out::N(x.left())),
        ("mode", Out::S(x.mode.word().into())),
        ("ready", Out::B(x.ready())),
        ("used", Out::N(x.used())),
    ];
    m.push(("textChars", Out::N(x.content.text.chars().count() as u64)));
    m
}

pub(super) fn product_autodeliver(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let id = f.opt("--id").ok_or_else(|| Fault::Arg("--id is needed".into()))?;
    let _session = c.session(f.one("--passcode"))?;
    let mode = match f.opt("--mode") {
        Some(w) => Some(Mode::of(&w).ok_or_else(|| Fault::Arg(format!("--mode takes off, same or each, not {w:?}")))?),
        None => None,
    };
    let add = f.flag("--add");
    let (files, text) = (f.many("--file"), f.opt("--text-file"));
    let (each_file, each_dir) = (f.opt("--each-file"), f.opt("--each-dir"));
    if each_file.is_some() && each_dir.is_some() {
        return Err(Fault::Arg("--each-file and --each-dir are not given together".into()));
    }
    let desk = ad::Desk { data: &c.data, writer: &c.writer, me: &who, now: c.now };
    let mut same = None;
    if let Some(p) = &text {
        let b = home::read_bounded(p)?;
        let t = String::from_utf8(b).map_err(|_| Fault::Arg(format!("{p} is not UTF-8 text")))?;
        desk.text(&id, t.trim_end()).map_err(down)?;
    }
    if !files.is_empty() {
        let read = files.iter().map(|p| ad::file(p)).collect::<Result<Vec<_>, _>>().map_err(down)?;
        desk.files(&id, read, add).map_err(down)?;
    }
    let units = match (&each_file, &each_dir) {
        (Some(p), _) => Some(ad::lines(&String::from_utf8(home::read_bounded(p)?).map_err(|_| Fault::Arg(format!("{p} is not UTF-8 text")))?)),
        (_, Some(p)) => Some(ad::folder(p).map_err(down)?),
        _ => None,
    };
    if let Some(u) = units {
        same = Some(desk.units(&id, u, add).map_err(down)?.1);
    }
    if let Some(m) = mode {
        let now = ad::view(&c.data, &who, &id).map_err(down)?;
        if m == Mode::Same && now.content.is_empty() || m == Mode::Each && now.left() == 0 {
            return Err(down((ad::E_AUTO_EMPTY.into(), "there is nothing to deliver yet".into())));
        }
        desk.mode(&id, m).map_err(down)?;
    }
    let mut out = rows(&id, &ad::view(&c.data, &who, &id).map_err(down)?);
    out.extend(same.map(|n| ("duplicates", Out::N(n as u64))));
    out.sort_by(|a, b| a.0.cmp(b.0));
    Ok(ok(out))
}
