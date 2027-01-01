mod common;
#[path = "common/shelf.rs"]
mod shelf;

use common::board::shop;
use common::{Ran, PIN};
use eravon_goods::goods;
use eravon_literals::constants::NETWORK_MAINNET;
use shelf::{drive, has, homes, up, NOW};

fn listed(r: &Ran) -> (Vec<String>, Option<u64>) {
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    let mut ids = has(&r.out, "products", "id");
    ids.sort();
    assert_eq!(r.out.member("count").and_then(|x| x.as_int()), Some(ids.len() as u64));
    (ids, r.out.member("hidden").and_then(|x| x.as_int()))
}

#[test]
fn what_was_taken_down_on_chain_is_not_listed_until_the_switch_or_the_flag_asks_for_it_and_nothing_is_lost() {
    let s = shop();
    homes(&s, &[(&NETWORK_MAINNET, &s.url)]);
    let _ = (up(&s, "bowl", 1, 1), up(&s, "cup", 1, 2), up(&s, "lamp", 1, 3));
    let list = |more: &[&str]| listed(&s.run("seller-product-list", more));
    let off = s.run("seller-product-listed", &["--id", "cup", "--on", "false"]);
    assert_eq!(off.code, 0, "{} {}", off.text, off.err);
    assert_eq!(list(&[]), (vec!["bowl".into(), "cup".into(), "lamp".into()], None), "victim: a seller whose link still takes orders and who no longer sees the product");
    let r = s.on_chain("seller-product-revoke", &["--id", "bowl"]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    eravon_store::writer::let_go(s.h.data_s());

    let short = (vec!["cup".to_string(), "lamp".into()], Some(1));
    let whole = (vec!["bowl".to_string(), "cup".into(), "lamp".into()], None);
    assert_eq!(list(&[]), short, "victim: an agent reading a shorter list, not told that one is left out");
    assert_eq!((list(&["--unlisted", "true"]), list(&["--unlisted", "false"]), list(&["--draft", "true"])), (whole.clone(), short.clone(), (Vec::new(), None)));
    let r = s.run("seller-product-list", &["--unlisted", "yes"]);
    assert!(r.code != 0, "{}", r.text);
    let window = |steps: &str| {
        let g = drive(&s, steps);
        eravon_store::writer::let_go(s.h.data_s());
        let mut ids = has(&g, "groups", "group");
        ids.sort();
        (ids, g.member("hidden").and_then(|x| x.as_int()).filter(|n| *n > 0))
    };
    let page = r#"{"do":"page","to":"goods"}"#;
    assert_eq!(window(page), short, "the window and the command line answer alike");
    assert_eq!(window(&format!(r#"{page},{{"do":"goods-search","q":"bowl"}}"#)), (Vec::new(), Some(1)), "victim: a seller who searches for it and takes it for lost");
    let shown = s.run("seller-product-show", &["--id", "bowl"]);
    assert!(shown.code == 0 && shown.text.contains("\"unlisted\""), "asked by its id, it is there: {}", shown.text);

    assert_eq!(window(&format!(r#"{page},{{"do":"set-unlisted","v":"on"}}"#)), whole, "turned on in the window, the page shows it at once");
    assert_eq!((list(&[]), list(&["--unlisted", "false"])), (whole.clone(), short.clone()), "one switch for both");
    let g = drive(&s, &format!(r#"{page},{{"do":"pe-open","id":"bowl"}}"#));
    assert_eq!(g.member("edit").and_then(|e| e.member("id")).and_then(|x| x.as_str()), Some("bowl"), "from its row it opens to be published anew: {g:?}");
    eravon_store::writer::let_go(s.h.data_s());
    let bare = |verb: &str, more: &[&str]| {
        let now = NOW.to_string();
        let mut a = vec![verb, "--data", s.h.data_s(), "--now", &now, "--writer", "t", "--passcode", PIN];
        a.extend_from_slice(more);
        s.h.run(&a, |_| {})
    };
    let off = bare("seller-settings-unlisted", &["--on", "false"]);
    assert_eq!((off.code, list(&[])), (0, short.clone()), "{} {}", off.text, off.err);

    assert!(goods::records(s.h.data_s(), &s.h.address).expect("the records").iter().any(|(_, r)| r.id == "bowl"), "its record stays");
    let out = s.h.root.join("kept");
    std::fs::create_dir_all(&out).expect("a folder");
    eravon_store::writer::let_go(s.h.data_s());
    let pw = "a long backup password";
    let b = bare("seller-backup-export", &["--out", out.to_str().expect("utf-8"), "--file-passcode", pw, "--again", pw]);
    assert_eq!(b.code, 0, "{} {}", b.text, b.err);
    let file = std::fs::read_dir(&out).expect("the folder").flatten().map(|e| e.path()).find(|p| p.is_file()).expect("a backup");

    let v2 = s.version(12, &s.h.address, common::board::ENDS, true);
    s.keep("bowl", 2, &v2, common::board::ENDS);
    let r = s.on_chain("seller-product-post", &["--id", "bowl"]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(list(&[]), whole, "published anew, it is on sale and listed again");

    eravon_store::writer::let_go(s.h.data_s());
    let r = bare("seller-backup-restore", &["--file", file.to_str().expect("utf-8"), "--file-passcode", pw]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!((list(&[]), list(&["--unlisted", "true"])), (short, whole), "victim: a seller who restores a backup and finds what they took down gone");
}
