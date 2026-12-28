#![cfg(unix)]

mod common;

use common::{Home, PIN, Ran};
use eravon_seal::credential::{PASS_ENV, Term};

const NOW: &str = "1758412800";
const AT: u64 = 1_758_412_800;

#[test]
fn an_agent_with_the_owners_program_key_signs_a_site_login_and_still_not_an_address_proof() {
    let mut h = Home::bare("login-alone");
    let ptr = eravon_os::machine::pointer_dir(&h.home);
    std::fs::create_dir_all(&ptr).expect("pointer folder");
    std::fs::write(ptr.join(eravon_os::machine::POINTER), format!("{}\n", h.data.display())).expect("pointer");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address").to_ascii_lowercase();
    let tail = format!("n=0123456789abcdef&x={}&back={}", AT + 600, eravon_terms::form::b64url_encode(b"https://market.example/p"));
    let (login, prove) = (format!("eravon://login?{tail}"), format!("eravon://prove?a={}&u=me&{tail}", h.address));
    let asked = |verb: &str, link: &str, pass: Option<&str>| -> Ran {
        h.run(&[verb, "--data", h.data_s(), "--writer", "t", "--now", NOW, "--link", link], |c| {
            c.env_remove(PASS_ENV);
            if let Some(p) = pass {
                c.env(PASS_ENV, p);
            }
        })
    };
    let before = asked("seller-login-sign", &login, None);
    assert!(before.code != 0 && before.get("sig").is_empty() && before.text.contains("DESKTOP"), "with no program key a person at the desktop agrees: {} {}", before.text, before.err);

    // SAFETY: this test is the only one in its process.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("unlocks");
    eravon_vault::keybox::issue_credential(Term { issued: 1, expires: None }).expect("writing alone on");
    let pass = eravon_vault::keybox::add_pass("tool", 1).expect("a program key").0.expose().to_string();
    drop(s);
    eravon_store::writer::let_go(h.data_s());

    let r = asked("seller-login-sign", &login, Some(&pass));
    assert_eq!((r.code, r.get("address"), r.get("site")), (0, h.address.clone(), "market.example".to_string()), "victim: an agent its owner gave a program key to, who cannot sign in to a shop for them: {} {}", r.text, r.err);
    let text = r.get("text");
    assert!(text.starts_with("eravon.login/1\nsite:market.example\n") && text.contains(&format!("address:{}\n", h.address)) && text.contains(&format!("expires:{}\n", AT + 600)), "the text says the site, the address and until when: {text}");
    assert!(r.get("sig").starts_with("0x") && r.get("back").contains(&format!("eravon_seat=seller&eravon_proof={}", r.get("sig"))), "{}", r.text);
    let without = asked("seller-login-sign", &login, None);
    assert!(without.code != 0 && without.get("sig").is_empty(), "the program key itself is what signs: {}", without.text);
    let proof = asked("seller-address-prove", &prove, Some(&pass));
    assert!(proof.code != 0 && proof.get("sig").is_empty() && proof.text.contains("DESKTOP"), "an address proof still waits for a person: {} {}", proof.text, proof.err);
}
