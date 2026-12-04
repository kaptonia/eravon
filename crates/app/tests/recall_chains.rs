use std::sync::Arc;

use eravon_chain::endpoints::Table;
use eravon_chain::read::Agreement;
use eravon_chain::recall::{self, Kept, Recall, Store};
use eravon_chain::seam::Url;
use eravon_chain::transport::{Answer, Transport};

#[derive(Clone)]
struct Offline;

impl Transport for Offline {
    fn post(&self, url: &Url, _body: &[u8]) -> eravon_chain::fault::R<Answer> {
        panic!("a page drawn from the books asked the network at {}", url.authority());
    }
}

const ME: &str = "0x98e503f35d0a019cb0a251ad243a4ccfcf371f46";

fn book(chain: u64, wei: u64) -> Arc<Recall> {
    let mut s = Store::fresh(chain);
    let params = format!("[\"{ME}\",\"latest\"]");
    s.put(recall::key("eth_getBalance", &params), Kept { value: Ok(format!("\"0x{wei:x}\"")), agreement: Agreement::Agreed, endpoints: 2 });
    Recall::over(Arc::new(s))
}

fn table(chain: u64, port: u16) -> Table {
    Table::new(chain, vec![format!("http://127.0.0.1:{port}"), format!("http://127.0.0.2:{port}")]).expect("a table")
}

#[test]
fn a_page_reading_two_chains_takes_each_answer_from_that_chains_book_only() {
    let books = [book(1, 1_000), book(11_155_111, 2_000)];
    let (main, sepolia, other) = (table(1, 9_101), table(11_155_111, 9_102), table(10, 9_103));
    recall::within_all(&books, || {
        let on = |t: &Table| eravon_chain::read::balance(&Offline, t, ME, "latest").map(|(wei, _)| wei);
        assert_eq!(on(&main).expect("the first chain's book"), "1000");
        assert_eq!(on(&sepolia).expect("the second chain's book"), "2000", "victim: a buyer shown the first chain's answer for the second chain");
        assert!(on(&other).is_err(), "a chain with no book in view answers unread, never another chain's answer");
    });
    assert!(books[1].store().answers.len() == 1 && !books[0].missed() && !books[1].missed());
}
