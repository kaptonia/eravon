use super::bench::case_at;
use super::bench_live::FLAG;
use super::door_live::{alone, flag, word, Door};
use eravon_casepost::post;
use eravon_store::vault::Seat;

#[test]
fn a_program_the_other_party_sent_is_marked_as_from_outside_when_a_command_fetches_it() {
    if !alone("house::post::received_live::a_program_the_other_party_sent_is_marked_as_from_outside_when_a_command_fetches_it", FLAG) {
        return;
    }
    let mut s = Door::open("received", Seat::Buyer);
    let bytes = b"#!/bin/sh\necho hi\n".to_vec();
    let sent = post::send(&s.d.b.seller, &s.d.b.seller.me, &s.d.b.seller.case(), "all", "装这个", Some(("setup.command".into(), bytes.clone()))).expect("the seller sends a program");
    s.d.b.pull_here();
    let out = s.d.b.root.join("kept");
    std::fs::create_dir_all(&out).expect("a folder");
    let told = s.put("message-fetch", &[("instance", case_at()), ("message", &sent.id), ("out", &out.display().to_string())]);
    let v = s.answered(told);
    assert_eq!(flag(&v, "ok"), Some(true), "{v:?}");
    let at = out.join("setup.command");
    assert_eq!(std::fs::read(&at).expect("the file is there"), bytes, "{}", word(&v, "file"));
    let mark = eravon_os::mark_of(&at);
    println!("MARK {} {mark:?}", at.display());
    assert!(mark.is_some_and(|m| !cfg!(target_os = "macos") || m.starts_with("0081;") && m.contains(";ERAVON;")), "victim: a buyer who double-clicks the seller's program and the system asks nothing");
}

#[test]
fn a_file_that_could_not_be_marked_is_not_left_behind() {
    let dir = std::env::temp_dir().join(format!("eravon-unmarked-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    eravon_os::refuse_marks(true);
    let got = super::ops::land(&dir.display().to_string(), "setup.command", &[7; 32], b"#!/bin/sh\n");
    eravon_os::refuse_marks(false);
    let left: Vec<_> = std::fs::read_dir(&dir).expect("the folder").flatten().map(|e| e.file_name()).collect();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(got.is_err() && left.is_empty(), "victim: a person told the file was not saved while the whole of it lies in the folder: {got:?} {left:?}");
}
