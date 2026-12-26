#![cfg(unix)]

mod common;

use app::action::{apply, Action, Applied};
use app::house::act::Act;
use app::house::action::Action as Step;
use common::board::shop;
use common::bundle::{cup, ids, import, pack, publish, rows, said, sign_by_hand, Cup};
use common::{Ran, PIN};
use eravon_goods::goods::auto::Mode;

fn step(sh: &mut app::shell::Shell, s: Step, args: &[(&str, &str)]) -> Result<String, String> {
    match apply(sh, Action::House(Act::with(s, args))) {
        Applied::House(said) => said,
        other => Err(format!("{other:?}")),
    }
}

fn still(sh: &mut app::shell::Shell) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while (sh.house_busy() || app::task::Kind::ALL.iter().any(|k| sh.tasks.in_flight(*k))) && std::time::Instant::now() < until {
        let _ = sh.drain_at(0.0);
        sh.house_tick();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = sh.drain_at(0.0);
}

fn num(r: &Ran, k: &str) -> i64 {
    r.out.member(k).and_then(|x| x.as_int()).map_or(-1, |n| n as i64)
}

#[test]
fn a_seller_sets_what_is_delivered_from_the_command_line_and_the_edit_page() {
    let s = shop();
    let digital = Cup { key: "red", price: "12", more: r#","digital":true"# };
    let first = import(&s, &pack(&s, "one", "shop.example", true, &[digital, cup("blue", "3")]), &[]);
    assert_eq!(first.code, 0, "{} {}", first.text, first.err);
    let at = ids(&first);
    let id = at[0].as_str();
    let put = |name: &str, b: &[u8]| {
        let p = s.h.root.join(name);
        std::fs::write(&p, b).expect("a file");
        p.display().to_string()
    };
    let auto = |more: &[&str]| {
        let mut a = vec!["--id", id];
        a.extend_from_slice(more);
        s.run("seller-product-autodeliver", &a)
    };

    let none = auto(&[]);
    assert_eq!((none.code, none.get("mode").as_str(), num(&none, "left")), (0, "off", 0), "{} {}", none.text, none.err);
    let empty = auto(&["--mode", "each"]);
    assert!(empty.code != 0 && empty.text.contains("E_AUTO_EMPTY"), "victim: a seller told it is on with nothing to give: {} {}", empty.text, empty.err);

    let codes = put("codes.txt", "SECRET-A\n\nSECRET-B\nSECRET-A\n".as_bytes());
    let each = auto(&["--mode", "each", "--each-file", &codes]);
    assert_eq!((each.code, each.get("mode").as_str(), num(&each, "left"), num(&each, "duplicates")), (0, "each", 2, 1), "{} {}", each.text, each.err);
    let more = auto(&["--each-file", &put("more.txt", b"SECRET-C\n"), "--add", "true"]);
    assert_eq!((num(&more, "left"), num(&more, "used")), (3, 0), "{}", more.text);
    let dir = s.h.root.join("units");
    std::fs::create_dir_all(&dir).expect("a folder");
    std::fs::write(dir.join("甲.pdf"), b"PDF one").expect("a unit");
    std::fs::write(dir.join(".DS_Store"), b"x").expect("a hidden file");
    let folder = auto(&["--each-dir", &dir.display().to_string(), "--add", "true"]);
    assert_eq!(num(&folder, "left"), 4, "a hidden file is no unit: {}", folder.text);

    let text = put("text.txt", "谢谢购买 SECRET-D".as_bytes());
    let same = auto(&["--mode", "same", "--text-file", &text, "--file", &put("说明.pdf", b"PDF SECRET-E")]);
    assert_eq!((same.code, same.get("mode").as_str(), rows(&same, "files").len()), (0, "same", 1), "{} {}", same.text, same.err);
    assert!([&none, &empty, &each, &more, &folder, &same].iter().all(|r| !r.text.contains("SECRET") && !r.err.contains("SECRET")), "victim: a seller whose codes end up in a log");
    let long = auto(&["--text-file", &put("long.txt", "字".repeat(8001).as_bytes())]);
    assert!(long.code != 0 && long.text.contains("E_AUTO_TEXT"), "{}", long.text);
    let sealed = common::tree(std::path::Path::new(s.h.data_s()));
    assert!(sealed.iter().all(|(_, b)| !b.windows(6).any(|w| w == b"SECRET")), "victim: a seller whose codes lie readable on the disk");

    let before = s.run("seller-product-show", &["--id", id]);
    assert_eq!(before.code, 0, "{}", before.err);
    let off = auto(&["--mode", "off"]);
    assert_eq!((off.get("mode").as_str(), num(&off, "left")), ("off", 4), "turning it off keeps what was put in: {}", off.text);
    let mode = |of: &str| eravon_goods::goods::auto::load(s.h.data_s(), &s.h.address, of).expect("read");

    let _ = (0..2).map(|i| sign_by_hand(&s, &at[i], 1, 10 + i as u64)).collect::<Vec<_>>();
    let up = publish(&s, &first.get("fingerprint"));
    assert!(up.code == 0 && rows(&up, "pieces").iter().all(|p| !said(p, "postedTx").is_empty()), "{} {}", up.text, up.err);
    eravon_store::writer::let_go(s.h.data_s());
    let show = s.run("seller-product-show", &["--id", id]);
    assert!(!show.text.contains("SECRET") && !up.text.contains("SECRET"), "nothing of it is in the product or its terms");

    eravon_store::writer::machine_at(Some(s.h.machine()));
    let r = app::house::drive::Run { data: s.h.data_s(), lang: app::house::i18n::Lang::Zh, budget_ms: 4000, now: 1_758_412_900, door_tallied: Default::default(), registries: Vec::new(), home: s.h.home.display().to_string(), passcode: Some(PIN.to_string()) };
    let mut sh = app::house::drive::run(br#"{"steps":[{"do":"page","to":"goods"}]}"#, &r).expect("the drive run").shell;
    let digital = |sh: &app::shell::Shell| sh.desk.sh.seller.goods.as_ref().and_then(|g| g.shown.as_ref()).map(|x| x.digital);
    step(&mut sh, Step::PdOpen, &[("id", &at[1])]).expect("the other product");
    assert_eq!(digital(&sh), Some(false), "a product the site does not call digital");
    step(&mut sh, Step::PdOpen, &[("id", id)]).expect("the digital product");
    assert_eq!(digital(&sh), Some(true), "victim: a seller of a digital product who is never told it is not set up");

    step(&mut sh, Step::PdEdit, &[("tab", "1")]).expect("straight to the section");
    let pane = |sh: &app::shell::Shell| sh.desk.sh.seller.goods.as_ref().and_then(|g| g.edit.as_ref()).and_then(|e| e.auto.clone()).expect("the section");
    assert_eq!((sh.desk.sh.seller.goods.as_ref().and_then(|g| g.edit.as_ref()).map(|e| e.tab), pane(&sh).set.left(), pane(&sh).text.as_str()), (Some(1), 4, "谢谢购买 SECRET-D"));
    step(&mut sh, Step::PeAuto, &[("k", "mode"), ("v", "each")]).expect("one for each order");
    step(&mut sh, Step::PeAuto, &[("k", "units"), ("v", "NEW-1\nNEW-2\nNEW-1")]).expect("two more");
    still(&mut sh);
    assert_eq!((pane(&sh).set.mode, pane(&sh).set.left(), pane(&sh).paste.as_str()), (Mode::Each, 6, ""));
    let said_now = |sh: &app::shell::Shell| sh.desk.sh.seller.goods.as_ref().and_then(|g| g.said.clone()).map(|x| x.detail);
    step(&mut sh, Step::PeAuto, &[("k", "units-file"), ("v", "/nowhere/codes.txt")]).expect("it starts");
    still(&mut sh);
    assert_eq!(pane(&sh).set.left(), 6, "a file that is not there adds nothing: {:?}", said_now(&sh));
    let bad = step(&mut sh, Step::PeAuto, &[("k", "text"), ("v", &"字".repeat(8001))]);
    assert!(bad.is_err_and(|w| w.contains("E_AUTO_TEXT")), "a text too long is refused by name");
    step(&mut sh, Step::PeAuto, &[("k", "text"), ("v", "改过的内容")]).expect("a new text");
    let group = pane(&sh).set.group;
    assert_eq!((mode(&group).content.text.as_str(), mode(&group).left()), ("改过的内容", 6), "both are on disk");
    step(&mut sh, Step::PdOpen, &[("id", id)]).expect("back on its page");
    assert_eq!(digital(&sh), Some(false), "it is set up");

    step(&mut sh, Step::PeNew, &[]).expect("a new product");
    assert!(step(&mut sh, Step::PeAuto, &[("k", "mode"), ("v", "same")]).is_err(), "a product not saved yet has nowhere to keep it");
    drop(sh);
    eravon_store::writer::let_go(s.h.data_s());
}
