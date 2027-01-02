use crate::say::{count, list, maybe, obj, say, text, Word};
use crate::web::{Standing, Web};
use eravon_literals::json::Out;

pub(crate) const OPEN_ONLY: [&str; 87] = ["agent-make", "agent-pass", "agent-grant", "agent-app", "agent-register", "agent-done", "agent-keys", "agent-line", "agent-change", "agent-net", "agent-stop", "agent-stopping", "agent-stopped", "agent-topup", "pay", "pay-verify", "pay-cand", "pay-terms", "pay-doc", "pay-lapse", "pay-history", "pay-payout", "pay-confirm", "pay-sign", "order-save", "receipt-hand", "pay-address", "pay-batch", "pay-arrived", "pay-resume", "alerts", "acts", "act-sheet", "orders", "order-import", "order", "order-no", "order-judge", "order-docs", "order-history", "order-lapse", "order-ship", "restore-scan", "set-network", "set-node-add", "key-balance", "key-receive", "set-display", "set-data", "set-security", "set-recovery", "set-notify", "set-stations", "set-station-add", "ship-book", "ship-form", "ship-country", "ship-region", "ship-send", "msg-inbox", "chat", "chat-member", "chat-delivery", "chat-close", "evidence", "evidence-outbox", "home", "settings", "confirm-hand", "confirm-send", "cancel", "expire", "refund", "settle", "advance", "sweep", "outcome", "fee-gate", "fee-usdc", "tx-run", "evidence-seal", "dispute-tab", "chat-evidence", "complaint", "export", "quick-unlock", "set-move-app"];

impl Web {
    pub(crate) fn fields(&self, screen: &str) -> Vec<(&'static str, Out)> {
        let address = self.address();
        let words = |w: Option<Vec<String>>| maybe(w, |w| list(w, text));
        let stale = self.stale();
        match screen {
            "start" => vec![
                ("fatal", maybe(self.fatal.as_ref(), |t| obj(vec![("code", text(t.code.clone())), ("detail", text(t.detail.clone()))]))),
                ("store", obj(vec![("iosTab", Out::B(self.place.ios_tab))])),
            ],
            "new-words" => {
                let shown = self.placed_words();
                vec![("wordsShown", Out::B(shown.is_some())), ("shownWords", words(shown))]
            }
            "new-check" => {
                let of = |p: &[usize]| list(p, |i| count(*i));
                let f = self.hold.fresh.as_ref();
                vec![("fresh", obj(vec![("bad", of(f.map(|f| f.bad.as_slice()).unwrap_or_default())), ("picks", of(f.map(|f| f.picks.as_slice()).unwrap_or_default()))]))]
            }
            "backup-file" => vec![
                ("backup", obj(vec![("name", text(self.file_name().unwrap_or_default())), ("ordersNow", count(self.orders().len())), ("stale", Out::B(stale.is_some())), ("why", maybe(stale, text))])),
                ("backupPeek", if self.hold.looked { obj(vec![("address", maybe(address.clone(), text))]) } else { Out::Null }),
                ("verify", maybe(self.hold.verify, text)),
                ("anchor", maybe(address, text)),
            ],
            "setup-done" => vec![("anchor", maybe(address, text)), ("store", obj(vec![("persisted", maybe(self.place.persisted, Out::B))]))],
            "restore" => vec![("anchor", maybe(address, text)), ("merged", count(self.hold.merged))],
            "restore-words" => vec![("anchor", maybe(address, text)), ("badWord", maybe(self.hold.bad_word, count))],
            "restore-file" => {
                let peek = self.hold.unshut.as_ref().map(|u| obj(vec![("address", text(u.inside.address.clone())), ("created", text(crate::when::minute(u.inside.at))), ("createdSecs", crate::when::secs(u.inside.at)), ("orders", count(u.inside.orders.len()))]));
                vec![("anchor", maybe(address, text)), ("backupPeek", maybe(peek, |p| p))]
            }
            "unlock" => {
                let damaged = self.damaged.as_ref().map(|d| obj(vec![("code", text("E_WEB_VAULT")), ("detail", text(d.clone())), ("next", text(say(Word::FaultNextLockedOut, self.lang)))]));
                vec![("damaged", maybe(damaged, |d| d)), ("quick", text("none")), ("triesLeft", Out::N(self.tries_left().into()))]
            }
            "wipe" => vec![
                ("backup", obj(vec![("stale", Out::B(stale.is_some()))])),
                ("openOrders", count(self.orders().len())),
                ("pinLeft", maybe(self.hold.pin_left, |n| Out::N(n.into()))),
                ("unlocked", Out::B(self.standing() == Standing::Open)),
            ],
            "settings" => {
                let one = |id: &str, w: Word| obj(vec![("id", text(id)), ("label", text(say(w, self.lang)))]);
                let mut first = vec![one("display", Word::SetAppearance), one("network", Word::SetNetwork), one("stations", Word::MsgRelays), one("ship", Word::ShipOne)];
                if self.has_market() {
                    first.push(obj(vec![("id", text("agent")), ("label", text(crate::own::own(crate::own::Own::SetAgent, self.lang)))]));
                }
                let first = Out::A(first);
                let then = Out::A(vec![one("security", Word::PhoneSecSecurity), one("data", Word::SetSecData)]);
                vec![
                    ("homeChains", self.chains_out(false)),
                    ("shown", obj(vec![
                        ("backup", obj(vec![("staleOrders", count(self.orders_unfiled()))])),
                        ("net", self.lines_out(false)),
                        ("notify", obj(vec![("bound", self.notify_on())])),
                        ("sections", Out::A(vec![first, then])),
                        ("version", text(self.version.clone())),
                    ])),
                ]
            }
            "set-words" => vec![("words", words(self.hold.shown.clone()))],
            "set-wipe" => vec![("shown", obj(vec![("backup", obj(vec![("openOrders", count(self.orders().len())), ("staleOrders", count(self.orders_unfiled()))]))]))],
            "entry" => vec![("entry", self.entry_field())],
            crate::notify::PAGE => self.notify_fields(),
            "set-stations" => self.stations_fields(),
            "set-station-add" => self.station_add_fields(),
            "ship-book" | "ship-form" | "ship-country" | "ship-region" | "ship-send" => self.ship_fields(screen),
            "msg-inbox" => self.inbox_fields(),
            "chat" => self.chat_fields(),
            "chat-member" => self.member_fields(),
            "chat-delivery" => self.delivery_fields(),
            "evidence" => self.proof_fields(),
            "complaint" => self.complaint_fields(),
            "export" => self.export_fields(),
            "ask-login" | "ask-prove" => self.sign_fields(),
            "set-move-app" => self.move_fields(),
            "evidence-seal" => self.seal_fields(),
            "dispute-tab" => self.dispute_fields(),
            "chat-evidence" => self.chat_evidence_fields(),
            "evidence-outbox" => self.outbox_fields(),
            "order-save" | "receipt-hand" | "pay-address" | "pay-batch" | "pay-arrived" | "pay-resume" => self.door_fields(screen),
            "home" | "alerts" | "acts" | "act-sheet" | "orders" | "order-import" => self.orders_fields(screen),
            "order" | "order-no" | "order-judge" | "order-docs" | "order-history" | "order-lapse" | "order-ship" => self.order_fields(screen),
            "set-network" | "set-node-add" | "key-balance" | "key-receive" | "set-display" | "set-data" => self.net_fields(screen),
            "restore-scan" => self.restore_fields(),
            "fee-usdc" => self.fee_usdc_fields(),
            s if crate::after::PAGES.iter().any(|(p, _)| *p == s) => self.after_fields(s),
            s if s.starts_with("agent-") => self.agent_fields(s),
            s if s.starts_with("pay") => self.pay_fields(s),
            _ => Vec::new(),
        }
    }
}
