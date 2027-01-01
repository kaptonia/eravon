pub mod keep;
pub mod auto;
pub mod evidence;
pub mod facts;
pub mod held;
pub mod hidden;
pub mod listen;
pub mod motion;
pub mod page;
pub mod ops;
pub mod rows;
pub mod ship;
pub mod autoship;
pub mod words;
#[cfg(test)]
pub(crate) mod bench;
#[cfg(test)]
mod bench_live;
#[cfg(test)]
pub(crate) mod bench_chain;
#[cfg(test)]
mod auto_live;
#[cfg(test)]
mod evidence_live;
#[cfg(test)]
mod door_live;
#[cfg(test)]
mod door_told;
#[cfg(test)]
mod seat_live;
#[cfg(test)]
mod order_pages_live;
#[cfg(test)]
mod received_live;
#[cfg(test)]
mod nodes_live;
#[cfg(test)]
mod hidden_live;
#[cfg(test)]
mod ship_live;
#[cfg(test)]
mod gone_on_live;
#[cfg(test)]
mod back_live;

use eravon_casepost::letter::Case;
use eravon_store::vault::Seat;

fn side(seat: Seat) -> eravon_scan::scan::Side {
    match seat {
        Seat::Seller => eravon_scan::scan::Side::Seller,
        Seat::Buyer => eravon_scan::scan::Side::Buyer,
    }
}

pub fn disk_case(data: &str, owner: &str, seat: Seat, instance: &str) -> Option<eravon_orders::table::LocalCase> {
    let owners = facts::lineage(data, owner);
    eravon_orders::table::disk_cases(data, &owners, side(seat)).ok()?.into_iter().find(|l| l.instance.eq_ignore_ascii_case(instance))
}

pub fn clock(fixed: Option<u64>) -> u64 {
    fixed.unwrap_or_else(crate::house::desk::wall_now)
}

pub fn title_of(c: &Case) -> String {
    eravon_literals::constants::order_number(c.chain, &c.venue)
}

fn of_case(case: Case, seat: Seat) -> ops::CaseRef {
    ops::CaseRef { title: title_of(&case), case, seat }
}

pub enum Found {
    Here(ops::CaseRef),
    NotYet,
}

pub fn case_known(data: &str, owner: &str, seat: Seat, instance: &str) -> Result<Found, String> {
    let keys = facts::keys(data, owner);
    if let Some(f) = facts::load_case(data, owner, None, instance) {
        if !f.holds_seat(&keys) {
            return Err(ops::no(ops::E_NO_CASE, format!("order {instance} is not this seat's: none of this seat's keys is one of its parties")));
        }
        return f.case().map(|c| Found::Here(of_case(c, seat))).ok_or_else(|| ops::no(ops::E_NO_CASE, format!("order {instance} has no case yet")));
    }
    if let Some(l) = disk_case(data, owner, seat, instance) {
        let case = Case::new(l.chain, &l.instance, &l.case_id).ok_or_else(|| ops::no(ops::E_NO_CASE, format!("order {instance} has no case yet")))?;
        return Ok(Found::Here(of_case(case, seat)));
    }
    Ok(Found::NotYet)
}


pub fn case_on_chain(data: &str, owner: &str, seat: Seat, instance: &str) -> Result<ops::CaseRef, String> {
    let keys = facts::keys(data, owner);
    let mut unread: Option<(String, String)> = None;
    for chain in crate::house::sync::chains_of(data, owner, crate::house::sync::ALL) {
        match facts::read_case(data, owner, chain, instance, None, false) {
            Ok(f) if f.holds_seat(&keys) => {
                facts::bump();
                return f.case().map(|c| of_case(c, seat)).ok_or_else(|| ops::no(ops::E_NO_CASE, format!("order {instance} has no case yet")));
            }
            Ok(_) => return Err(ops::no(ops::E_NO_CASE, format!("order {instance} is not this seat's: none of this seat's keys is one of its parties"))),
            Err((n, _)) if n == facts::E_NO_CASE => {}
            Err(e) => unread = Some(e),
        }
    }
    match unread {
        Some((_, d)) => Err(ops::no(ops::E_CHAIN_UNREAD, format!("order {instance} could not be read from the chain: {d}"))),
        None => Err(ops::no(ops::E_NO_CASE, format!("no order {instance} on the chains of this seat"))),
    }
}

fn seller_wrote_now(data: &str, owner: &str, instance: &str, seller: &str) -> bool {
    let Ok(Found::Here(c)) = case_known(data, owner, Seat::Buyer, instance) else { return false };
    let f = facts::load_case(data, owner, Some(c.case.chain), instance);
    let is_seller = |a: &str| a.eq_ignore_ascii_case(seller) || f.as_ref().is_some_and(|f| f.seat_of(a) == "seller");
    use eravon_casepost::letter::{read, Line, Type};
    ops::book_of(data, owner, &c).is_ok_and(|b| {
        let pairs = hidden::pairs(data, owner, &b);
        b.entries.iter().any(|e| !e.mine && e.line == Line::Group && is_seller(&e.from) && pairs.stand(&e.letter.id_hex()).is_none() && read(&e.letter).is_some_and(|l| matches!(l.kind, Type::Note | Type::File)))
    })
}

pub fn beside(data: &str, me: &str, r: &eravon_cli::deskops::buyerpage::BRow, done: bool) -> eravon_cli::deskops::buyerpage::Beheld {
    use eravon_cli::deskops::buyerpage::{Beheld, ShipStand};
    Beheld {
        in_messages: done && seller_wrote_now(data, me, &r.row.instance, &r.seller),
        ship: ship::stand_now(data, me, r).map(|x| ShipStand { state: x.state.word().into(), asked: x.asked, at: x.at, id: x.id.clone(), say: crate::house::shipto::stand_words(&x) }),
    }
}

pub fn seller_wrote(data: &str, owner: &str, instance: &str, seller: &str) -> bool {
    type Seen = (String, u64, bool);
    static LAST: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
    let (key, now) = (format!("{data}|{owner}|{instance}"), listen::generation());
    if let Some((_, _, said)) = LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|(k, g, _)| *k == key && *g == now) {
        return *said;
    }
    let said = seller_wrote_now(data, owner, instance, seller);
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, now, said));
    said
}

pub fn case_ref(data: &str, owner: &str, seat: Seat, instance: &str) -> Result<ops::CaseRef, String> {
    match case_known(data, owner, seat, instance)? {
        Found::Here(c) => Ok(c),
        Found::NotYet => case_on_chain(data, owner, seat, instance),
    }
}

#[cfg(test)]
mod rotated_tests {
    use eravon_store::vault::Seat;

    const PHRASE: &str = "test test test test test test test test test test test junk";
    const PIN: &str = "48261537";
    const NOW: u64 = 1_765_000_000;
    const BUYER: &str = "0x00000000000000000000000000000000000000b1";
    const STRANGER: &str = "0x00000000000000000000000000000000000000c3";

    const INST: u8 = 7;
    const OTHER: u8 = 8;
    const BOUGHT: u8 = 9;

    fn venue(case: u8) -> String {
        eravon_standard::chain::instance_at(eravon_literals::constants::STANDARD_TABLE.logic, &[case; 32]).to_ascii_lowercase()
    }

    fn id(case: u8) -> String {
        format!("0x{}", format!("{case:02x}").repeat(32))
    }

    fn facts(seller: &str) -> super::facts::CaseFacts {
        super::facts::CaseFacts {
            chain: 31337,
            venue: venue(INST),
            case_id: id(INST),
            roles: String::new(),
            parties: vec![seller.to_string(), BUYER.into()],
            seats: Vec::new(),
            current: vec![(seller.to_string(), seller.to_string()), (BUYER.into(), BUYER.into())],
            phase: 1,
            events: Vec::new(),
            block: 9,
            read: NOW,
            ev_read: NOW,
        }
    }

    #[test]
    fn after_a_rotation_in_the_same_home_the_case_read_before_it_is_still_this_seats() {
        let data = eravon_vault::testing::fresh();
        let seller = eravon_vault::onboard::land(&data, eravon_vault::onboard::Mode::First, Seat::Seller, "主钥", false, eravon_vault::onboard::Source::Words(PHRASE), PIN, None, None, NOW).expect("a seller").address.to_ascii_lowercase();
        let mut s = eravon_vault::session::Session::locked(&data);
        s.unlock(PIN).expect("unlocked");
        super::facts::keep_case(&data, &seller, &facts(&seller)).expect("the case read before the rotation");
        let role = |k: &str, seat: Seat| eravon_vault::records::seat_of(k).expect("the row").0.current(eravon_vault::vault::role_of(seat)).expect("the seat's key in office").hex().to_ascii_lowercase();
        let buyer = role(&seller, Seat::Buyer);
        let bought = super::facts::CaseFacts { venue: venue(BOUGHT), case_id: id(BOUGHT), parties: vec![STRANGER.into(), buyer.clone()], current: vec![(STRANGER.into(), STRANGER.into()), (buyer.clone(), buyer.clone())], ..facts(&seller) };
        super::facts::keep_case(&data, &buyer, &bought).expect("the buyer's case read before the rotation");
        let (new, _) = eravon_vault::accounts::next_words(&s, &seller).expect("a new key");
        eravon_vault::accounts::hand_over(&data, &new).expect("handed over");
        let carried = eravon_vault::store::read_identity(&data, &seller).unwrap_or_default();
        eravon_vault::store::change_identity(&data, &new, |t| t.take_over(&seller, &carried)).expect("the record taken over");
        assert_eq!(eravon_vault::store::archive_of(&data, &new).expect("homes"), vec![new.to_ascii_lowercase()], "one home: the same case record is read under the new key");
        match super::case_known(&data, &new, Seat::Seller, &venue(INST)) {
            Ok(super::Found::Here(c)) => assert!(c.case.venue.eq_ignore_ascii_case(&venue(INST))),
            Ok(super::Found::NotYet) => panic!("the case kept on disk is found"),
            Err(e) => panic!("victim: a seller who rotated the key in the same home and is refused every message verb on an order the old key opened: {e}"),
        }
        let new_buyer = role(&new, Seat::Buyer);
        assert_ne!(new_buyer, buyer, "the buyer seat handed on with the row");
        match super::case_known(&data, &new_buyer, Seat::Buyer, &venue(BOUGHT)) {
            Ok(super::Found::Here(c)) => assert!(c.case.venue.eq_ignore_ascii_case(&venue(BOUGHT))),
            Ok(super::Found::NotYet) => panic!("the buyer's case kept on disk is found"),
            Err(e) => panic!("victim: a buyer whose seat handed on in the same home and is refused every message verb on an order the old key paid: {e}"),
        }
        let theirs = super::facts::CaseFacts { venue: venue(OTHER), case_id: id(OTHER), parties: vec![STRANGER.into(), BUYER.into()], current: vec![(STRANGER.into(), STRANGER.into())], ..facts(&seller) };
        super::facts::keep_case(&data, &new, &theirs).expect("an order of another home kept here");
        let refused = super::case_known(&data, &new, Seat::Seller, &venue(OTHER)).err().expect("refused");
        assert!(refused.starts_with(super::facts::E_NO_CASE), "a key of no party is still refused by name: {refused}");
    }
}
