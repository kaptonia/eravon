use super::webcard::{rows, who_lines, words, ROW_GAP};
use super::*;
use crate::house::i18n::{filln, t, Key};
use crate::house::receipt_link::{self as r, Card, Mark, Shown};
use eravon_ui::palette::C;
use eravon_ui::tokens::Type;

fn note(ui: &mut egui::Ui, s: &str, ink: C) {
    ui.add_space(ROW_GAP);
    words(ui, s, Type::Body, ink);
}

fn order(ui: &mut egui::Ui, s: &Shown, sums: Option<&r::Sums>, many: bool, live: bool) -> bool {
    let mut facts = vec![Key::PlTitle, Key::OrdersAmount, Key::IdSeatGrantee];
    if s.payout.is_some() {
        facts.push(Key::PlPayout);
    }
    facts.extend([Key::TrOrderAddr, Key::SetChain]);
    if matches!(s.mark, Mark::Reading | Mark::Ready | Mark::Bad) {
        facts.push(Key::SetOpenWindow);
    }
    if sums.is_some() {
        facts.extend([Key::OrdersKvBond, Key::WlFee]);
    }
    let labels: Vec<String> = facts.iter().map(|k| t(*k)).collect();
    rows(ui, &labels, |ui, i| match facts[i] {
        Key::PlTitle => words(ui, &s.title, Type::Body, C::Ink),
        Key::OrdersAmount => {
            words(ui, &s.amount, Type::Body, C::Ink);
            match s.paid {
                Some(true) => words(ui, &t(Key::BoArrived), Type::Note, C::Ink2),
                Some(false) => words(ui, &t(Key::RlUnpaid), Type::Note, C::WarnInk),
                None => {}
            }
        }
        Key::IdSeatGrantee => who_lines(ui, &s.buyer_name, &s.buyer),
        Key::PlPayout => words(ui, s.payout.as_deref().unwrap_or_default(), Type::MonoSmall, C::Ink2),
        Key::TrOrderAddr => words(ui, &s.instance, Type::MonoSmall, C::Ink2),
        Key::SetChain => words(ui, &s.chain, Type::Body, C::Ink),
        Key::OrdersKvBond => words(ui, sums.map_or("", |x| &x.deposit), Type::Body, C::Ink),
        Key::WlFee => words(ui, sums.map_or("", |x| &x.fee), Type::Body, C::Ink),
        _ => words(ui, &s.open_by, Type::Body, C::Ink),
    });
    match (s.mark, &s.why) {
        (Mark::Reading, _) => note(ui, &t(Key::OrdersWordReading), C::Ink2),
        (Mark::Opened, _) => note(ui, &t(Key::OrdersSentDeploy), C::OkInk),
        (Mark::Sent, Some(w)) => note(ui, w, C::Ink2),
        (Mark::Bad, Some(w)) => note(ui, w, C::WarnInk),
        _ => {}
    }
    let mut view = false;
    if many && live && s.viewable && matches!(s.mark, Mark::Opened | Mark::Sent) {
        ui.add_space(ROW_GAP);
        view = key::show(ui, key::Key::new(&t(Key::HomeGoOrder), Role::Secondary)).clicked();
    }
    view
}

impl Win {
    pub(super) fn receipt_modal(&mut self, ctx: &egui::Context) {
        let Some(card) = self.shell.desk.receipt.clone() else { return };
        if self.shell.covered() {
            return;
        }
        match &card.rows {
            Some(rows) if rows.is_empty() => self.receipt_other(ctx, &card),
            _ => self.receipt_ask(ctx, &card),
        }
    }

    fn receipt_other(&mut self, ctx: &egui::Context, card: &Card) {
        let name = card.others.first().map(|o| o.name.clone()).unwrap_or_default();
        let (_, go, back) = Self::sheet_with(ctx, "receipt-other", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(Key::WlKindOpen), "");
            note(ui, &filln(Key::RlOther, &[&name]), C::Ink);
            Self::sheet_keys(keys, &t(Key::CfBack), Some((&t(Key::RlSwitch), Role::Primary, true)));
        });
        if go {
            self.step(Step::OpenAsk, &[("v", "switch")]);
        } else if back {
            self.step(Step::OpenAsk, &[("v", "cancel")]);
        }
    }

    fn receipt_ask(&mut self, ctx: &egui::Context, card: &Card) {
        let sh = &self.shell;
        let book = r::names(sh, card);
        let list = card.rows.clone().unwrap_or_default();
        let shown: Vec<Option<Shown>> = list.iter().map(|x| r::shown(sh, card, x, &book)).collect();
        let many = list.len() > 1;
        let ready = list.iter().filter(|x| r::ready(x)).count();
        let single = shown.first().and_then(Option::as_ref).filter(|_| !many);
        let view_only = single.is_some_and(|s| matches!(s.mark, Mark::Opened | Mark::Sent));
        let (view, go, back) = Self::sheet_with(ctx, "receipt-ask", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(Key::WlKindOpen), "");
            let mut view = None;
            if card.rows.is_none() {
                note(ui, &t(Key::OrdersWordReading), C::Ink2);
            }
            let sums = r::sums(card);
            if let Some(s) = sums.as_ref().filter(|_| many) {
                rows(ui, &[t(Key::OrdersKvBond), t(Key::WlFee)], |ui, i| words(ui, if i == 0 { &s.deposit } else { &s.fee }, Type::Body, C::Ink));
            }
            for (i, s) in shown.iter().enumerate() {
                if i > 0 || (many && sums.is_some()) {
                    ui.add_space(ROW_GAP);
                    ui.separator();
                }
                match s {
                    Some(s) => {
                        if ui.push_id(("receipt", i), |ui| order(ui, s, sums.as_ref().filter(|_| !many), many, !card.sending)).inner {
                            view = Some(i);
                        }
                    }
                    None => note(ui, &r::refused_row(&list[i], &card.me), C::WarnInk),
                }
            }
            for o in &card.others {
                note(ui, &filln(Key::RlOthers, &[&o.count.to_string(), &o.name]), C::Ink2);
            }
            if let Some(s) = r::trouble(card) {
                ui.add_space(ROW_GAP);
                states::banner(ui, states::Banner::Bad, &s, |_| ());
            }
            if view_only {
                Self::sheet_keys(keys, &t(Key::ToastClose), Some((&t(Key::HomeGoOrder), Role::Primary, !card.sending)));
            } else if card.done {
                Self::sheet_keys(keys, &t(Key::ToastClose), None);
            } else {
                let label = t(if many { Key::RlAll } else { Key::WlKindOpen });
                Self::sheet_keys(keys, &t(Key::CfBack), Some((&label, Role::Commit, ready > 0 && !card.sending && card.pressed.is_none())));
            }
            view
        });
        if let Some(i) = view {
            self.step(Step::OpenAsk, &[("v", "view"), ("n", &i.to_string())]);
        } else if go {
            self.step(Step::OpenAsk, &[("v", if view_only { "view" } else { "go" })]);
        } else if back {
            self.step(Step::OpenAsk, &[("v", "cancel")]);
        }
    }
}
