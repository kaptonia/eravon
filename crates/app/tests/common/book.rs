use super::{Home, PIN, Ran};
use eravon_literals::constants::Network;
use eravon_store::settings::Flow;

pub const NOW: &str = "1797333400";

pub struct Book {
    pub h: Home,
    pub me: String,
}

impl Book {
    pub fn new(tag: &str) -> Book {
        let h = Home::new(tag);
        // SAFETY: the test that makes a book is the only one in its process; every read below takes the home it names.
        unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
        app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
        app::keybox::unlock(PIN).expect("the vault opens in this process");
        let me = h.address.to_ascii_lowercase();
        Book { h, me }
    }

    pub fn nodes(&self, chains: &[(&Network, &[&str])]) {
        eravon_vault::store::change_home(self.h.data_s(), &self.me, |s| {
            for (i, (net, urls)) in chains.iter().enumerate() {
                let c = eravon_seal::ground::Chain { nodes: urls.iter().map(|u| (*u).to_string()).collect(), ..eravon_vault::chains::factory(net) };
                if i == 0 {
                    eravon_vault::chains::only(s, c);
                } else {
                    eravon_vault::chains::put(s, c, eravon_vault::chains::Measured::default());
                }
            }
        })
        .expect("the chain's nodes");
        eravon_store::writer::let_go(self.h.data_s());
    }

    pub fn puts(&self, f: Flow) {
        eravon_vault::store::change_identity(self.h.data_s(), &self.me, |t| {
            t.flows.retain(|x| x.id != f.id);
            t.flows.push(f);
        })
        .expect("the move, on record");
        eravon_store::writer::let_go(self.h.data_s());
    }

    pub fn kept(&self, id: &str) -> Option<Flow> {
        eravon_wallet::flows::read(self.h.data_s(), &self.me).expect("the moves on record").into_iter().find(|f| f.id == id)
    }

    pub fn run(&self, verb: &str, more: &[&str]) -> Ran {
        let mut a = vec![verb, "--data", self.h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN];
        a.extend_from_slice(more);
        self.h.run(&a, |_| {})
    }

    pub fn row(&self, id: &str) -> (Option<(String, String)>, String) {
        let r = self.run("buyer-wallet-flows", &[]);
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
        let rows = r.out.member("flows").and_then(|f| f.as_arr()).cloned().unwrap_or_default();
        let text = |v: Option<&eravon::json::Value>, k: &str| v.and_then(|x| x.member(k)).and_then(|x| x.as_str()).unwrap_or_default().to_string();
        let row = rows.iter().find(|f| text(Some(f), "id") == id).map(|f| (text(Some(f), "state"), text(f.member("unread"), "name")));
        (row, r.text)
    }
}
