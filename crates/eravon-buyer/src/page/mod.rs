pub mod check;
pub mod orders;
pub mod out;
pub mod send;
pub mod sign;

use std::cell::RefCell;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub id: String,
    pub instance: String,
    pub pack: Vec<u8>,
}

pub type Orders = Arc<Vec<Held>>;

thread_local! {
    static HELD: RefCell<Orders> = RefCell::new(Orders::default());
}

pub fn holding<T>(orders: &Orders, work: impl FnOnce() -> T) -> T {
    let was = HELD.replace(orders.clone());
    let out = work();
    HELD.set(was);
    out
}

pub mod eravon_send {
    pub mod batch {
        pub fn funds_check(need: u128, have: u128) -> Result<(), ()> {
            if have < need { Err(()) } else { Ok(()) }
        }
    }
}

pub mod eravon_store {
    pub mod record {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Kind {
            OrderFile,
        }

        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct Record {
            pub id: String,
            pub kind: Kind,
            pub(crate) instance: String,
        }

        impl Record {
            pub fn field(&self, k: &str) -> Option<&str> {
                (k == "instance").then_some(self.instance.as_str())
            }
        }
    }

    pub mod seam {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Box_ {
            Packs,
        }
    }

    pub mod fault {
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum Fault {
            Missing(String),
            Unread(String),
        }

        impl Fault {
            pub fn detail(&self) -> String {
                match self {
                    Fault::Missing(why) | Fault::Unread(why) => why.clone(),
                }
            }
        }

        impl From<Fault> for crate::fault::Fault {
            fn from(f: Fault) -> crate::fault::Fault {
                crate::fault::Fault::State(f.detail())
            }
        }
    }
}

pub mod eravon_vault {
    pub use eravon_standard::{kept, lang, tokens};

    pub mod payout {
        pub struct Fault(String);

        impl Fault {
            pub fn name(&self) -> &'static str {
                "E_VAULT_ADDRESS"
            }

            pub fn detail(&self) -> String {
                self.0.clone()
            }
        }

        pub fn accept(address: &str) -> Result<String, Fault> {
            eravon_order_form::payout::accept(address).map_err(|f| match f {
                eravon_order_form::fault::Refused::Path(why) | eravon_order_form::fault::Refused::Address(why) => Fault(why),
            })
        }
    }

    pub mod session {
        use super::vfault::Fault;

        #[derive(Clone, Copy, Debug, Default)]
        pub struct Session;

        impl Session {
            pub fn data(&self) -> &str {
                ""
            }

            pub fn own_key(&self, me: &str, buyer: &str) -> Result<[u8; 32], Fault> {
                if !buyer.eq_ignore_ascii_case(me) {
                    return Err(Fault::NoIdentity(format!("订单的买家钥 {buyer} 不是本席的身份钥 {me}")));
                }
                crate::page::out::key().ok_or(Fault::Locked)
            }
        }
    }

    pub mod vfault {
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum Fault {
            Locked,
            NoIdentity(String),
        }

        impl Fault {
            pub fn name(&self) -> &'static str {
                match self {
                    Fault::Locked => "E_VAULT_LOCKED",
                    Fault::NoIdentity(_) => "E_VAULT_NO_IDENTITY",
                }
            }

            pub fn detail(&self) -> String {
                match self {
                    Fault::Locked => String::new(),
                    Fault::NoIdentity(why) => why.clone(),
                }
            }
        }
    }

    pub mod store {
        use super::super::eravon_store::fault::Fault;
        use super::super::eravon_store::record::{Kind, Record};
        use super::super::eravon_store::seam::Box_;
        use super::super::{Orders, HELD};

        pub struct Store(Orders);

        pub fn open_read(_data: &str) -> Result<Store, Fault> {
            Ok(Store(HELD.with(|h| h.borrow().clone())))
        }

        pub fn archive_of(_data: &str, owner: &str) -> Result<Vec<String>, Fault> {
            Ok(vec![owner.to_string()])
        }

        impl Store {
            pub fn list(&self, _owner: &str, _at: Box_) -> Result<Vec<Record>, Fault> {
                Ok(self.0.iter().map(|h| Record { id: h.id.clone(), kind: Kind::OrderFile, instance: h.instance.clone() }).collect())
            }

            pub fn part(&self, _owner: &str, _at: Box_, id: &str, name: &str) -> Result<Vec<u8>, Fault> {
                self.0.iter().find(|h| h.id == id).filter(|_| name == "pack.json").map(|h| h.pack.clone()).ok_or_else(|| Fault::Missing(name.to_string()))
            }
        }
    }
}
