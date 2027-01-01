use eravon_casepost::hidden::Of;
use eravon_literals::json::Out;
use eravon_shipto::{Address, Field, Label};
use eravon_vault::lang::{both, speak, speaking, Key, Tongue};
use std::fmt::Write as _;
use std::path::Path;

fn written(names: &[&str]) -> String {
    let mut out = String::from("#[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub enum Word {\n");
    for n in names {
        writeln!(out, "    {n},").expect("writes");
    }
    writeln!(out, "}}\n\npub const SAID: [[&str; {}]; {}] = [", Tongue::ALL.len(), names.len()).expect("writes");
    for n in names {
        let key = Key::ALL.into_iter().find(|k| format!("{k:?}") == *n).unwrap_or_else(|| panic!("the app has no words named {n}"));
        let said: Vec<String> = Tongue::ALL.map(|t| if t == Tongue::Zh { both(key).0.to_string() } else { speaking(t, || both(key).1.to_string()) }).to_vec();
        writeln!(out, "    {said:?},").expect("writes");
    }
    out.push_str("];\n");
    out
}

fn labelled() -> String {
    let mut out = format!("pub const SAID: [[&str; {}]; {}] = [\n", Tongue::ALL.len(), Label::ALL.len());
    for l in Label::ALL {
        let said = Tongue::ALL.map(|t| speaking(t, || app::house::shipto::label(l)));
        writeln!(out, "    {said:?},").expect("writes");
    }
    out.push_str("];\n");
    out
}

fn letters() -> String {
    let home = Address { label: "Home".into(), name: "林小满 Lin".into(), country: "CN".into(), dial: "86".into(), phone: "138 0013 8000".into(), region: "广东省 Guangdong".into(), city: "深圳市".into(), district: "南山区".into(), line1: "科苑南路 88 号".into(), line2: "1201".into(), postcode: "518057".into(), note: "after six".into(), ..Address::default() };
    let away = Address { label: "Büro".into(), name: "Xiaoman Lin".into(), country: "GB".into(), dial: "44".into(), phone: "7700 900123".into(), city: "London".into(), line1: "1 Example Street".into(), postcode: "SW1A 1AA".into(), customs: "GB123".into(), ..Address::default() };
    let s = |x: &str| Out::S(x.to_string());
    let one = |a: &Address| {
        let mut fields: Vec<(&'static str, Out)> = Field::ALL.map(|f| (f.word(), s(a.get(f)))).to_vec();
        fields.push(("dial", s(&a.dial)));
        fields.sort_by(|x, y| x.0.cmp(y.0));
        let said = |again: bool| Out::A(Tongue::ALL.map(|t| s(&speaking(t, || app::house::shipto::text(a, again)))).to_vec());
        Out::O(vec![("again", said(true)), ("fields", Out::O(fields)), ("first", said(false))])
    };
    let marks = |of: Of| Out::A(Tongue::ALL.map(|t| { speak(t); app::house::post::hidden::hide(of).before }).map(|b| Out::A(vec![s(&b.sign), s(&b.print)])).to_vec());
    let all = Out::O(vec![("addresses", Out::A(vec![one(&home), one(&away)])), ("marks", Out::A(vec![marks(Of::Address), marks(Of::File), marks(Of::Message)]))]);
    String::from_utf8(eravon_literals::json::write(&all)).expect("text") + "\n"
}

fn same(at: &Path, want: &str) {
    let name = at.file_name().and_then(|n| n.to_str()).expect("a name");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("web-{name}"));
    std::fs::write(&out, want).expect("written");
    let have = std::fs::read_to_string(at).unwrap_or_default();
    assert_eq!(have, want, "victim: a web buyer told something the app no longer says; {} should be {}", at.display(), out.display());
}

#[test]
fn the_web_client_says_the_apps_own_words() {
    let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/eravon-web-core");
    let list = std::fs::read_to_string(web.join("words.list")).expect("the names");
    let names: Vec<&str> = list.lines().collect();
    assert!(names.windows(2).all(|w| w[0] < w[1]), "one name a line, in order, each once");
    same(&web.join("src/words.rs"), &written(&names));
}

#[test]
fn an_address_sent_from_a_page_reads_word_for_word_as_one_sent_from_the_app() {
    let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/eravon-web-core");
    same(&web.join("src/labels.rs"), &labelled());
    same(&web.join("tests/fixtures/ship-letters.json"), &letters());
}
