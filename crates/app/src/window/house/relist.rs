use super::*;
use crate::house::action::Action as Step;
use crate::house::i18n::Key as K;
use crate::house::seller::relist::Updates;
use eravon_cli::deskops::relist as rl;

fn chain_said(chain: u64) -> String {
    crate::house::coin::chain_name(chain, None)
}

fn fees_line(lang: crate::lang::Lang, chain: u64, fees: &[eravon_goods::resolve::Fee]) -> String {
    let t = |k: K| crate::house::i18n::get(lang, k).0;
    fees.iter()
        .filter_map(|f| {
            let q = f.priced.as_ref().ok()?;
            let m = |x: &eravon_terms::u256::U256| crate::house::coin::pair(chain, lang, &x.to_dec(), f.decimals, &f.token).0;
            Some(format!("{} {} · {} {} · {} {}", t(K::CandsQPremium), m(&q.premium), t(K::OrdersKvLf), m(&q.lf), t(K::PlSellerDeposit), m(&q.deposit)))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

pub(super) fn gas_form(ui: &mut egui::Ui, lang: crate::lang::Lang, gas: &[rl::Gas], apart: bool, under: &mut dyn FnMut(&mut egui::Ui, u64)) {
    for g in gas {
        card::form(ui, |ui, f| {
            let coin = crate::house::coin::words(lang);
            let need = eravon_literals::units::pair(&g.need, Some(eravon_literals::constants::NATIVE_DECIMALS), None, coin).0;
            let line = match &g.unread {
                Some((name, detail)) => crate::house::refusal::line(lang, name, detail),
                None if g.enough && apart => crate::house::i18n::filln(K::BundleGasN, &[&g.posts.to_string(), &g.revokes.to_string(), &need]),
                None if g.enough => crate::house::i18n::filln(K::RelistGasN, &[&g.sends().to_string(), &need]),
                None => crate::house::i18n::filln(K::RelistGasShortN, &[&g.sends().to_string(), &need]),
            };
            f.key(("gas-form", g.chain));
            f.info(ui, &chain_said(g.chain), card::Show::Mark(if g.enough { mark::Mark::Ok } else { mark::Mark::Warn }, &line));
        });
        under(ui, g.chain);
    }
}

impl Win {
    pub(super) fn goods_updates(&mut self, ui: &mut egui::Ui, u: &Updates) {
        let lang = crate::lang::lang();
        let t = |k: K| crate::house::i18n::get(lang, k).0;
        let cands = crate::house::seller::relist::cand_rows(&self.shell.desk.data, &self.shell.desk.addr);
        let sub = match (&u.filter.reason, &u.filter.candidate) {
            (Some(r), c) => crate::house::seller::relist::reason_said(lang, r, c.as_deref(), &cands),
            (None, _) => String::new(),
        };
        if !sub.is_empty() {
            states::hint(ui, &sub);
        }
        if u.waiting {
            card::card(ui, |ui| {
                ui.horizontal(|ui| {
                    let _ = mark::mark(ui, mark::Mark::Busy);
                    ui.label(egui::RichText::new(t(K::DoingReadGoods)).color(eravon_ui::palette::c(eravon_ui::palette::C::Ink2)));
                });
            });
            if Self::page_foot(ui, (&t(K::BundleBackGoods), Role::Secondary, true), |_| ()) {
                self.step(Step::RelistClose, &[]);
            }
            return;
        }
        let picked = u.picked();
        if picked.is_empty() {
            states::hint(ui, &t(K::RelistNothing));
        }
        let mut copy: Option<String> = None;
        card::section(ui, &crate::house::i18n::filln(K::BundleProductsN, &[&picked.len().to_string()]), "", |ui| {
            card::form(ui, |ui, f| {
                for i in &picked {
                    let done = u.report.as_ref().and_then(|r| r.done.iter().find(|d| d.id == i.id));
                    let failed = match done {
                        Some(d) => d.got.as_ref().err(),
                        None => i.unrenewed(),
                    };
                    let state = match done.map(|d| &d.got) {
                        Some(Ok(m)) if m.done => (mark::Mark::Ok, t(K::GoodsLinkLive)),
                        Some(Ok(_)) => (mark::Mark::Busy, t(K::RelistStateFinish)),
                        _ if failed.is_some() => (mark::Mark::Bad, t(K::GoodsNotRenewed)),
                        None if i.state == rl::State::Done => (mark::Mark::Ok, t(K::GoodsLinkLive)),
                        _ if i.take_down_failed || i.state == rl::State::Fees || i.state == rl::State::Company => (mark::Mark::Warn, crate::house::seller::relist::state_said(lang, i)),
                        _ => (mark::Mark::Todo, crate::house::seller::relist::state_said(lang, i)),
                    };
                    f.key(("relist-item", i.chain, &i.id));
                    f.info(ui, &format!("{} · {}", i.name, chain_said(i.chain)), card::Show::Mark(state.0, &state.1));
                    if let Some(fault) = failed {
                        let whys = crate::house::seller::relist::why_not_renewed(lang, fault, &cands);
                        if whys.is_empty() {
                            f.info_words(ui, &i.name, &crate::house::refusal::line(lang, &fault.0, &fault.1));
                        }
                        for w in whys {
                            f.info_words(ui, w.who.as_deref().unwrap_or(&i.name), &w.why);
                        }
                        if i.has(eravon_goods::resign::Reason::Standard.word()) {
                            f.info_words(ui, &t(K::GoodsPast), &t(K::ErrEA1PASTLISTING));
                        }
                    }
                    if i.fees_moved() {
                        f.info(ui, &t(K::GoodsFeesWas), card::Show::Text(&fees_line(lang, i.chain, &i.fees_old)));
                        f.info(ui, &t(K::GoodsFeesNow), card::Show::Text(&fees_line(lang, i.chain, &i.fees_new)));
                    }
                }
            });
        });
        for line in u.report.as_ref().map(|r| crate::house::seller::goods::vaults_said(lang, &r.vaults(), &chain_said)).unwrap_or_default() {
            states::note_box(ui, &line);
        }
        let links = u.links();
        let sendable = u.sendable().len();
        let busy = self.shell.key_busy(crate::task::Kind::Goods, Step::RelistSend);
        let mut ask = false;
        let close = Self::page_foot(ui, (&t(K::BundleBackGoods), if sendable == 0 { Role::Primary } else { Role::Secondary }, !busy), |ui| {
            if sendable > 0 {
                ask = key::show(ui, key::Key::new(&crate::house::i18n::filln(K::RelistSendN, &[&sendable.to_string()]), Role::Primary).enabled(!busy).phase(if busy { key::Phase::Busy { frac: None } } else { key::Phase::Idle })).clicked();
            }
            if !links.is_empty() && key::key(ui, &t(K::RelistCopyLinks), Role::Secondary, true).clicked() {
                copy = Some(links.join("\n"));
            }
        });
        if let Some(c) = copy {
            ui.ctx().copy_text(c.clone());
            tell_copied(ui.ctx(), Some(c));
        }
        if ask {
            self.step(Step::RelistAsk, &[]);
        }
        if close {
            self.step(Step::RelistClose, &[]);
        }
        if u.asking {
            self.relist_sheet(ui.ctx(), u);
        }
    }

    fn relist_sheet(&mut self, ctx: &egui::Context, u: &Updates) {
        let lang = crate::lang::lang();
        let n = u.sendable().len();
        let enough = self.may_send();
        let reading = self.fuel_busy();
        let mut asked = None;
        let (_, go, back) = Self::sheet_with(ctx, "relist-ask", eravon_ui::metrics::MODAL_W, |ui, keys| {
            eravon_ui::sheet::title(ui, &crate::house::i18n::filln(K::RelistSendN, &[&n.to_string()]), "");
            gas_form(ui, lang, &u.gas, false, &mut |ui, c| super::ahead::under(ui, &self.shell, c, !reading, &mut asked));
            super::ahead::common(ui, &self.shell);
            Self::sheet_keys(keys, &crate::house::i18n::t(K::CfBack), Some((&crate::house::i18n::filln(K::RelistSendN, &[&n.to_string()]), Role::Primary, enough && n > 0)));
        });
        if let Some((c, a)) = asked {
            self.fuel_ask(Step::PeGas, c, a);
        } else if go {
            self.step(Step::RelistSend, &[]);
        } else if back {
            self.step(Step::RelistClose, &[]);
        }
    }

    pub(super) fn relist_moved_sheet(&mut self, ctx: &egui::Context, m: &rl::Moves) {
        let lang = crate::lang::lang();
        let t = |k: K| crate::house::i18n::get(lang, k).0;
        let head = if m.reason == eravon_goods::resign::Reason::Payout.word() { K::RelistPayoutAskN } else { K::RelistFundAskN };
        let mut pick: Option<bool> = None;
        let out = eravon_ui::sheet::show(ctx, eravon_ui::sheet::Spec::new("relist-moved", eravon_ui::metrics::MODAL_W), &mut pick, |ui, _pick| {
            eravon_ui::sheet::title(ui, &crate::house::i18n::filln(head, &[&m.manual.len().to_string()]), "");
            if !m.auto.is_empty() {
                states::hint(ui, &crate::house::i18n::filln(K::RelistAutoSoonN, &[&m.auto.len().to_string()]));
            }
        }, |ui, pick| {
            if key::key(ui, &crate::house::i18n::filln(K::RelistSendN, &[&m.manual.len().to_string()]), Role::Primary, true).clicked() {
                *pick = Some(true);
            }
            foot_leave(ui, &t(K::RelistLater), true)
        });
        if out.foot || out.esc {
            pick = pick.or(Some(false));
        }
        match pick {
            Some(true) => {
                let reason = m.reason.clone();
                self.step(Step::RelistOpen, &[("reason", &reason), ("ask", "true")]);
            }
            Some(false) => {
                if let Some(p) = self.shell.desk.sh.seller.pay.as_mut() {
                    p.relist_moved = None;
                }
            }
            None => {}
        }
    }
}
