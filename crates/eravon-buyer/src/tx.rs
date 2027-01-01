#[cfg(not(feature = "net"))]
pub use crate::page::out::{post, Keep};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pay,
    Open,
    Fee,
    Approve,
    Dispute,
    Confirm,
    Commit,
    Advance,
    Settle,
    Expire,
    Sweep,
    Send,
    Cancel,
    Deposit,
    Wrap,
    Unwrap,
    Swap,
    Revoke,
    Gasless,
    Withdraw,
    Prove,
    Finalize,
    Deliver,
    Refund,
    Redraw,
    List,
    Unlist,
    Consent,
}

impl Kind {
    pub const ALL: [Kind; 28] = [
        Kind::Pay,
        Kind::Open,
        Kind::Fee,
        Kind::Approve,
        Kind::Dispute,
        Kind::Confirm,
        Kind::Commit,
        Kind::Advance,
        Kind::Settle,
        Kind::Expire,
        Kind::Sweep,
        Kind::Send,
        Kind::Cancel,
        Kind::Deposit,
        Kind::Wrap,
        Kind::Unwrap,
        Kind::Swap,
        Kind::Revoke,
        Kind::Gasless,
        Kind::Withdraw,
        Kind::Prove,
        Kind::Finalize,
        Kind::Deliver,
        Kind::Refund,
        Kind::Redraw,
        Kind::List,
        Kind::Unlist,
        Kind::Consent,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            Kind::Pay => eravon_cli::buyer::PAY_KIND,
            Kind::Open => "open",
            Kind::Fee => "fee",
            Kind::Approve => "approve",
            Kind::Dispute => "dispute",
            Kind::Confirm => "confirm",
            Kind::Commit => "commit",
            Kind::Advance => "advance",
            Kind::Settle => "settle",
            Kind::Expire => "expire",
            Kind::Sweep => "sweep",
            Kind::Send => "send",
            Kind::Cancel => "cancel",
            Kind::Deposit => "deposit",
            Kind::Wrap => "wrap",
            Kind::Unwrap => "unwrap",
            Kind::Swap => "swap",
            Kind::Revoke => "revoke",
            Kind::Gasless => "gasless",
            Kind::Withdraw => "withdraw",
            Kind::Prove => "prove",
            Kind::Finalize => "finalize",
            Kind::Deliver => "deliver",
            Kind::Refund => "refund",
            Kind::Redraw => "redraw",
            Kind::List => "list",
            Kind::Unlist => "unlist",
            Kind::Consent => eravon_cli::deskops::consent::KIND,
        }
    }

    pub fn of(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.word() == s)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub kind: Kind,
    pub order: String,
    pub token: String,
    pub amount: String,
}

impl Tag {
    pub fn of(kind: Kind, order: &str) -> Tag {
        Tag { kind, order: order.to_ascii_lowercase(), token: String::new(), amount: String::new() }
    }

    pub fn moving(kind: Kind, order: &str, token: &str, amount: &str) -> Tag {
        Tag { kind, order: order.to_ascii_lowercase(), token: token.to_ascii_lowercase(), amount: amount.to_string() }
    }
}
