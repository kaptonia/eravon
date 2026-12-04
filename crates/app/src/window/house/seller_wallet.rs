use super::*;
use crate::house::action::Action as Step;
use crate::house::i18n::Key;

impl Win {
    pub(super) fn seller_wallet_page(&mut self, ui: &mut egui::Ui) {
        let lang = crate::lang::lang();
        let t = |k: Key| crate::house::i18n::get(lang, k).0;
        let Some(w) = self.wallet_now() else {
            Self::home_skeleton(ui, 2);
            return;
        };
        let on_wallet = |s: Step| self.shell.key_busy(crate::task::Kind::Wallet, s);
        let (vault_busy, send_busy, former_busy) = (on_wallet(Step::WlVaultSetup), on_wallet(Step::WlSend), on_wallet(Step::WlFormerMove));
        let syncing = self.shell.house_in_flight(crate::task::Kind::Sync);
        let (mut set_vault, mut adjust): (bool, Option<(u64, String)>) = (false, None);
        let mut flip: Option<bool> = None;
        let (mut own_in, mut own_out): (bool, Option<(u64, Option<String>)>) = (false, None);
        let can_send = self.shell.write_why(crate::house::shell::Write::Chain).is_none();
        let own_on = w.vaults.iter().any(|(_, v)| v.as_ref().is_ok_and(|v| v.own && v.company.is_empty()));
        let names: Vec<(u64, String)> = self.shell.settings.chains.iter().map(|c| (c.chain_id, crate::house::coin::chain_name(c.chain_id, c.name.as_deref()))).collect();
        let chain_said = |c: u64| names.iter().find(|(x, _)| *x == c).map_or_else(|| crate::house::coin::chain_name(c, None), |(_, n)| n.clone());
        let many = w.purses.len() > 1;
        if w.vault.is_none() && w.vaults.is_empty() {
            Self::home_skeleton(ui, 1);
        }
        let solo = !w.vaults.iter().any(|(_, v)| v.as_ref().is_ok_and(|v| !v.company.is_empty()));
        if solo {
            if w.vaults.iter().any(|(_, v)| v.is_ok()) {
                flip = own_switch(ui, own_on, vault_busy);
            }
            let generation = self.shell.desk.rows_gen;
            let sums = w.vault_sums();
            if own_on {
                let flying = w.in_flight_sums();
                let sub = format!("{} · {}", t(Key::WlOwnVault), short(&w.me));
                let in_flight = t(Key::WlInFlight);
                own_in |= super::buyer_home::worth_card(ui, &sums, &t(Key::OrdersKvBond), &sub, &t(Key::WlVaultTotal), &chain_said, &t(Key::WlIn), Some((in_flight.as_str(), crate::house::coin::usd(&flying.total))));
            }
            let pressable = !send_busy && can_send;
            for (chain, _, _) in &sums.chains {
                let chain = *chain;
                let Some(vault) = w.vault_on(chain) else { continue };
                let title = chain_said(chain);
                match vault {
                    Err(e) if unread(&e.name) => card::section(ui, &title, "", |ui| card::card(ui, |ui| unread_block(ui, syncing, &eravon_ui::house::SKELETON_TWO))),
                    Err(e) => {
                        card::group_head(ui, &title, |_| ());
                        said_banner(ui, "seller_wallet-said-2", lang, &e.name, &e.detail);
                    }
                    Ok(v) if v.fund.is_empty() => {
                        card::group_head(ui, &title, |_| ());
                        card::form(ui, |ui, f| {
                            set_vault = f.act(ui, &t(Key::OrdersKvBond), "", key::Key::new(&t(Key::WlVaultSetKey), Role::Primary).enabled(!vault_busy)).clicked() || set_vault;
                        });
                    }
                    Ok(v) => {
                        let bound = v.rows.iter().find_map(|(_, st)| st.as_ref().ok().map(|s| s.bound));
                        let (bound_word, tone) = match (v.own, bound) {
                            (true, _) => (t(Key::WlOwnNoBind), eravon_ui::palette::Tone::Ok),
                            (false, Some(true)) => (t(Key::WlBoundSay), eravon_ui::palette::Tone::Ok),
                            (false, Some(false)) => (t(Key::GoodsRegNotHeld), eravon_ui::palette::Tone::Warn),
                            (false, None) => (String::new(), eravon_ui::palette::Tone::Grey),
                        };
                        let pills: Vec<(&str, eravon_ui::palette::Tone)> = if bound_word.is_empty() { Vec::new() } else { vec![(bound_word.as_str(), tone)] };
                        let sub = format!("{} {}", t(Key::WlVault), short(&v.fund));
                        if card::chain_head(ui, &title, &sub, &pills, |ui| !v.own && key::key(ui, &t(Key::ExChange), Role::Secondary, !vault_busy).clicked()) {
                            set_vault = true;
                        }
                        if v.rows.is_empty() {
                            card::form(ui, |ui, f| f.note(ui, &t(Key::WlVaultNoGoods)));
                        } else {
                            match vault_table(ui, &format!("wl-vault-{chain}"), generation, chain, v, pressable, !vault_busy) {
                                Some(VaultHit::Adjust(token)) => adjust = Some((chain, token)),
                                Some(VaultHit::Send(token)) => own_out = Some((chain, Some(token))),
                                None => {}
                            }
                        }
                        waiting_card(ui, chain, v);
                        for h in &v.hints {
                            if let eravon_goods::fund::Hint::LargeDeposit { deposit, amount } = h {
                                states::banner(ui, states::Banner::Warn, &crate::house::i18n::filln(Key::WlHintLargeDeposit, &[&deposit.to_dec(), &amount.to_dec()]), |_| {});
                            }
                        }
                    }
                }
                if let Some(p) = w.purse(chain) {
                    if let Ok(b) = &p.balances {
                        let in_table = |t: &str| own_on && vault.as_ref().is_ok_and(|v| v.rows.iter().any(|(x, _)| x.eq_ignore_ascii_case(t)));
                        let held: Vec<&eravon_wallet::balance::Coin> = b.coins.iter().filter(|c| c.have.as_ref().is_ok_and(|x| x != "0") && !in_table(&c.token)).collect();
                        if let Some(token) = seller_key_card(ui, chain, &b.native, &held, pressable) {
                            own_out = Some((chain, token));
                        }
                    }
                }
            }
        } else {
            self.company_vaults(ui, &w, &mut set_vault, &mut adjust, vault_busy, syncing);
        }
        if set_vault {
            self.shell.desk.vault_fund = Some(String::new());
        }
        if let Some(on) = flip {
            self.step(Step::WlFundOwn, &[("on", if on { "true" } else { "false" })]);
        }
        if let Some((chain, token)) = adjust {
            self.shell.desk.vault_adjust = Some((chain, token, String::new()));
            self.step(Step::WlVaultClose, &[]);
        }
        if self.shell.desk.sh.seller.pay.is_none() {
            self.shell.open_pay();
        }
        let (payout, payout_own, own_shown) = self.shell.desk.sh.seller.pay.as_ref().map(|p| (p.payout.clone(), p.payout_own, p.own_shown)).unwrap_or_default();
        let mut change = false;
        let mut own_flip: Option<bool> = None;
        card::section(ui, &t(Key::WlReceive), "", |ui| {
            let copied = card::form(ui, |ui, f| {
                let word = if payout.is_empty() { Key::PaySetPayout } else { Key::ExChange };
                let mut copied = None;
                let _ = f.line(ui, None, &t(Key::SetPayout), "", false, false, c(C::Ink), |ui| {
                    change = key::key(ui, &t(word), Role::Secondary, !payout_own).clicked();
                    if payout.is_empty() {
                        ui.label(egui::RichText::new(t(Key::SetNone)).font(Type::Note.font()).color(c(C::Ink3)));
                    } else {
                        copied = super::casepages::copy_mono(ui, &payout);
                    }
                });
                if own_shown {
                    f.key("wl-payout-own");
                    if f.switch(ui, &t(Key::WlPayoutOwn), "", payout_own, true) {
                        own_flip = Some(!payout_own);
                    }
                }
                copied
            });
            tell_copied(ui.ctx(), copied);
        });
        if change {
            self.shell.desk.pay_payout = Some((String::new(), String::new()));
        }
        if let Some(on) = own_flip {
            self.step(Step::SetPayout, &[("own", if on { "on" } else { "off" })]);
            if let Some(s) = self.shell.desk.sh.seller.pay.as_mut().and_then(|p| p.said.take()).filter(|s| s.tone == crate::house::seller::Tone::Bad) {
                self.shell.desk.sh.toast(crate::house::shell::Toast { tone: s.tone, head: s.detail.clone(), next: t(Key::SaidNext), detail: Some(s.name.clone()) });
            }
        }
        if !solo {
            self.company_trade_key(ui, &w, many, &chain_said, send_busy, can_send, &mut own_out);
        }
        self.formers_section(ui, &w, former_busy, can_send);
        if let Some((chain, token)) = own_out {
            self.shell.desk.wl_again.clear();
            self.open_send(chain, token.as_deref());
        }
        if own_in || self.shell.desk.wl_receive {
            self.shell.desk.wl_receive = true;
            self.receive_sheet(ui.ctx(), &w, Key::WlIn);
        }
        if w.sheet {
            self.wallet_sheet(ui.ctx(), &w, true);
        }
        self.payout_card(ui.ctx());
        self.vault_fund_card(ui.ctx(), vault_busy);
        self.vault_adjust_card(ui.ctx(), &w, vault_busy);
    }

    fn company_vaults(&mut self, ui: &mut egui::Ui, w: &crate::house::wallet::Wallet, set_vault: &mut bool, adjust: &mut Option<(u64, String)>, vault_busy: bool, syncing: bool) {
        let lang = crate::lang::lang();
        let t = |k: Key| crate::house::i18n::get(lang, k).0;
        let names: Vec<(u64, String)> = self.shell.settings.chains.iter().map(|c| (c.chain_id, crate::house::coin::chain_name(c.chain_id, c.name.as_deref()))).collect();
        let chain_said = |c: u64| names.iter().find(|(x, _)| *x == c).map_or_else(|| crate::house::coin::chain_name(c, None), |(_, n)| n.clone());
        let many = w.purses.len() > 1;
        for (chain, vault) in &w.vaults {
            let chain = *chain;
            if many {
                card::group_head(ui, &chain_said(chain), |_| ());
            }
            match vault {
                Err(e) if unread(&e.name) => card::card(ui, |ui| unread_block(ui, syncing, &eravon_ui::house::SKELETON_TWO)),
                Err(e) => said_banner(ui, "seller_wallet-said-2", lang, &e.name, &e.detail),
                Ok(v) if v.fund.is_empty() => {
                    card::form(ui, |ui, f| {
                        *set_vault = f.act(ui, &t(Key::OrdersKvBond), "", key::Key::new(&t(Key::WlVaultSetKey), Role::Primary).enabled(!vault_busy)).clicked() || *set_vault;
                    });
                }
                Ok(v) => {
                    if v.rows.is_empty() {
                        card::form(ui, |ui, f| {
                            let copied = f.info(ui, &t(Key::WlVault), card::Show::Short(&v.fund));
                            f.note(ui, &t(Key::WlVaultNoGoods));
                            tell_copied(ui.ctx(), copied);
                        });
                    }
                    for (token, st) in &v.rows {
                        match st {
                            Err(e) if unread(&e.name) => card::card(ui, |ui| unread_block(ui, syncing, &eravon_ui::house::SKELETON_TWO)),
                            Err(e) => said_banner(ui, "seller_wallet-said-3", lang, &e.name, &e.detail),
                            Ok(s) => {
                                let decimals = v.decimals.get(token).copied().flatten();
                                let tip = |raw: &eravon_terms::u256::U256| crate::house::coin::amount_tip(chain, lang, &raw.to_dec(), decimals, token);
                                let (stood, waiting) = v.stands(token, &s.available);
                                let (state, tint) = if !s.bound {
                                    (t(Key::GoodsRegNotHeld), card::Tint::Warn)
                                } else if s.allowance.is_zero() {
                                    (t(Key::WlNoAllowance), card::Tint::Warn)
                                } else if waiting > 0 && stood < waiting {
                                    (crate::house::i18n::filln(Key::WlStandsShort, &[&stood.to_string(), &waiting.to_string()]), card::Tint::Warn)
                                } else if waiting > 0 {
                                    (crate::house::i18n::filln(Key::WlStands, &[&stood.to_string()]), card::Tint::Ok)
                                } else {
                                    (t(Key::WlReady), card::Tint::Ok)
                                };
                                let title = format!("{} · {}", t(Key::OrdersKvBond), crate::house::coin::name(chain, lang, token));
                                let copied = card::form(ui, |ui, f| {
                                    f.summary(ui, Glyph::Vault, tint, &title, None, &state, |ui| {
                                        if key::show(ui, key::Key::new(&t(Key::WlAdjust), Role::Secondary).enabled(!vault_busy)).clicked() {
                                            *adjust = Some((chain, token.clone()));
                                        }
                                    });
                                    let three = [(t(Key::WlAvailable), tip(&s.available)), (t(Key::PlStepBalance), tip(&s.balance)), (t(Key::WlAllowance), tip(&s.allowance))];
                                    if decimals.is_some() {
                                        f.facts(ui, &three.iter().map(|(k, x)| (k.as_str(), card::Fact::Amount(x))).collect::<Vec<_>>());
                                    } else {
                                        for (k, x) in &three {
                                            super::info_amount(ui, f, k, x);
                                        }
                                    }
                                    let mut copied = None;
                                    let _ = f.line(ui, None, &t(Key::WlVault), "", false, false, c(C::Ink), |ui| {
                                        copied = super::casepages::copy_mono(ui, &s.fund);
                                    });
                                    f.info(ui, &t(Key::WlBinding), card::Show::Mark(if s.bound { Mark::Ok } else { Mark::Warn }, &t(if s.bound { Key::WlBoundSay } else { Key::GoodsRegNotHeld })));
                                    let each: Vec<(String, kv::Val)> = v
                                        .waiting
                                        .iter()
                                        .filter(|o| o.token.eq_ignore_ascii_case(token))
                                        .map(|o| (short(&o.id), match &o.deposit {
                                            Ok(d) => kv::Val::Amount(tip(d)),
                                            Err(e) => kv::Val::Text(said_line(&e.name, &crate::house::refusal::line(lang, &e.name, &e.detail))),
                                        }))
                                        .collect();
                                    if !each.is_empty() {
                                        let refs: Vec<(&str, kv::Val)> = each.iter().map(|(k, x)| (k.as_str(), x.clone())).collect();
                                        let (detail, widest) = detail_rows_of(ui, &refs);
                                        copied = f.details(ui, &format!("wallet-waiting-{chain}-{token}"), &t(Key::WlWaiting), &detail, widest).or(copied);
                                    }
                                    copied
                                });
                                tell_copied(ui.ctx(), copied);
                            }
                        }
                    }
                    for h in &v.hints {
                        if let eravon_goods::fund::Hint::LargeDeposit { deposit, amount } = h {
                            states::banner(ui, states::Banner::Warn, &crate::house::i18n::filln(Key::WlHintLargeDeposit, &[&deposit.to_dec(), &amount.to_dec()]), |_| {});
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn company_trade_key(&mut self, ui: &mut egui::Ui, w: &crate::house::wallet::Wallet, many: bool, chain_said: &dyn Fn(u64) -> String, send_busy: bool, can_send: bool, own_out: &mut Option<(u64, Option<String>)>) {
        let lang = crate::lang::lang();
        let t = |k: Key| crate::house::i18n::get(lang, k).0;
        card::section(ui, &t(Key::WlTradeKey), "", |ui| {
            let copied = card::form(ui, |ui, f| {
                let shown = f.info(ui, &t(Key::WlTradeKey), card::Show::Short(&w.me));
                for p in &w.purses {
                    let native = crate::house::coin::native_name(p.chain, lang);
                    let name = if many { format!("{native} · {}", chain_said(p.chain)) } else { native };
                    match &p.balances {
                        Ok(b) => match &b.native {
                            Ok(x) => super::info_amount(ui, f, &name, &crate::house::coin::native_tip(p.chain, lang, x)),
                            Err(_) => {
                                f.info(ui, &name, card::Show::Text(&t(Key::SyncNever)));
                            }
                        },
                        Err(_) => {
                            f.info(ui, &name, card::Show::Text(&t(Key::SyncNever)));
                        }
                    }
                    if let Ok(b) = &p.balances {
                        for held in b.coins.iter().filter(|c| c.have.as_ref().is_ok_and(|x| x != "0")) {
                            let coin = crate::house::coin::name(p.chain, lang, &held.token);
                            let label = if many { format!("{coin} · {}", chain_said(p.chain)) } else { coin };
                            let a = crate::house::coin::figure_tip(lang, held.have.as_deref().unwrap_or("0"), held.decimals);
                            let (_, out) = f.line(ui, None, &label, "", false, false, c(C::Ink), |ui| {
                                let out = key::key(ui, &t(Key::WlSend), Role::Secondary, !send_busy && can_send).clicked();
                                let r = ui.label(egui::RichText::new(&a.shown).font(Type::Body.font()).color(c(C::Ink)));
                                let _ = eravon_ui::layer::amount_tip(r, &a);
                                out
                            });
                            if out {
                                *own_out = Some((p.chain, Some(held.token.clone())));
                            }
                        }
                    }
                }
                shown
            });
            tell_copied(ui.ctx(), copied);
        });
    }

    fn vault_fund_card(&mut self, ctx: &egui::Context, busy: bool) {
        let Some(mut a) = self.shell.desk.vault_fund.take() else { return };
        let t = |k: Key| crate::house::i18n::get(crate::lang::lang(), k).0;
        let (_, save, cancel) = Self::sheet_with(ctx, "wl-fund", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(Key::WlVaultSetKey), "");
            field(ui, &t(Key::WlVaultAddr), None, |ui| {
                let _ = input::field(ui, &mut a, "0x…", ui.available_width(), input::Look { mono: true, ..input::Look::default() });
            });
            Self::sheet_keys(keys, &t(Key::CfBack), Some((&t(Key::ReadNetSave), Role::Primary, !busy && !a.trim().is_empty())));
        });
        if cancel {
            return;
        }
        if save {
            self.step(Step::WlFund, &[("v", a.trim())]);
            return;
        }
        self.shell.desk.vault_fund = Some(a);
    }

    fn vault_adjust_card(&mut self, ctx: &egui::Context, w: &crate::house::wallet::Wallet, busy: bool) {
        let Some((chain, token, mut amount)) = self.shell.desk.vault_adjust.take() else { return };
        let lang = crate::lang::lang();
        let t = |k: Key| crate::house::i18n::get(lang, k).0;
        let set = w.vault_set.as_ref().filter(|s| s.chain == chain && s.token.eq_ignore_ascii_case(&token) && s.amount == amount.trim()).cloned();
        let mut open_uri: Option<String> = None;
        let fund = w.vault_on(chain).and_then(|v| v.as_ref().ok()).map(|v| v.fund.clone()).unwrap_or_default();
        let own = w.vault_on(chain).and_then(|v| v.as_ref().ok()).is_some_and(|v| v.own && v.company.is_empty());
        let (hit, back) = {
            let (_, hit, back) = Self::sheet_pick(ctx, "wl-vault", eravon_ui::metrics::MODAL_WIDE_W, |ui, keys| {
                Self::sheet_head(ui, &t(Key::WlAdjust), "");
                let coin = crate::house::coin::name(chain, lang, &token);
                let (vault, tokens, allowance) = (t(Key::WlVault), t(Key::SetSecTokens), t(Key::WlAllowance));
                let key_w = kv::key_width([&vault, &tokens, &allowance].iter().map(|k| ui.painter().layout_no_wrap(k.to_string(), Type::Body.font(), ui.visuals().text_color()).size().x).fold(0.0, f32::max));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = eravon_ui::tokens::KV_ROW_GAP;
                    for (k, v) in [(&vault, kv::Val::Mono(short(&fund))), (&tokens, kv::Val::Text(coin.clone()))] {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = eravon_ui::tokens::KV_COL_GAP;
                            kv_label(ui, k, key_w);
                            kv::value(ui, &v);
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.set_min_height(eravon_ui::tokens::INPUT_H);
                        ui.spacing_mut().item_spacing.x = eravon_ui::tokens::KV_COL_GAP;
                        kv_label(ui, &allowance, key_w);
                        let unit = crate::house::i18n::filln(Key::WlUnit, &[&coin]);
                        let unit_w = ui.painter().layout_no_wrap(unit.clone(), Type::Body.font(), ui.visuals().text_color()).size().x.ceil();
                        let w = (ui.available_width() - unit_w - eravon_ui::tokens::S2).max(0.0);
                        ui.spacing_mut().item_spacing.x = eravon_ui::tokens::S2;
                        let _ = input::line_w(ui, &mut amount, "0", w);
                        paint::text(ui, &unit, Type::Body, c(C::Ink2));
                    });
                });
                match &set {
                    Some(s) => match &s.calls {
                        Err(e) => said_hint(ui, "seller_wallet-said-1", lang, &e.name, &e.detail, true),
                        Ok(crate::house::wallet::Setup::Proposals(ps)) => {
                            for (path, face) in ps {
                                card::card(ui, |ui| {
                                    kv::kv(ui, &[(t(Key::GoodsProposalAt).as_str(), kv::Val::Mono(path.clone()))]);
                                    for line in face {
                                        states::hint(ui, line);
                                    }
                                });
                            }
                        }
                        Ok(crate::house::wallet::Setup::Sent(_)) => {}
                        Ok(crate::house::wallet::Setup::Calls(calls)) if calls.is_empty() => states::okline(ui, eravon_ui::mark::Mark::Ok, &t(Key::WlVaultNothing)),
                        Ok(crate::house::wallet::Setup::Calls(calls)) => {
                            for (i, call) in calls.iter().enumerate() {
                                let uri = crate::house::seam::wallet_uri(chain, &call.to, &call.data, "0");
                                card::card(ui, |ui| {
                                    paint::text(ui, &crate::house::i18n::filln(Key::WlVaultCall, &[&(i + 1).to_string()]), Type::Strong, c(C::Ink));
                                    qr_plate(ui, &uri);
                                    eravon_ui::fold::fold(ui, &format!("wl-vault-call-{i}"), &t(Key::ToastDetail), |ui| {
                                        kv::kv(ui, &[("to", kv::Val::Mono(call.to.clone())), ("data", kv::Val::Mono(call.hex()))]);
                                    });
                                    if card_keys(ui, |ui| key::key(ui, &t(Key::WlOpenVault), Role::Secondary, true).clicked()) {
                                        open_uri = Some(uri.clone());
                                    }
                                });
                            }
                        }
                    },
                    None => {}
                }
                let formed = set.as_ref().is_some_and(|s| s.calls.as_ref().is_ok_and(|c| match c { crate::house::wallet::Setup::Calls(c) => !c.is_empty(), crate::house::wallet::Setup::Proposals(p) => !p.is_empty(), crate::house::wallet::Setup::Sent(_) => false }));
                if own {
                    Self::sheet_keys_n(keys, &t(Key::CfBack), &[(&t(Key::WlAdjust), Role::Commit, !busy && !amount.trim().is_empty())]);
                } else if formed {
                    Self::sheet_keys_n(keys, &t(Key::CfBack), &[(&t(Key::WlVaultReread), Role::Primary, !busy)]);
                } else {
                    Self::sheet_keys_n(keys, &t(Key::CfBack), &[(&t(Key::WlAdjust), Role::Primary, !busy && !amount.trim().is_empty())]);
                }
            });
            (hit, back)
        };
        if let Some(u) = open_uri {
            if let Err(e) = crate::house::platform::open_url(&u) {
                self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Bad, head: e, next: String::new(), detail: Some("E_APP_BROWSER".into()) });
            }
        }
        if back {
            self.step(Step::WlVaultClose, &[]);
            return;
        }
        let formed = set.as_ref().is_some_and(|s| s.calls.as_ref().is_ok_and(|c| match c { crate::house::wallet::Setup::Calls(c) => !c.is_empty(), crate::house::wallet::Setup::Proposals(p) => !p.is_empty(), crate::house::wallet::Setup::Sent(_) => false }));
        if hit == Some(0) {
            if formed && !own {
                self.step(Step::WlVaultClose, &[]);
                self.step(Step::WlReload, &[]);
                return;
            }
            self.step(Step::WlVaultSetup, &[("token", &token), ("amount", amount.trim()), ("chain", &chain.to_string())]);
        }
        self.shell.desk.vault_adjust = Some((chain, token, amount));
    }
}

fn kv_label(ui: &mut egui::Ui, k: &str, w: f32) {
    ui.allocate_ui_with_layout(egui::vec2(w, Type::Body.line()), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_min_width(w);
        ui.set_max_width(w);
        ui.add(egui::Label::new(egui::RichText::new(k).font(Type::Body.font()).color(c(C::Ink2)).line_height(Some(Type::Body.line()))).wrap());
    });
}

fn own_switch(ui: &mut egui::Ui, own: bool, busy: bool) -> Option<bool> {
    let lang = crate::lang::lang();
    let t = |k: Key| crate::house::i18n::get(lang, k).0;
    let mut flip = None;
    card::form(ui, |ui, f| {
        f.keep(ui);
        f.key("wl-own-switch");
        if f.switch(ui, &t(Key::WlOwnSwitch), "", own, !busy) {
            flip = Some(!own);
        }
    });
    flip
}

fn waiting_card(ui: &mut egui::Ui, chain: u64, v: &crate::house::wallet::Vault) {
    let lang = crate::lang::lang();
    let t = |k: Key| crate::house::i18n::get(lang, k).0;
    let rows: Vec<(&String, &eravon_goods::fund::State)> = v.rows.iter().filter_map(|(token, st)| st.as_ref().ok().map(|s| (token, s))).filter(|(token, _)| v.waiting.iter().any(|o| o.token.eq_ignore_ascii_case(token))).collect();
    if rows.is_empty() {
        return;
    }
    let copied = card::form(ui, |ui, f| {
        let mut copied = None;
        for (token, s) in rows {
            let decimals = v.decimals.get(token).copied().flatten();
            let (stood, waiting) = v.stands(token, &s.available);
            let (mark, said) = if stood < waiting { (Mark::Warn, crate::house::i18n::filln(Key::WlStandsShort, &[&stood.to_string(), &waiting.to_string()])) } else { (Mark::Ok, crate::house::i18n::filln(Key::WlStands, &[&stood.to_string()])) };
            let coin = crate::house::coin::name(chain, lang, token);
            f.info(ui, &coin, card::Show::Mark(mark, &said));
            let each: Vec<(String, kv::Val)> = v
                .waiting
                .iter()
                .filter(|o| o.token.eq_ignore_ascii_case(token))
                .map(|o| (short(&o.id), match &o.deposit {
                    Ok(d) => kv::Val::Amount(crate::house::coin::amount_tip(chain, lang, &d.to_dec(), decimals, token)),
                    Err(e) => kv::Val::Text(said_line(&e.name, &crate::house::refusal::line(lang, &e.name, &e.detail))),
                }))
                .collect();
            let refs: Vec<(&str, kv::Val)> = each.iter().map(|(k, x)| (k.as_str(), x.clone())).collect();
            let (detail, widest) = detail_rows_of(ui, &refs);
            copied = f.details(ui, &format!("wallet-waiting-{chain}-{token}"), &t(Key::WlWaiting), &detail, widest).or(copied);
        }
        copied
    });
    tell_copied(ui.ctx(), copied);
}

enum VaultHit {
    Adjust(String),
    Send(String),
}

fn vault_table(ui: &mut egui::Ui, id: &str, generation: u64, chain: u64, v: &crate::house::wallet::Vault, pressable: bool, adjustable: bool) -> Option<VaultHit> {
    let lang = crate::lang::lang();
    let t = |k: Key| crate::house::i18n::get(lang, k).0;
    let own = v.own && v.company.is_empty();
    let flying = |token: &str| -> Option<String> {
        match &v.in_flight {
            Some(Ok(rows)) => Some(rows.iter().find(|(t, _)| t.eq_ignore_ascii_case(token)).map(|(_, a)| a.to_dec()).unwrap_or_else(|| "0".to_string())),
            _ => None,
        }
    };
    let mut heads = vec![t(Key::SetSecTokens), t(Key::WlAvailable)];
    if own {
        heads.push(t(Key::WlInFlight));
    }
    heads.extend([t(Key::PlStepBalance), t(Key::WlAllowance)]);
    let auto = |min: f32| table::Col::Auto { min, max: f32::MAX };
    let mut cols: Vec<table::Column> = vec![table::col(&heads[0], eravon_ui::house::REST)];
    cols.extend(heads[1..].iter().map(|h| table::col_r(h, auto(eravon_ui::house::COL_NARROW))));
    let adjust_at = cols.len();
    cols.push(table::col_r("", auto(eravon_ui::house::COL_NARROW)));
    let send_at = cols.len();
    if own {
        cols.push(table::col_r("", auto(eravon_ui::house::COL_NARROW)));
    }
    let (adjust_word, send_word) = (t(Key::WlAdjust), t(Key::WlSend));
    let make = |i: usize| {
        let (token, st) = &v.rows[i];
        let decimals = v.decimals.get(token).copied().flatten();
        let tip = |raw: &str| table::Cell::Amount(crate::house::coin::figure_tip(lang, raw, decimals));
        let mut cells = vec![table::Cell::Text(crate::house::coin::name(chain, lang, token))];
        match st {
            Ok(s) => {
                cells.push(tip(&s.available.to_dec()));
                if own {
                    cells.push(match flying(token) {
                        Some(x) => tip(&x),
                        None => table::Cell::Empty,
                    });
                }
                cells.push(tip(&s.balance.to_dec()));
                cells.push(tip(&s.allowance.to_dec()));
                cells.push(if adjustable { table::Cell::Key(adjust_word.clone()) } else { table::Cell::Empty });
                if own {
                    cells.push(if pressable && !s.balance.is_zero() { table::Cell::Key(send_word.clone()) } else { table::Cell::Empty });
                }
            }
            Err(e) => {
                cells.push(table::Cell::Note(crate::house::refusal::line(lang, &e.name, &e.detail)));
                while cells.len() < cols.len() {
                    cells.push(table::Cell::Empty);
                }
            }
        }
        table::Row { cells, click: false, gone: false, on: false }
    };
    let hit = table::table_with(ui, id, table::Spec::new(&cols, generation).head(true), v.rows.len(), make);
    match hit.key {
        Some((i, ci)) if ci == adjust_at => Some(VaultHit::Adjust(v.rows[i].0.clone())),
        Some((i, ci)) if ci == send_at && own => Some(VaultHit::Send(v.rows[i].0.clone())),
        _ => None,
    }
}

fn seller_key_card(ui: &mut egui::Ui, chain: u64, native: &Result<String, eravon_wallet::fault::Fault>, held: &[&eravon_wallet::balance::Coin], pressable: bool) -> Option<Option<String>> {
    let lang = crate::lang::lang();
    let t = |k: Key| crate::house::i18n::get(lang, k).0;
    let mut hit = None;
    card::form(ui, |ui, f| {
        let name = crate::house::coin::native_name(chain, lang);
        let send = t(Key::WlSend);
        let mut row = |f: &mut card::Form, ui: &mut egui::Ui, title: &str, raw: &str, a: eravon_ui::layer::Amount, token: Option<String>| {
            let shown = a.shown.clone();
            let (_, out) = f.line(ui, None, title, "", false, false, c(C::Ink), |ui| {
                let out = key::key(ui, &send, Role::Secondary, pressable && raw != "0").clicked();
                let r = ui.label(egui::RichText::new(&shown).font(Type::Mono.font()).color(c(C::Ink)));
                let _ = eravon_ui::layer::amount_tip(r, &a);
                out
            });
            if out {
                hit = Some(token);
            }
        };
        match native {
            Ok(wei) => {
                let whole = crate::house::coin::native_tip(chain, lang, wei);
                let figure = crate::house::coin::figure_tip(lang, wei, Some(u64::from(eravon_literals::constants::NATIVE_DECIMALS)));
                row(f, ui, &name, wei, eravon_ui::layer::Amount::new(figure.shown, whole.whole), None);
            }
            Err(e) => {
                let _ = f.info(ui, &name, card::Show::Mark(Mark::Warn, &crate::house::refusal::line(lang, &e.token, &e.detail)));
            }
        }
        for coin in held {
            let raw = coin.have.as_deref().unwrap_or("0");
            let a = crate::house::coin::amount_tip(chain, lang, raw, coin.decimals, &coin.token);
            let figure = crate::house::coin::figure_tip(lang, raw, coin.decimals);
            row(f, ui, &crate::house::coin::name(chain, lang, &coin.token), raw, eravon_ui::layer::Amount::new(figure.shown, a.whole), Some(coin.token.clone()));
        }
    });
    hit
}
