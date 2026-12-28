use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::i18n::{t, Key};
use crate::house::seller::Tone;
use crate::house::shell::{Seat, Toast};
use crate::house::shipto::{self as ui, flag_of, Form, Sheet};
use crate::shell::Shell;
use eravon_literals::json::Out;
use eravon_literals::trace::Feature;
use eravon_orders::shipto::{self, Book, Kept};
use eravon_shipto::{Address, Fault, Field, Sent};

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    let r = match a.step {
        Step::ShipList => list(sh, a),
        Step::ShipShow => show(sh, a),
        Step::ShipAdd => add(sh, a),
        Step::ShipEdit => edit(sh, a),
        Step::ShipRemove => remove(sh, a),
        Step::ShipOpen => open(sh, a),
        Step::ShipClose => {
            sh.desk.ship.sheet = None;
            sh.desk.ship.form.take_if(|f| f.for_order.is_some());
            Ok(a.step.name().to_string())
        }
        _ => return None,
    };
    sh.desk.tr.push(a.step, Feature::H6, String::new());
    Some(r)
}

fn who(sh: &Shell) -> Result<(String, String, u64), String> {
    if sh.desk.seat() != Seat::Buyer {
        return Err("E_ARGS: shipping addresses are kept on the buyer seat".into());
    }
    if sh.desk.addr.is_empty() {
        return Err("E_V_STATE: this seat has no key yet".into());
    }
    Ok((sh.desk.data.clone(), sh.desk.addr.clone(), sh.desk.now()))
}

fn no((n, d): (String, String)) -> String {
    format!("{n}: {d}")
}

fn book(sh: &Shell) -> Result<Book, String> {
    let (data, me, _) = who(sh)?;
    shipto::book(&data, &me).map_err(no)
}

fn answer(sh: &mut Shell, m: Vec<(&'static str, Out)>, step: Step) -> Said {
    let o = eravon_cli::answer::ok(m);
    let given = o.clone();
    sh.desk.hand(|_| Ok(given));
    sh.desk.ship.said = Some(Ok(o));
    Ok(step.name().to_string())
}

fn entry(k: &Kept) -> Out {
    let a = &k.address;
    Out::O(vec![("city", Out::S(a.city.clone())), ("country", Out::S(a.country.clone())), ("default", Out::B(k.default)), ("label", Out::S(a.label.clone())), ("name", Out::S(a.name.clone())), ("phoneMasked", Out::S(a.phone_masked()))])
}

fn list(sh: &mut Shell, a: &Act) -> Said {
    let b = book(sh)?;
    let rows = b.hits(a.opt("q").unwrap_or_default()).into_iter().map(entry).collect();
    answer(sh, vec![("entries", Out::A(rows))], a.step)
}

fn show(sh: &mut Shell, a: &Act) -> Said {
    let b = book(sh)?;
    let k = b.found(&a.arg("label")?).map_err(no)?;
    let mut m: Vec<(&'static str, Out)> = Field::ALL.into_iter().filter(|f| *f != Field::Phone).map(|f| (f.word(), Out::S(k.address.get(f).to_string()))).collect();
    m.extend([("default", Out::B(k.default)), ("formatted", Out::S(Sent::of(&k.address).block())), ("phone", Out::S(k.address.whole_phone()))]);
    m.sort_by(|a, b| a.0.cmp(b.0));
    answer(sh, m, a.step)
}

fn yes(a: &Act) -> Result<Option<bool>, String> {
    match a.opt("default") {
        None | Some("") => Ok(None),
        Some("true") => Ok(Some(true)),
        Some("false") => Ok(Some(false)),
        Some(x) => Err(format!("E_ARGS: --default takes true or false: {x:?}")),
    }
}

fn filled(mut x: Address, a: &Act) -> Result<Address, String> {
    let dial = x.dial.clone();
    if let Some(c) = a.opt("country") {
        x.move_to(c.trim());
    }
    if !dial.is_empty() {
        x.dial = dial;
    }
    for f in Field::ALL.into_iter().filter(|f| !matches!(f, Field::Label | Field::Country | Field::Phone)) {
        let Some(v) = a.opt(flag_of(f)) else { continue };
        if !v.trim().is_empty() && x.absent(f) && eravon_shipto::places::dial(&x.country).is_some() {
            return Err(shipto::why_of(&[(f, Fault::Absent)]).map(no).unwrap_or_default());
        }
        *x.slot(f) = v.to_string();
    }
    if let Some(p) = a.opt("phone") {
        x.dial = eravon_shipto::places::dial(&x.country).unwrap_or_default().to_string();
        x.call(p);
    }
    Ok(x)
}

fn add(sh: &mut Shell, a: &Act) -> Said {
    let (data, me, now) = who(sh)?;
    let mut x = filled(Address::blank(""), a)?;
    x.label = a.opt("label").unwrap_or_default().to_string();
    let r = shipto::add(&data, crate::house::seam::WRITER, now, &me, x, yes(a)?.unwrap_or(false));
    wrote(sh, a, r, Key::SettingSaved)
}

fn edit(sh: &mut Shell, a: &Act) -> Said {
    let (data, me, now) = who(sh)?;
    let label = a.arg("label")?;
    let was = book(sh)?.found(&label).map_err(no)?.address.clone();
    let mut x = filled(was, a)?;
    if let Some(l) = a.opt("new-label") {
        x.label = l.to_string();
    }
    let r = shipto::edit(&data, crate::house::seam::WRITER, now, &me, &label, x, yes(a)?);
    wrote(sh, a, r, Key::SettingSaved)
}

fn remove(sh: &mut Shell, a: &Act) -> Said {
    let (data, me, now) = who(sh)?;
    let label = a.arg("label")?;
    let r = shipto::remove(&data, crate::house::seam::WRITER, now, &me, &label);
    wrote(sh, a, r, Key::SetRemoved)
}

fn wrote(sh: &mut Shell, a: &Act, r: Result<String, (String, String)>, head: Key) -> Said {
    let label = match r {
        Ok(l) => l,
        Err((name, detail)) => {
            if let Some(f) = sh.desk.ship.form.as_mut().filter(|_| sh.desk.slip.is_none()) {
                f.tried = true;
                f.said = (name == shipto::E_NAMED).then(|| t(Key::ErrESHIPTONAMED));
            }
            return Err(no((name, detail)));
        }
    };
    crate::house::post::listen::bump();
    if sh.desk.slip.is_none() {
        let form = sh.desk.ship.form.take();
        sh.desk.ship.delete = None;
        if let Some(i) = form.and_then(|f: Form| f.for_order) {
            sheet(sh, &i, Some(&label))?;
        } else {
            sh.desk.sh.toast(Toast { tone: Tone::Ok, head: t(head), next: String::new(), detail: None });
        }
    }
    if sh.desk.sh.addrbook.is_some() || sh.desk.sh.seller.page() == Some(crate::house::seller::Page::Addrbook) {
        sh.load_book();
    }
    answer(sh, vec![("label", Out::S(label))], a.step)
}

fn open(sh: &mut Shell, a: &Act) -> Said {
    let i = a.arg("instance")?;
    sheet(sh, &i, a.opt("label"))?;
    if !sh.desk.one_act {
        let lines = Act::with(Step::MsgLines, &[("instance", &i), (crate::house::post::page::QUIET, "true")]);
        sh.desk.post.queue(lines, None);
        super::post::next_queued(sh);
    }
    Ok(a.step.name().to_string())
}

fn sheet(sh: &mut Shell, instance: &str, picked: Option<&str>) -> Result<(), String> {
    let (data, me, _) = who(sh)?;
    let c = match crate::house::post::case_known(&data, &me, eravon_store::vault::Seat::Buyer, instance)? {
        crate::house::post::Found::Here(c) => c,
        crate::house::post::Found::NotYet => return Err(crate::house::post::ops::no(crate::house::post::ops::E_CHAIN_UNREAD, format!("order {instance} is not read yet on this machine"))),
    };
    sh.desk.ship.sheet = Some(Sheet::of(&data, &me, &c, picked)?);
    Ok(())
}

pub(crate) fn form_start(sh: &mut Shell, was: Option<&str>, for_order: Option<String>) {
    let b = book(sh).ok();
    let kept = was.and_then(|l| b.as_ref().and_then(|b| b.named(l)));
    sh.desk.ship.form = Some(kept.map_or_else(|| Form::fresh(b.as_ref(), for_order), ui::Form::of));
}
