use crate::event::Event;
use crate::file::sha256;
use crate::hexs;
use crate::letter::{self, Line, Type};
use crate::post::Book;
use crate::refuse::{self, Refusal, R};

pub const SIGN: &str = "Hidden from the judge: ";
pub const PRINT: &str = "Fingerprint: ";

const SALT: [u8; 18] = *b"casepost/1 hidden\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    Address,
    File,
    Message,
}

impl Of {
    pub const ALL: [Of; 3] = [Of::Address, Of::File, Of::Message];

    pub fn word(self) -> &'static str {
        match self {
            Of::Address => "address",
            Of::File => "file",
            Of::Message => "message",
        }
    }

    pub fn fits(self, kind: Type) -> bool {
        match self {
            Of::File => kind == Type::File,
            Of::Address | Of::Message => kind == Type::Note,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Before {
    pub sign: String,
    pub print: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hide {
    pub of: Of,
    pub before: Before,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub of: Of,
    pub print: [u8; 32],
}

pub fn print_of(e: &Event) -> [u8; 32] {
    let mut b = Vec::with_capacity(SALT.len() + e.id.len() + e.sig.len());
    b.extend_from_slice(&SALT);
    b.extend_from_slice(&e.id);
    b.extend_from_slice(&e.sig);
    sha256(&b)
}

pub fn write(m: &Mark, before: &Before) -> R<String> {
    if [&before.sign, &before.print].iter().any(|b| b.contains(['\n', '\r'])) {
        return Err(Refusal::new(refuse::SHAPE, "the words before a stand-in hold a line break"));
    }
    let led = |b: &str| if b.is_empty() { String::new() } else { format!("{b} ") };
    Ok(format!("{}{SIGN}{}\n{}{PRINT}{}", led(&before.sign), m.of.word(), led(&before.print), hexs::lower(&m.print)))
}

pub fn read(text: &str) -> Option<Mark> {
    let (first, second) = text.split_once('\n').filter(|(_, s)| !s.contains('\n'))?;
    let stands = |before: &str| before.is_empty() || before.ends_with(' ');
    let of = Of::ALL.into_iter().find(|o| first.strip_suffix(o.word()).and_then(|x| x.strip_suffix(SIGN)).is_some_and(stands))?;
    let at = second.len().checked_sub(64).filter(|i| second.is_char_boundary(*i))?;
    let print = hexs::fixed::<32>(&second[at..]).filter(|_| second[..at].strip_suffix(PRINT).is_some_and(stands))?;
    Some(Mark { of, print })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandIn {
    pub id: String,
    pub seq: u64,
    pub got_at: u64,
    pub from: String,
    pub key: [u8; 32],
    pub mark: Mark,
    pub content: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pairs(pub Vec<StandIn>);

impl Pairs {
    pub fn of(book: &Book, party: &dyn Fn(&str) -> bool) -> Pairs {
        let mut out: Vec<StandIn> = Vec::new();
        for e in book.entries.iter().filter(|e| e.line == Line::Group) {
            let Some(mark) = read(&e.letter.content) else { continue };
            if !letter::read(&e.letter).is_some_and(|l| l.kind == Type::Note && l.line == Line::Group) || !party(&e.from) {
                continue;
            }
            if !out.iter().any(|s| s.key == e.letter.pubkey && s.mark.print == mark.print) {
                out.push(StandIn { id: e.letter.id_hex(), seq: e.seq, got_at: e.got_at, from: e.from.clone(), key: e.letter.pubkey, mark, content: None });
            }
        }
        if out.is_empty() {
            return Pairs(out);
        }
        for e in book.entries.iter().filter(|e| e.line == Line::Group) {
            let print = print_of(&e.letter);
            if let Some(s) = out.iter_mut().find(|s| s.key == e.letter.pubkey && s.mark.print == print)
                && letter::read(&e.letter).is_some_and(|l| s.mark.of.fits(l.kind))
            {
                s.content = Some(e.letter.id_hex());
            }
        }
        Pairs(out)
    }

    pub fn over(&self, content: &str) -> Option<&StandIn> {
        self.0.iter().find(|s| s.content.as_deref() == Some(content))
    }

    pub fn stand(&self, id: &str) -> Option<&StandIn> {
        self.0.iter().find(|s| s.id == id)
    }

    pub fn joined(&self, id: &str) -> bool {
        self.stand(id).is_some_and(|s| s.content.is_some())
    }
}

pub fn held(judge: &Book, party: &dyn Fn(&str) -> bool, original: &Event, sender: &str) -> Option<StandIn> {
    let l = letter::read(original).filter(|l| l.line == Line::Group && judge.case.as_ref() == Some(&l.case))?;
    let print = print_of(original);
    Pairs::of(judge, party).0.into_iter().find(|s| s.key == original.pubkey && s.mark.print == print && s.mark.of.fits(l.kind) && s.from.eq_ignore_ascii_case(sender))
}

pub fn file_among(original: &Event, sha256s: &[[u8; 32]]) -> Option<bool> {
    let l = letter::read(original).filter(|l| l.kind == Type::File)?;
    Some(l.blobs.iter().all(|b| sha256s.contains(&b.ox)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::letter::{Blob, Case, Draft};

    const BUYER: &str = "0x00000000000000000000000000000000000000b1";
    const SELLER: &str = "0x00000000000000000000000000000000000000c1";
    const JUDGE: &str = "0x00000000000000000000000000000000000000d1";

    fn case(n: &str) -> Case {
        Case::new(1, "0x00000000000000000000000000000000000000aa", n).expect("a case")
    }

    fn party(a: &str) -> bool {
        a == BUYER || a == SELLER
    }

    fn note(c: &Case, sk: u8, text: &str, at: u64) -> Event {
        let mut d = Draft::new(c, &Line::Group, Type::Note);
        d.content = text.into();
        d.sign(&[sk; 32], at).expect("signed")
    }

    fn file(c: &Case, sk: u8, ox: u8) -> Event {
        let mut d = Draft::new(c, &Line::Group, Type::File);
        d.blobs = vec![Blob { name: "a.pdf".into(), x: [1; 32], ox: [ox; 32], bytes: 20, key_hash: [1; 32], nonce: [1; 12], urls: vec!["https://f.example/x".into()] }];
        d.sign(&[sk; 32], 5).expect("signed")
    }

    fn stand(c: &Case, sk: u8, of: Of, e: &Event, at: u64) -> Event {
        note(c, sk, &write(&Mark { of, print: print_of(e) }, &Before::default()).expect("written"), at)
    }

    fn book(c: &Case, letters: &[(&Event, &str)]) -> Book {
        let mut b = Book { case: Some(c.clone()), ..Book::default() };
        for (i, (e, from)) in letters.iter().enumerate() {
            b.push(Line::Group, (*e).clone(), Vec::new(), from, false, 100 + i as u64, 0);
        }
        b
    }

    #[test]
    fn the_fingerprint_is_the_sha256_of_the_salt_the_id_and_the_signature() {
        let e = Event { id: [1; 32], pubkey: [0; 32], created_at: 0, kind: crate::KIND_LETTER, tags: Vec::new(), content: String::new(), sig: [2; 64] };
        assert_eq!(hexs::lower(&print_of(&e)), "d9f3a3297981eb78621b517d1f91a9948ca64b9cec9e622d061659000535d745", "victim: a buyer whose evidence matches nothing the judge holds because the two ends hash different bytes");
        let c = case("0x1");
        assert_ne!(print_of(&note(&c, 7, "x", 9)), print_of(&note(&c, 7, "x", 9)), "victim: a buyer whose address the judge guesses and confirms, had the signature no fresh random in it");
    }

    #[test]
    fn a_stand_in_reads_back_whole_and_one_broken_rule_makes_it_plain_words() {
        for of in Of::ALL {
            for before in [Before::default(), Before { sign: "发送了地址信息(对判官隐藏)".into(), print: "指纹".into() }] {
                let m = Mark { of, print: [0xd9; 32] };
                assert_eq!(read(&write(&m, &before).expect("written")), Some(m), "victim: a judge who sees two odd lines in place of what was sent");
            }
        }
        let hex = "d9".repeat(32);
        assert_eq!(write(&Mark { of: Of::Address, print: [0xd9; 32] }, &Before { sign: "发送了地址信息(对判官隐藏)".into(), print: "指纹".into() }).expect("written"), format!("发送了地址信息(对判官隐藏) Hidden from the judge: address\n指纹 Fingerprint: {hex}"));
        for bad in [
            format!("Hidden from the judge: address\nFingerprint: {hex}\n"),
            format!("Hidden from the judge: address\n\nFingerprint: {hex}"),
            format!("Hidden from the judge: address Fingerprint: {hex}"),
            format!("Hidden from the judge: money\nFingerprint: {hex}"),
            format!("hidden from the judge: address\nFingerprint: {hex}"),
            format!("xHidden from the judge: address\nFingerprint: {hex}"),
            format!("Hidden from the judge: address \nFingerprint: {hex}"),
            format!("Hidden from the judge: address\r\nFingerprint: {hex}"),
            format!("Hidden from the judge: address\nxFingerprint: {hex}"),
            format!("Hidden from the judge: address\nFingerprint: {}", hex.to_ascii_uppercase()),
            format!("Hidden from the judge: address\nFingerprint: {}", &hex[1..]),
            format!("Hidden from the judge: address\nFingerprint: 1{hex}"),
            format!("Hidden from the judge: address\nFingerprint: {}é", &hex[1..]),
        ] {
            assert_eq!(read(&bad), None, "victim: one whose ordinary words are drawn as something hidden: {bad:?}");
        }
        assert_eq!(write(&Mark { of: Of::File, print: [1; 32] }, &Before { sign: "a\nb".into(), print: String::new() }).expect_err("refused").name, refuse::SHAPE);
    }

    #[test]
    fn content_and_stand_in_are_one_only_when_key_print_and_kind_agree() {
        let c = case("0x1");
        let said = note(&c, 7, "南山区", 5);
        let mark = stand(&c, 7, Of::Address, &said, 6);
        let twice = stand(&c, 7, Of::Address, &said, 7);
        let p = Pairs::of(&book(&c, &[(&mark, BUYER), (&twice, BUYER), (&said, BUYER)]), &party);
        assert_eq!(p.0.len(), 1, "victim: a seller shown the same address twice: only the stand-in that came first counts");
        assert!(p.joined(&mark.id_hex()) && !p.joined(&twice.id_hex()));
        assert_eq!(p.over(&said.id_hex()).map(|s| s.got_at), Some(100));
        let alone = Pairs::of(&book(&c, &[(&mark, BUYER)]), &party);
        assert_eq!(alone.stand(&mark.id_hex()).map(|s| s.content.clone()), Some(None), "victim: a seller who never learns the judge was told of something that did not come");
        let wrong_kind = stand(&c, 7, Of::File, &said, 6);
        assert_eq!(Pairs::of(&book(&c, &[(&said, BUYER), (&wrong_kind, BUYER)]), &party).0[0].content, None, "a file named, words given");
        let other_key = stand(&c, 8, Of::Address, &said, 6);
        assert_eq!(Pairs::of(&book(&c, &[(&said, BUYER), (&other_key, SELLER)]), &party).0[0].content, None, "another signer's stand-in covers nothing of the buyer's");
        assert!(Pairs::of(&book(&c, &[(&said, JUDGE), (&mark, JUDGE)]), &party).0.is_empty(), "a judge's words are words");
    }

    #[test]
    fn a_judge_matches_only_the_very_letter_sent_in_that_case_by_that_sender() {
        let c = case("0x1");
        let said = note(&c, 7, "南山区科苑南路 88 号", 5);
        let paper = file(&c, 7, 3);
        let (m1, m2) = (stand(&c, 7, Of::Address, &said, 6), stand(&c, 7, Of::File, &paper, 7));
        let b = book(&c, &[(&m1, BUYER), (&m2, BUYER)]);
        assert_eq!(held(&b, &party, &said, BUYER).map(|s| s.got_at), Some(100), "victim: a buyer whose true address the judge cannot tie to what was sent");
        assert_eq!(held(&b, &party, &paper, BUYER).map(|s| s.got_at), Some(101));
        let elsewhere = case("0x2");
        for (what, e, from) in [
            ("one word changed", note(&c, 7, "南山区科苑南路 89 号", 5), BUYER),
            ("the same words signed again", note(&c, 7, "南山区科苑南路 88 号", 5), BUYER),
            ("another file", file(&c, 7, 4), BUYER),
            ("another case", note(&elsewhere, 7, "南山区科苑南路 88 号", 5), BUYER),
            ("another signer", note(&c, 8, "南山区科苑南路 88 号", 5), SELLER),
            ("another name for the signer", said.clone(), SELLER),
        ] {
            assert!(held(&b, &party, &e, from).is_none(), "victim: the party a false paper is lodged against: {what}");
        }
        assert!(held(&book(&elsewhere, &[(&m1, BUYER)]), &party, &said, BUYER).is_none(), "the judge's book of another case");
        assert_eq!((file_among(&paper, &[[3; 32]]), file_among(&paper, &[[4; 32]]), file_among(&said, &[[3; 32]])), (Some(true), Some(false), None));
    }
}
