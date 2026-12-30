use super::*;
use crate::house::action::Action as Step;

impl Win {
    pub(super) fn paste_card(&mut self, ctx: &egui::Context) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(os) = self.shell.desk.sh.seller.orders.as_ref().filter(|o| o.paste.open) else { return };
        let mut text = os.paste.text.clone();
        let taking = self.shell.key_busy(crate::task::Kind::Orders, Step::OrderPaste);
        let (_, send, close) = Self::sheet_with(ctx, "orders-paste", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(crate::house::i18n::Key::OrdersPasteKey), "");
            input::area_hint(ui, &mut text, 3, &t(crate::house::i18n::Key::OrdersPasteHint));
            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&t(crate::house::i18n::Key::OrdersPaste), Role::Primary, !taking && !text.trim().is_empty())));
            keys.busy = taking;
        });
        if let Some(o) = self.shell.desk.sh.seller.orders.as_mut() {
            o.paste.text = text.clone();
        }
        if send {
            let v = text.clone();
            self.step(Step::OrderPaste, &[("v", &v)]);
        } else if close {
            self.step(Step::OrderPasteClose, &[]);
        }
    }

    pub(super) fn refund_card(&mut self, ctx: &egui::Context) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let said = self.shell.desk.sh.seller.orders.as_ref().and_then(|o| o.said.clone());
        let Some(c) = self.shell.desk.sh.seller.orders.as_ref().and_then(|o| o.open.card.clone()) else { return };
        let (order, chain) = self.shell.desk.sh.seller.orders.as_ref().map(|o| (o.order.clone(), o.chain())).unwrap_or_default();
        let m = |x: &str| crate::house::orders::money_tip(chain, lang, order.as_ref(), x);
        let full = |x: &str| format!("{} · {x}", crate::house::orders::money(chain, lang, order.as_ref(), x));
        let by_seller = |a: eravon_ui::layer::Amount| eravon_ui::layer::Amount::new(crate::house::shown::figure::by_seller(lang, &a.shown), crate::house::shown::figure::by_seller(lang, &a.whole));
        let lf_back = !c.lf_back.trim_start_matches('0').is_empty();
        let (_, send, close) = Self::sheet_with(ctx, "orders-refund", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(crate::house::i18n::Key::OrdersCardTitle), "");
            Self::sheet_said(ui, "refund_card-said", said.as_ref());
            let (co, co_err) = self.order_route();
            if let Some(e) = &co_err {
                said_note(ui, "order_cards-said-3", lang, &e.name, &e.detail);
            }
            let mut rows = vec![
                (t(crate::house::i18n::Key::ExPrice), kv::Val::Amount(m(&c.amount))),
                (t(crate::house::i18n::Key::CandsQPremium), kv::Val::Amount(by_seller(m(&c.judge_fee)))),
                (t(crate::house::i18n::Key::OrdersCardBuyer), kv::Val::Amount(m(&c.to_buyer))),
                (t(crate::house::i18n::Key::OrdersCardBond), kv::Val::Amount(m(&c.bond_back))),
            ];
            if lf_back {
                rows.push((t(crate::house::i18n::Key::OrdersCardLf), kv::Val::Amount(m(&c.lf_back))));
            }
            let refs: Vec<(&str, kv::Val)> = rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
            kv::kv(ui, &refs);
            if let Some(o) = &order {
                eravon_ui::fold::fold(ui, "orders-refund-det", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                    let mut det = vec![
                        (t(crate::house::i18n::Key::ExPrice), kv::Val::Mono(full(&c.amount))),
                        (t(crate::house::i18n::Key::CandsQPremium), kv::Val::Mono(crate::house::shown::figure::by_seller(lang, &full(&c.judge_fee)))),
                        (t(crate::house::i18n::Key::OrdersCardBuyer), kv::Val::Mono(full(&c.to_buyer))),
                        (t(crate::house::i18n::Key::OrdersCardBond), kv::Val::Mono(full(&c.bond_back))),
                    ];
                    if lf_back {
                        det.push((t(crate::house::i18n::Key::OrdersCardLf), kv::Val::Mono(full(&c.lf_back))));
                    }
                    det.push((t(crate::house::i18n::Key::SetContractAddr), kv::Val::Mono(o.instance.clone())));
                    let refs: Vec<(&str, kv::Val)> = det.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                    kv::kv(ui, &refs);
                });
            }
            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&if co { t(crate::house::i18n::Key::OrdersCompanyExportKey) } else { t(crate::house::i18n::Key::OrdersCardTitle) }, Role::Commit, co_err.is_none())));
        });
        if send {
            self.step(Step::RefundSend, &[]);
        } else if close {
            self.step(Step::RefundClose, &[]);
        }
    }

    pub(super) fn evidence_card(&mut self, ctx: &egui::Context) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let said = self.shell.desk.sh.seller.orders.as_ref().and_then(|o| o.said.clone());
        let Some(m) = self.shell.desk.sh.seller.orders.as_ref().and_then(|o| o.open.evidence.clone()) else { return };
        let (mut kit, mut picked) = (None::<Option<String>>, None::<String>);
        let mut note = m.note.clone();
        let (co, co_err) = self.order_route();
        let (_, send, close, taken) = self.sheet_take(ctx, "orders-evidence", eravon_ui::metrics::MODAL_WIDE_W, crate::platform::Pick::FileOrFolder, |ui, keys| {
            Self::sheet_head(ui, &t(crate::house::i18n::Key::OrdersEvidenceKey), "");
            Self::sheet_said(ui, "evidence_card-said", said.as_ref());
            if let Some(e) = &co_err {
                said_note(ui, "order_cards-said-4", lang, &e.name, &e.detail);
            }
            let away = matches!(&m.kits, Err(s) if crate::house::settings::zk_away(s).is_some());
            if !away {
                card::group_title(ui, &t(crate::house::i18n::Key::OrdersKits));
            }
            match &m.kits {
                Ok(ks) => {
                    card::form(ui, |ui, f| {
                        for k in ks {
                            let (name, sub) = crate::house::shown::order::kit_lines(k, lang);
                            if pick_row(ui, f, m.kit.as_deref() == Some(k.id.as_str()), true, &name, (&sub, C::Ink3)).clicked() {
                                kit = Some(Some(k.id.clone()));
                            }
                        }
                        if pick_row(ui, f, m.kit.is_none(), true, &t(crate::house::i18n::Key::OrdersKitNone), ("", C::Ink3)).clicked() {
                            kit = Some(None);
                        }
                    });
                }
                Err(s) => {
                    if !away {
                        said_note(ui, "order_cards-said-5", lang, &s.name, &s.detail);
                    }
                }
            }
            chosen_row(ui, &m.path, lang);
            if m.reading {
                eravon_ui::states::skeleton_lines(ui, &eravon_ui::house::SKELETON_TWO);
            }
            match &m.sheet {
                Some(Ok((h, files))) => {
                    for (i, (n, b)) in files.iter().enumerate() {
                        eravon_ui::drop::file_row(ui, &format!("f{i}"), &eravon_ui::width::file_name(n), &size_say(*b as u64), false, "");
                    }
                    eravon_ui::fold::fold(ui, "orders-evidence-det", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                        kv::kv(ui, &[(t(crate::house::i18n::Key::OrdersManifest).as_str(), kv::Val::Mono(h.clone()))]);
                    });
                }
                Some(Err(s)) => states::err_box(ui, "orders-evidence-err", &crate::house::refusal::line(lang, &s.name, &s.detail), &t(crate::house::i18n::Key::SaidNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&s.name, &s.detail)),
                None => {}
            }
            field(ui, &t(crate::house::i18n::Key::OrdersNote), None, |ui| {
                input::line(ui, &mut note, "");
            });
            let go = if co { t(crate::house::i18n::Key::OrdersCompanyExportKey) } else { t(crate::house::i18n::Key::OrdersEvidenceKey) };
            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&go, Role::Commit, co_err.is_none() && matches!(m.sheet, Some(Ok(_))))));
        });
        let addr = self.shell.desk.addr.clone();
        if let Some(os) = self.shell.desk.sh.seller.orders.as_mut() {
            if os.open.evidence.as_ref().is_some_and(|x| x.note != note) {
                os.evidence_note(&addr, &note);
            }
        }
        picked = taken.or(picked);
        if let Some(k) = kit {
            self.step(Step::EvidenceKit, &[("id", &k.unwrap_or_default())]);
        } else if let Some(p) = picked {
            self.step(Step::EvidencePick, &[("path", &p)]);
        } else if send {
            self.step(Step::EvidenceSend, &[]);
        } else if close {
            self.step(Step::EvidenceClose, &[]);
            self.shell.desk.flush();
        }
    }

    pub(super) fn settle_card(&mut self, ctx: &egui::Context) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let said = self.shell.desk.sh.seller.orders.as_ref().and_then(|o| o.said.clone());
        let Some(m) = self.shell.desk.sh.seller.orders.as_ref().and_then(|o| o.open.settle.clone()) else {
            self.shell.desk.settle_form = None;
            return;
        };
        let (mut pct, mut seg, mut free) = self.shell.desk.settle_form.clone().unwrap_or_else(|| {
            let seg = SETTLE_DAYS.iter().position(|d| d.to_string() == m.days.trim());
            (bps_to_pct(&m.bps), seg, if seg.is_none() { m.days.clone() } else { String::new() })
        });
        let second = matches!(&m.offer, Some(Ok(_)));
        let stands = self.shell.desk.sh.seller.orders.as_ref().is_some_and(|o| o.open.offer_link.is_some() || o.open.posted_offers().iter().any(|x| x.live));
        let (offered, hit, back) = Self::sheet_pick(ctx, "orders-settle", eravon_ui::metrics::MODAL_WIDE_W, |ui, keys| {
            Self::sheet_head(ui, &t(crate::house::i18n::Key::OrdersSettleKey), &t(if second { crate::house::i18n::Key::OrdersSettleStep2 } else { crate::house::i18n::Key::OrdersSettleStep1 }));
            Self::sheet_said(ui, "settle_card-said", said.as_ref());
            let (co, co_err) = self.order_route();
            if let Some(e) = &co_err {
                said_note(ui, "order_cards-said-6", lang, &e.name, &e.detail);
            }
            match &m.offer {
                Some(Ok(v)) => {
                    if let Err(s) = &v.preview {
                        said_hint(ui, "order_cards-said-1", lang, &s.name, &s.detail, true);
                    }
                    let can_look = v.preview.is_ok();
                    if let Ok(l) = &v.preview {
                        kv::kv(ui, &[(t(crate::house::i18n::Key::OrdersSettleLink).as_str(), kv::Val::Mono(l.clone()))]);
                    }
                    Self::sheet_keys(keys, &t(crate::house::i18n::Key::ToastClose), Some((&t(crate::house::i18n::Key::GoodsCopyLink), Role::Secondary, can_look)));
                    true
                }
                other => {
                    if stands {
                        states::hint(ui, &t(crate::house::i18n::Key::OrdersOfferStands));
                    }
                    field(ui, &t(crate::house::i18n::Key::OrdersBps), None, |ui| {
                        input::line(ui, &mut pct, "60");
                    });
                    if !pct.trim().is_empty() && pct_to_bps(&pct).is_none() {
                        states::hint(ui, &t(crate::house::i18n::Key::OrdersPctBad));
                    }
                    field(ui, &t(crate::house::i18n::Key::OrdersDays), None, |ui| {
                        let labels = [t(crate::house::i18n::Key::OrdersDay1), t(crate::house::i18n::Key::OrdersDay3), t(crate::house::i18n::Key::OrdersDay7), t(crate::house::i18n::Key::OrdersDayFree)];
                        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                        let cells: Vec<eravon_ui::seg::Cell> = refs.iter().map(|w| eravon_ui::seg::Cell { text: w, count: None }).collect();
                        let pick = eravon_ui::seg::seg(ui, "settle-days", &cells, seg.unwrap_or(3));
                        if let Some(i) = pick {
                            seg = (i < 3).then_some(i);
                        }
                        if seg.is_none() {
                            input::line(ui, &mut free, &t(crate::house::i18n::Key::OrdersDaysHint));
                        }
                    });
                    if let Some(Err(s)) = other {
                        said_note(ui, "order_cards-said-7", lang, &s.name, &s.detail);
                    }
                    let days_now = seg.map_or_else(|| free.trim().to_string(), |i| SETTLE_DAYS[i].to_string());
                    let ready = pct_to_bps(&pct).is_some() && !days_now.is_empty();
                    let go = if co { t(crate::house::i18n::Key::OrdersCompanyExportKey) } else { t(crate::house::i18n::Key::OrdersMakeOffer) };
                    Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&go, Role::Commit, ready && co_err.is_none())));
                    false
                }
            }
        });
        let (make, look, close) = if offered { (false, hit == Some(0), back) } else { (hit == Some(0), false, back) };
        let bps = pct_to_bps(&pct).unwrap_or_default();
        let days = seg.map_or_else(|| free.trim().to_string(), |i| SETTLE_DAYS[i].to_string());
        self.shell.desk.settle_form = Some((pct, seg, free));
        if let Some(x) = self.shell.desk.sh.seller.orders.as_mut().and_then(|o| o.open.settle.as_mut()) {
            x.bps = bps.clone();
            x.days = days.clone();
        }
        if make {
            self.step(Step::SettleMake, &[("bps", &bps), ("days", &days)]);
        } else if look {
            let url = self.shell.desk.sh.seller.orders.as_mut().and_then(|o| o.settle_preview());
            if let Some(u) = &url {
                ctx.copy_text(u.clone());
                tell_copied(ctx, Some(u.clone()));
            }
            self.shell.desk.tr.push(crate::house::action::Action::SettlePreview, eravon_dispute::mark::FEATURE, url.unwrap_or_default());
            self.shell.desk.flush();
        } else if close {
            self.step(Step::SettleClose, &[]);
        }
    }

    pub(super) fn deliver_card(&mut self, ctx: &egui::Context) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let said = self.shell.desk.sh.seller.orders.as_ref().and_then(|o| o.said.clone());
        let Some(m) = self.shell.desk.sh.seller.orders.as_ref().and_then(|o| o.open.deliver.clone()) else { return };
        let mut picked = None::<String>;
        let (mut note, mut method) = (m.note.clone(), m.method.clone());
        let (co, co_err) = self.order_route();
        let (_, send, close, taken) = self.sheet_take(ctx, "orders-deliver", eravon_ui::metrics::MODAL_WIDE_W, crate::platform::Pick::FileOrFolder, |ui, keys| {
            Self::sheet_head(ui, &t(crate::house::i18n::Key::OrdersDeliverKey), "");
            Self::sheet_said(ui, "deliver_card-said", said.as_ref());

            if let Some(e) = &co_err {
                said_note(ui, "order_cards-said-8", lang, &e.name, &e.detail);
            }
            chosen_row_optional(ui, &m.path, lang);
            if m.reading {
                eravon_ui::states::skeleton_lines(ui, &eravon_ui::house::SKELETON_TWO);
            }
            match &m.sheet {
                Some(Ok((h, files))) => {
                    for (i, (n, b)) in files.iter().enumerate() {
                        eravon_ui::drop::file_row(ui, &format!("f{i}"), &eravon_ui::width::file_name(n), &size_say(*b as u64), false, "");
                    }
                    details_list(ui, "orders-deliver-det", &[(&t(crate::house::i18n::Key::OrdersManifest), kv::Val::Mono(h.clone()))]);
                }
                Some(Err(s)) => said_hint(ui, "order_cards-said-2", lang, &s.name, &s.detail, true),
                None => {}
            }
            field(ui, &t(crate::house::i18n::Key::OrdersNote), Some(&t(crate::house::i18n::Key::DeliverOptional)), |ui| {
                input::line(ui, &mut note, "");
            });
            field(ui, &t(crate::house::i18n::Key::OrdersMethod), None, |ui| {
                input::line(ui, &mut method, "");
            });
            if !m.key_on {
                states::note_box(ui, &crate::house::i18n::library(lang, &m.key_note));
            } else if m.path.is_empty() && note.trim().is_empty() && !m.reading {
                states::note_box(ui, &t(crate::house::i18n::Key::DeliverEmptyHint));
            }
            let ready = m.key_on && co_err.is_none() && !m.reading && !matches!(m.sheet, Some(Err(_)));
            let go = if co { t(crate::house::i18n::Key::OrdersCompanyExportKey) } else { t(crate::house::i18n::Key::OrdersDeliverKey) };
            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&go, Role::Commit, ready)));
        });
        let addr = self.shell.desk.addr.clone();
        if let Some(os) = self.shell.desk.sh.seller.orders.as_mut() {
            if let Some(x) = os.open.deliver.as_mut() {
                x.method = method;
            }
            if os.open.deliver.as_ref().is_some_and(|x| x.note != note) {
                os.deliver_note(&addr, &note);
            }
        }
        picked = taken.or(picked);
        if let Some(p) = picked {
            self.step(Step::DeliverPick, &[("path", &p)]);
        } else if send {
            self.step(Step::DeliverSend, &[]);
        } else if close {
            self.step(Step::DeliverClose, &[]);
        }
    }
}

const SETTLE_DAYS: [u32; 3] = [1, 3, 7];

fn pct_to_bps(s: &str) -> Option<String> {
    let s = s.trim();
    let (int, frac) = s.split_once('.').unwrap_or((s, ""));
    if int.is_empty() || frac.len() > 2 || !int.bytes().all(|b| b.is_ascii_digit()) || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let bps = int.parse::<u64>().ok()?.checked_mul(100)? + format!("{frac:0<2}").parse::<u64>().ok()?;
    (bps <= 10_000).then(|| bps.to_string())
}

fn bps_to_pct(s: &str) -> String {
    match s.trim().parse::<u64>() {
        Ok(b) if b % 100 == 0 => (b / 100).to_string(),
        Ok(b) => format!("{}.{:02}", b / 100, b % 100).trim_end_matches('0').to_string(),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod pct {
    #[test]
    fn percent_turns_into_bps_and_back() {
        assert_eq!(super::pct_to_bps("12.5").as_deref(), Some("1250"));
        assert_eq!(super::pct_to_bps("100").as_deref(), Some("10000"));
        assert_eq!(super::pct_to_bps("100.01"), None);
        assert_eq!(super::pct_to_bps("1.234"), None);
        assert_eq!(super::bps_to_pct("1250"), "12.5");
        assert_eq!(super::bps_to_pct("10000"), "100");
    }
}

#[cfg(test)]
pub(super) mod drawn_tests {
    use super::super::super::{fresh_win, Typed, Ux, Win};
    use crate::house::orders::{CardView, Open, Orders};
    use crate::shell::Shell;
    use eravon_ui::egui;

    pub(crate) fn drawn(sh: Shell, mut draw: impl FnMut(&mut Win, &egui::Context)) -> String {
        fn into(s: &egui::Shape, out: &mut Vec<String>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| into(s, out)),
                egui::Shape::Text(t) => out.push(t.galley.job.text.clone()),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let mut w = fresh_win(sh, Typed::default(), Ux::default());
        let mut words = Vec::new();
        for i in 0..20 {
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 760.0))), time: Some(f64::from(i) * 0.1), ..Default::default() };
            let out = ctx.run_ui(raw, |ui| draw(&mut w, ui.ctx()));
            words.clear();
            out.shapes.iter().for_each(|c| into(&c.shape, &mut words));
        }
        words.join("\n")
    }

    #[test]
    fn a_refund_on_another_chain_names_its_coin_as_that_chain_does() {
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::find(), missing: Vec::new() });
        let base = eravon_literals::constants::network_of(84_532).expect("Base Sepolia is a chain of the table");
        let usdc = eravon_vault::tokens::on_chain(&crate::house::coin::rows(), base.chain_id).into_iter().find(|t| t.label == "USDC").expect("its USDC").address;
        let o = eravon_watch::order::Order {
            id: "o1".into(),
            case_id: String::new(),
            instance: "0x00000000000000000000000000000000000000b1".into(),
            buyer_key: String::new(),
            buyer_payout: String::new(),
            verdict: String::new(),
            token: usdc,
            need: "1200000".into(),
            open_by: 0,
            candidate: 0,
            expiry: 0,
            state: eravon_watch::order::State::Deployed,
            balance: String::new(),
            gap: String::new(),
            note: String::new(),
            notice: String::new(),
            notice_at: 0,
            deploy_tx: String::new(),
            expire_tx: String::new(),
            source: "paste".into(),
            opened: 0,
            extra: vec![(eravon_watch::units::FIELD.to_string(), "6".to_string())],
        };
        let card = CardView { amount: "1200000".into(), accepted: true, judge_fee: "50000".into(), to_buyer: "1200000".into(), bond_back: "60000".into(), lf_back: "0".into() };
        sh.desk.sh.seller.orders = Some(Orders { sel_chain: Some(base.chain_id), order: Some(o), open: Open { card: Some(card), ..Open::default() }, ..Orders::default() });
        let said = drawn(sh, |w, ctx| w.refund_card(ctx));
        assert!(said.contains("1.2") && said.contains("USDC") && !said.contains(crate::lang::units(crate::lang::Lang::Zh).unlisted) && !said.contains(crate::lang::units(crate::lang::Lang::En).unlisted), "victim: a seller confirming a refund of a coin the card does not know: {said}");
        let fee = |l| crate::house::shown::figure::by_seller(l, "0.05 USDC");
        assert!(said.contains(&fee(crate::lang::Lang::Zh)) || said.contains(&fee(crate::lang::Lang::En)), "victim: a seller told, on the card that moves the money, that the judge's fee comes out of the buyer's share while it is taken from the seller's own deposit: {said}");
    }
}
