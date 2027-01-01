pub const AWAITING_ACCEPT: &str = "awaitingAccept";
pub const NO_ADDRESS: &str = "noAddress";
pub const NOT_SET_UP: &str = "notSetUp";
pub const SELLER_NOT_SET_UP: &str = "sellerNotSetUp";
pub const RELAY_DOWN: &str = "relayDown";
pub const CONFLICT: &str = "conflict";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    None,
    ByHand,
    ByItself,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub over: bool,
    pub sent: Sent,
    pub accepted: bool,
    pub address: bool,
    pub set_up: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Nothing,
    CarryOn,
    Wait(&'static str),
    FindSeller,
}

pub fn next(l: &Look) -> Next {
    match l.sent {
        _ if l.over => Next::Nothing,
        Sent::ByHand => Next::Nothing,
        Sent::ByItself => Next::CarryOn,
        Sent::None if !l.accepted => Next::Wait(AWAITING_ACCEPT),
        Sent::None if !l.address => Next::Wait(NO_ADDRESS),
        Sent::None if !l.set_up => Next::Wait(NOT_SET_UP),
        Sent::None => Next::FindSeller,
    }
}

pub fn seller(found: &str) -> Option<&'static str> {
    match found {
        "ok" => None,
        "notSetUp" | "off" => Some(SELLER_NOT_SET_UP),
        "conflict" => Some(CONFLICT),
        _ => Some(RELAY_DOWN),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_goes_by_itself_only_once_a_judge_accepted_and_never_after_one_was_sent() {
        let ready = Look { over: false, sent: Sent::None, accepted: true, address: true, set_up: true };
        assert_eq!(next(&ready), Next::FindSeller);
        for (l, want) in [
            (Look { accepted: false, ..ready }, Next::Wait(AWAITING_ACCEPT)),
            (Look { address: false, ..ready }, Next::Wait(NO_ADDRESS)),
            (Look { set_up: false, ..ready }, Next::Wait(NOT_SET_UP)),
            (Look { sent: Sent::ByHand, ..ready }, Next::Nothing),
            (Look { sent: Sent::ByItself, ..ready }, Next::CarryOn),
            (Look { over: true, sent: Sent::ByItself, ..ready }, Next::Nothing),
        ] {
            assert_eq!(next(&l), want, "victim: a buyer whose address goes where nobody is held to it, or goes twice: {l:?}");
        }
        assert_eq!(["ok", "notSetUp", "off", "conflict", "unreachable"].map(seller), [None, Some(SELLER_NOT_SET_UP), Some(SELLER_NOT_SET_UP), Some(CONFLICT), Some(RELAY_DOWN)]);
    }
}
