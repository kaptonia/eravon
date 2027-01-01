mod reel;

use eravon_casepost::event::Event;
use eravon_casepost::host::{InTurn, Said};
use eravon_casepost::letter::Type;
use eravon_casepost::outbox::Outbox;
use eravon_casepost::post::{self, CaseRef, Pulled, Sent, Stored, Switched};
use eravon_casepost::relay::{Heard, Live, Put};
use eravon_casepost::{book, letter};
use reel::scene::{Mem, NOW};
use reel::{run, Goes, SCENES};

struct Desk;

impl Goes for Desk {
    fn publish(&self, h: &Mem, force: bool) -> Vec<(String, Option<Said>)> {
        let set = h.set.borrow().clone();
        post::publish_told(h, &h.me, &set, force)
    }

    fn deliver(&self, h: &Mem, c: &CaseRef, id: &str) -> Result<Sent, Said> {
        post::deliver(h, &h.me, c, id, &InTurn)
    }

    fn resend(&self, h: &Mem, c: &CaseRef, id: &str, only: Option<&str>) -> Result<Sent, Said> {
        post::resend(h, &h.me, c, id, only, &InTurn)
    }

    fn pull(&self, h: &Mem, ob: Option<&dyn Outbox>) -> Result<Pulled, Said> {
        post::pull_all(h, ob)
    }

    fn receiving(&self, h: &Mem, c: &CaseRef, on: bool) -> Result<Switched, Said> {
        post::receiving(h, &h.me, c, on)
    }

    fn fetch(&self, h: &Mem, c: &CaseRef, id: &str) -> Result<String, Said> {
        let (s, f) = post::fetch_file(h, &h.me, c, id)?;
        let told = post::fetched(h, &h.me, c, &s, &f, "/tmp/x")?;
        Ok(format!("{told} {}", String::from_utf8_lossy(&f.plain)))
    }

    fn receipt(&self, h: &Mem, c: &CaseRef, s: &Stored) -> Result<String, Said> {
        let me = book::Me::of(h, &h.me)?;
        let set = h.set.borrow().clone();
        let got = letter::read(&s.letter).map(|l| l.blobs.iter().map(|b| b.ox).collect()).unwrap_or_default();
        post::simple(h, &h.me, &me, &set, c, &s.line, Type::Receipt, Some((s, got)))
    }

    fn bindings(&self, keys: &[[u8; 32]]) -> (Vec<Event>, bool) {
        post::bindings_asked(keys, NOW)
    }

    fn post(&self, url: &str, e: &Event) -> bool {
        let mut s = book::Session::new(&[url.to_string()], NOW);
        let took = s.publish_all(e, None).into_iter().all(|(_, r)| r == Ok(Put::Taken));
        s.close();
        took
    }

    fn listen(&self, h: &Mem, url: &str) -> usize {
        let me = book::Me::of(h, &h.me).expect("a key");
        let mut l = Live::open(url, post::live_filter(&[me.comm], post::since(h, &h.me, url)), vec![me.comm], NOW).expect("a line");
        let mut kept = 0;
        loop {
            for x in l.take(std::time::Duration::from_secs(10)).expect("the line stands") {
                match x {
                    Heard::Wrap(e) => kept += post::take_pushed(h, vec![e]).expect("judged"),
                    Heard::CaughtUp => {
                        post::caught_up(h, url);
                        l.close();
                        return kept;
                    }
                }
            }
        }
    }
}

#[test]
fn every_frame_every_file_and_every_book_is_what_it_was() {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reel");
    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("reel");
    std::fs::create_dir_all(&out).expect("a folder");
    let mut other = Vec::new();
    for s in &SCENES {
        let ran = run(s, &Desk, true);
        let name = format!("{}.json", s.name);
        std::fs::write(out.join(&name), &ran.text).expect("written");
        if std::fs::read_to_string(at.join(&name)).ok().as_deref() != Some(&ran.text) {
            other.push(name);
        }
    }
    assert!(other.is_empty(), "victim: two members on two versions, one of whom never gets what the other sent; {other:?} differ from {}", out.display());
}
