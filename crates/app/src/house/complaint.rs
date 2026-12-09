pub use eravon_cli::deskops::complaint::{buyer_may, seller_may, company_party, files_arg, files_of, home, listing_unread, picked, said_of, seated, write, written_say, Case, Complaint, Form, Guild};

use crate::house::seller::Said;

pub type Pool = (Result<Option<String>, Said>, Vec<String>);

pub fn read(data: &str, me: &str, chain: u64, instance: &str, case_id: &str, judge: &str, pool: Pool, now: u64) -> Complaint {
    let w = eravon_cands::wire::Wire::of_chain(data, me, chain, &crate::house::orders::injected(), now);
    let known = eravon_cli::deskops::complaint::known_guilds(data, me, chain, &pool.1);
    eravon_cli::deskops::complaint::read(w, chain, instance, case_id, judge, pool.0, &known)
}
