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
        let mut withdraw: Option<(u64, String, String)> = None;
        let mut adjust_former: Option<(u64, String, String)> = None;
        let mut flip: Option<bool> = None;
        let (mut own_in, mut own_out): (bool, Option<(u64, Option<String>)>) = (false, None);
        let open: Vec<u64> = self.shell.chains_open(&w.chains());
        if self.shell.desk.sh.seller.pay.as_ref().is_none_or(|p| !p.held_for(&self.shell.desk.addr)) {
            self.shell.open_pay();
        }
        let (own_on, payout_on) = self.shell.desk.sh.seller.pay.as_ref().map_or((false, false), |p| (p.ways.as_ref().is_ok_and(|x| x.own), p.payout_own));
        let names: Vec<(u64, String)> = self.shell.settings.chains.iter().map(|c| (c.chain_id, crate::house::coin::chain_name(c.chain_id, c.name.as_deref()))).collect();
        let chain_said = |c: u64| names.iter().find(|(x, _)| *x == c).map_or_else(|| crate::house::coin::chain_name(c, None), |(_, n)| n.clone());
        let many = w.purses.len() > 1;
        if w.vault.is_none() && w.vaults.is_empty() {
            Self::home_skeleton(ui, 1);
        }
        let solo = !w.vaults.iter().any(|(_, v)| v.as_ref().is_ok_and(|v| !v.company.is_empty()));
        if solo {
            let generation = self.shell.desk.rows_gen;
            let sums = w.vault_sums();
            let held = w.sums();
            let unpriced = |n: usize| (n > 0).then(|| crate::house::i18n::filln(Key::WlUnpricedN, &[&n.to_string()]));
            let total = |key: bool| Money {
                title: t(Key::WlAvailTotal),
                sub: format!("{} · {}", t(Key::WlCurrent), short(&w.me)),
                key: key.then(|| t(Key::WlIn)),
                figure: crate::house::coin::usd(&held.total),
                small: held.top.iter().filter_map(|c| held.chains.iter().find(|x| x.0 == *c).and_then(|x| x.1.as_ref()).map(|u| (chain_said(*c), crate::house::coin::usd(u)))).collect(),
                note: unpriced(held.unpriced),
            };
            let flying = |key: bool| Money {
                title: t(Key::WlInFlight),
                sub: format!("{} · {}", t(Key::WlOwnVault), short(&w.me)),
                key: key.then(|| t(Key::WlIn)),
                figure: crate::house::coin::usd(&w.in_flight_sums().total),
                small: vec![(t(Key::WlAvailable), crate::house::coin::usd(&sums.total))],
                note: unpriced(sums.unpriced),
            };
            match top_cards(own_on, payout_on) {
                TopCards::Both => {
                    let (l, r) = (total(true), flying(false));
                    let lines = l.lines().max(r.lines());
                    let (a, b) = halves(ui, |ui| money_card(ui, &l, lines), |ui| money_card(ui, &r, lines));
                    own_in |= a || b;
                }
                TopCards::Deposit => {
                    let m = flying(true);
                    own_in |= money_card(ui, &m, m.lines());
                }
                TopCards::Total => {
                    let m = total(true);
                    own_in |= money_card(ui, &m, m.lines());
                }
                TopCards::None => {}
            }
            self.swap_flows(ui);
            for (chain, _, _) in &sums.chains {
                let chain = *chain;
                let pressable = !send_busy && open.contains(&chain);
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
                        let (bound_word, tone) = match (v.own, v.bound) {
                            (true, _) => (t(Key::WlOwnNoBind), eravon_ui::palette::Tone::Ok),
                            (false, Some(true)) => (t(Key::WlBoundSay), eravon_ui::palette::Tone::Ok),
                            (false, Some(false)) => (t(Key::GoodsRegNotHeld), eravon_ui::palette::Tone::Warn),
                            (false, None) => (String::new(), eravon_ui::palette::Tone::Grey),
                        };
                        let pills: Vec<(&str, eravon_ui::palette::Tone)> = if bound_word.is_empty() { Vec::new() } else { vec![(bound_word.as_str(), tone)] };
                        let sub = format!("{} {}", t(Key::WlVault), short(&v.fund));
                        let (change, register) = card::chain_head(ui, &title, &sub, &pills, |ui| {
                            let change = !v.own && key::key(ui, &t(Key::ExChange), Role::Secondary, !vault_busy).clicked();
                            (change, v.bound == Some(false) && key::key(ui, &t(Key::WlRegister), Role::Primary, !vault_busy).clicked())
                        });
                        set_vault |= change;
                        if register {
                            adjust = Some((chain, String::new()));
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
                        match former_card(ui, chain, v, pressable && !vault_busy) {
                            Some(FormerHit::Revoke(token, logic)) => withdraw = Some((chain, token, logic)),
                            Some(FormerHit::Adjust(token, logic)) => adjust_former = Some((chain, token, logic)),
                            None => {}
                        }
                        vault_hints(ui, v);
                    }
                }
                if let Some(p) = w.purse(chain) {
                    if let Ok(b) = &p.balances {
                        let in_table = |t: &str| own_on && vault.as_ref().is_ok_and(|v| v.rows.iter().any(|(x, _)| x.eq_ignore_ascii_case(t)));
                        let held: Vec<&eravon_wallet::balance::Coin> = b.coins.iter().filter(|c| c.have.as_ref().is_ok_and(|x| x != "0") && !in_table(&c.token)).collect();
                        if let Some(token) = seller_key_card(ui, chain, &b.native, &held, p.stale(&self.shell, lang), pressable) {
                            own_out = Some((chain, token));
                        }
                    }
                }
            }
        } else {
            self.swap_flows(ui);
            self.company_vaults(ui, &w, &mut set_vault, &mut adjust, vault_busy, syncing);
        }
        if set_vault {
            self.shell.desk.relist_n = self.renewed_n();
            self.shell.desk.vault_fund = Some(String::new());
        }
        if let Some((chain, token, logic)) = withdraw {
            self.step(Step::WlVaultClose, &[]);
            self.vault_revoke(&w, chain, token, logic);
        }
        if let Some((chain, token, logic)) = adjust_former {
            self.shell.desk.vault_adjust = Some(crate::house::wallet::VaultAsk { chain, token, former: logic, ..Default::default() });
            self.step(Step::WlVaultClose, &[]);
        }
        if let Some((chain, token)) = adjust {
            let bind = token.is_empty();
            self.shell.desk.vault_adjust = Some(crate::house::wallet::VaultAsk { chain, token, ..Default::default() });
            self.step(Step::WlVaultClose, &[]);
            if bind {
                self.step(Step::WlVaultSetup, &[("token", ""), ("chain", &chain.to_string())]);
            }
        }
        let (payout, payout_own, own_shown) = self.shell.desk.sh.seller.pay.as_ref().map(|p| (p.payout.clone(), p.payout_own, p.own_shown)).unwrap_or_default();
        let mut change = false;
        let mut own_flip: Option<bool> = None;
        card::section(ui, &t(Key::WlDepositReceive), "", |ui| {
            let copied = card::form(ui, |ui, f| {
                let mut copied = None;
                if solo {
                    f.key("wl-own-switch");
                    if f.switch(ui, &t(Key::WlOwnSwitch), "", own_on, !vault_busy) {
                        flip = Some(!own_on);
                    }
                }
                if own_shown {
                    f.key("wl-payout-own");
                    if f.switch(ui, &t(Key::WlPayoutOwn), "", payout_own, true) {
                        own_flip = Some(!payout_own);
                    }
                }
                if crate::house::seller::payout_row_shown(own_shown, payout_own) {
                    let word = if payout.is_empty() { Key::PaySetPayout } else { Key::ExChange };
                    let _ = f.line(ui, None, &t(Key::SetPayout), "", false, false, c(C::Ink), |ui| {
                        change = key::key(ui, &t(word), Role::Secondary, true).clicked();
                        if payout.is_empty() {
                            ui.label(egui::RichText::new(t(Key::SetNone)).font(Type::Note.font()).color(c(C::Ink3)));
                        } else {
                            copied = super::casepages::copy_mono(ui, &payout);
                        }
                    });
                }
                copied
            });
            tell_copied(ui.ctx(), copied);
        });
        if let Some(on) = flip {
            let act = crate::house::act::Act::with(Step::WlFundOwn, &[("on", if on { "true" } else { "false" })]);
            if !crate::house::exec::wallet::relist_first(&mut self.shell, Key::WlOwnSwitch, act.clone()) {
                self.setting_go(&act);
            }
        }
        if change {
            self.shell.desk.relist_n = self.renewed_n();
            self.shell.desk.pay_payout = Some((String::new(), String::new()));
        }
        if let Some(on) = own_flip {
            let act = crate::house::act::Act::with(Step::SetPayout, &[("own", if on { "on" } else { "off" })]);
            if !crate::house::exec::wallet::relist_first(&mut self.shell, Key::WlPayoutOwn, act.clone()) {
                self.setting_go(&act);
            }
        }
        if !solo {
            self.company_trade_key(ui, &w, many, &chain_said, send_busy, &open, &mut own_out);
        }
        self.formers_section(ui, &w, former_busy, &open);
        self.txs_card(ui, &w, syncing);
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
        self.open_sheet(ui.ctx());
        self.payout_card(ui.ctx());
        self.vault_fund_card(ui.ctx(), vault_busy);
        self.vault_adjust_card(ui.ctx(), &w, vault_busy);
        self.relist_ahead_card(ui.ctx(), &w);
    }

    fn renewed_n(&self) -> usize {
        eravon_cli::deskops::relist::renewed_by_itself(&self.shell.desk.data, &self.shell.desk.addr).len()
    }

    fn setting_go(&mut self, a: &crate::house::act::Act) {
        let args: Vec<(&str, &str)> = a.args.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        self.step(a.step, &args);
        if a.step != Step::SetPayout {
            return;
        }
        if let Some(s) = self.shell.desk.sh.seller.pay.as_mut().and_then(|p| p.said.take()).filter(|s| s.tone == crate::house::seller::Tone::Bad) {
            self.shell.desk.sh.toast(crate::house::shell::Toast { tone: s.tone, head: s.detail.clone(), next: crate::house::i18n::t(Key::SaidNext), detail: Some(s.name.clone()) });
        }
    }

    fn relist_ahead_card(&mut self, ctx: &egui::Context, w: &crate::house::wallet::Wallet) {
        let Some(a) = self.shell.desk.relist_ahead.clone() else { return };
        let lang = crate::lang::lang();
        let t = |k: Key| crate::house::i18n::get(lang, k).0;
        let gas = w.relist_gas.as_ref().filter(|(moved, _)| *moved == a.moved).map(|(_, g)| g.clone());
        let (_, go, back) = Self::sheet_with(ctx, "relist-ahead", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(a.title), "");
            states::hint(ui, &crate::house::i18n::filln(Key::RelistAheadN, &[&a.moved.len().to_string()]));
            match &gas {
                Some(g) => super::relist::gas_form(ui, lang, g, false, &mut |_, _| ()),
                None => eravon_ui::states::skeleton_lines(ui, &eravon_ui::house::SKELETON_TWO),
            }
            Self::sheet_keys(keys, &t(Key::CfBack), Some((&t(Key::RelistAheadGo), Role::Commit, gas.is_some())));
        });
        if go || back {
            self.shell.desk.relist_ahead = None;
        }
        if go {
            self.setting_go(&a.act);
        }
    }

    pub(super) fn relist_note(&self, ui: &mut egui::Ui) {
        let n = self.shell.desk.relist_n;
        if n > 0 {
            states::hint(ui, &crate::house::i18n::filln(Key::RelistAheadN, &[&n.to_string()]));
        }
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
                    if v.bound == Some(false) {
                        card::form(ui, |ui, f| {
                            if f.act(ui, &t(Key::WlVault), &t(Key::GoodsRegNotHeld), key::Key::new(&t(Key::WlRegister), Role::Primary).enabled(!vault_busy)).clicked() {
                                *adjust = Some((chain, String::new()));
                            }
                        });
                    }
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
                                let stands = v.stands(token, &s.balance, &s.allowance);
                                let (state, tint) = if !s.bound {
                                    (t(Key::GoodsRegNotHeld), card::Tint::Warn)
                                } else if s.allowance.is_zero() {
                                    (t(Key::WlNoAllowance), card::Tint::Warn)
                                } else if stands.waiting > 0 {
                                    (stands.said(lang), if stands.all() { card::Tint::Ok } else { card::Tint::Warn })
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
                    vault_hints(ui, v);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn company_trade_key(&mut self, ui: &mut egui::Ui, w: &crate::house::wallet::Wallet, many: bool, chain_said: &dyn Fn(u64) -> String, send_busy: bool, open: &[u64], own_out: &mut Option<(u64, Option<String>)>) {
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
                                let out = key::key(ui, &t(Key::WlSend), Role::Secondary, !send_busy && open.contains(&p.chain)).clicked();
                                let r = ui.label(egui::RichText::new(&a.shown).font(Type::Body.font()).color(c(C::Ink)));
                                let _ = eravon_ui::layer::amount_tip(r, &a);
                                out
                            });
                            if out {
                                *own_out = Some((p.chain, Some(held.token.clone())));
                            }
                        }
                    }
                    if let Some((said, when)) = p.stale(&self.shell, lang) {
                        f.info(ui, &if many { format!("{said} · {}", chain_said(p.chain)) } else { said }, card::Show::Mark(Mark::Warn, &when));
                    }
                }
                shown
            });
            tell_copied(ui.ctx(), copied);
        });
    }

    fn vault_fund_card(&mut self, ctx: &egui::Context, busy: bool) {
        let Some(mut a) = self.shell.desk.vault_fund.take() else { return };
        let me = &*self;
        let t = |k: Key| crate::house::i18n::get(crate::lang::lang(), k).0;
        let (_, save, cancel) = Self::sheet_with(ctx, "wl-fund", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(Key::WlVaultSetKey), "");
            field(ui, &t(Key::WlVaultAddr), None, |ui| {
                let _ = input::field(ui, &mut a, "0x…", ui.available_width(), input::Look { mono: true, ..input::Look::default() });
            });
            me.relist_note(ui);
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

    pub(in crate::window) fn vault_revoke(&mut self, w: &crate::house::wallet::Wallet, chain: u64, token: String, former: String) {
        let own = w.vault_on(chain).and_then(|v| v.as_ref().ok()).is_some_and(|v| v.own);
        self.step(Step::WlVaultSetup, &[("token", &token), ("amount", "0"), ("former", &former), ("chain", &chain.to_string())]);
        if !own {
            self.shell.desk.vault_adjust = Some(crate::house::wallet::VaultAsk { chain, token, amount: "0".into(), former, revoke: true });
        }
    }

    fn vault_adjust_card(&mut self, ctx: &egui::Context, w: &crate::house::wallet::Wallet, busy: bool) {
        let Some(crate::house::wallet::VaultAsk { chain, token, mut amount, former, revoke }) = self.shell.desk.vault_adjust.take() else { return };
        let lang = crate::lang::lang();
        let t = |k: Key| crate::house::i18n::get(lang, k).0;
        let bind = token.is_empty();
        let on_chain = crate::house::coin::chain_name(chain, self.shell.settings.chains.iter().find(|c| c.chain_id == chain).and_then(|c| c.name.as_deref()));
        let set = w.vault_set.as_ref().filter(|s| s.chain == chain && s.token.eq_ignore_ascii_case(&token) && s.amount == amount.trim() && s.former.eq_ignore_ascii_case(&former)).cloned();
        let mut open_uri: Option<String> = None;
        let fund = w.vault_on(chain).and_then(|v| v.as_ref().ok()).map(|v| v.fund.clone()).unwrap_or_default();
        let own = w.vault_on(chain).and_then(|v| v.as_ref().ok()).is_some_and(|v| v.own && v.company.is_empty());
        let (hit, back) = {
            let (_, hit, back) = Self::sheet_pick(ctx, "wl-vault", eravon_ui::metrics::MODAL_WIDE_W, |ui, keys| {
                Self::sheet_head(ui, &t(if bind { Key::WlRegister } else if revoke { Key::WlRevoke } else { Key::WlAdjust }), "");
                let coin = crate::house::coin::name(chain, lang, &token);
                let (on, vault, tokens, allowance, past) = (t(Key::SetChain), t(Key::WlVault), t(Key::SetSecTokens), t(Key::WlAllowance), t(Key::OrdersPastPill));
                let key_w = kv::key_width([&on, &vault, &tokens, &allowance, &past].iter().map(|k| ui.painter().layout_no_wrap(k.to_string(), Type::Body.font(), ui.visuals().text_color()).size().x).fold(0.0, f32::max));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = eravon_ui::tokens::KV_ROW_GAP;
                    for (k, v) in [(&on, kv::Val::Text(on_chain.clone())), (&vault, kv::Val::Mono(short(&fund))), (&tokens, kv::Val::Text(coin.clone()))].into_iter().take(if bind { 2 } else { 3 }) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = eravon_ui::tokens::KV_COL_GAP;
                            kv_label(ui, k, key_w);
                            kv::value(ui, &v);
                        });
                    }
                    if bind || revoke {
                        return;
                    }
                    if !former.is_empty() {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = eravon_ui::tokens::KV_COL_GAP;
                            kv_label(ui, &past, key_w);
                            kv::value(ui, &kv::Val::Mono(short(&former)));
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
                } else if formed || bind {
                    Self::sheet_keys_n(keys, &t(if revoke { super::foot::leave_key() } else { Key::CfBack }), &[(&t(Key::WlVaultReread), Role::Primary, !busy && formed)]);
                } else {
                    Self::sheet_keys_n(keys, &t(if revoke { super::foot::leave_key() } else { Key::CfBack }), &[(&t(if revoke { Key::WlRevoke } else { Key::WlAdjust }), Role::Primary, !busy && !amount.trim().is_empty())]);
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
            self.step(Step::WlVaultSetup, &[("token", &token), ("amount", amount.trim()), ("former", &former), ("chain", &chain.to_string())]);
        }
        self.shell.desk.vault_adjust = Some(crate::house::wallet::VaultAsk { chain, token, amount, former, revoke });
    }
}

fn kv_label(ui: &mut egui::Ui, k: &str, w: f32) {
    ui.allocate_ui_with_layout(egui::vec2(w, Type::Body.line()), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_min_width(w);
        ui.set_max_width(w);
        ui.add(egui::Label::new(egui::RichText::new(k).font(Type::Body.font()).color(c(C::Ink2)).line_height(Some(Type::Body.line()))).wrap());
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TopCards {
    Both,
    Deposit,
    Total,
    None,
}

pub(crate) struct Money {
    pub title: String,
    pub sub: String,
    pub key: Option<String>,
    pub figure: String,
    pub small: Vec<(String, String)>,
    pub note: Option<String>,
}

impl Money {
    pub fn lines(&self) -> usize {
        1 + usize::from(self.note.is_some())
    }
}

pub(crate) fn money_card(ui: &mut egui::Ui, m: &Money, lines: usize) -> bool {
    let mut hit = false;
    card::form(ui, |ui, f| {
        f.summary(ui, Glyph::Vault, card::Tint::Blue, &m.title, None, &m.sub, |ui| {
            if let Some(k) = &m.key {
                hit = key::key(ui, k, Role::Secondary, true).clicked();
            }
        });
        f.free(ui, |ui| {
            ui.spacing_mut().item_spacing.y = FIGURE_GAP;
            ui.add_space(-FIGURE_LIFT);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(egui::RichText::new(&m.figure).font(egui::FontId::new(30.0, eravon_ui::fonts::strong())).color(c(C::Ink)));
                ui.label(egui::RichText::new(USD).font(egui::FontId::new(14.0, eravon_ui::fonts::medium())).color(c(C::Ink2)));
            });
            let line = |ui: &mut egui::Ui, add: &dyn Fn(&mut egui::Ui)| {
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), SMALL_LINE), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_height(SMALL_LINE);
                    add(ui);
                });
            };
            line(ui, &|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (i, (k, v)) in m.small.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(10.0);
                    }
                    ui.label(egui::RichText::new(k).font(egui::FontId::new(13.0, egui::FontFamily::Proportional)).color(c(C::Ink2)));
                    ui.label(egui::RichText::new(v).font(egui::FontId::new(13.0, eravon_ui::fonts::medium())).color(c(C::Ink)));
                }
            });
            let mut used = 1;
            if let Some(n) = &m.note {
                line(ui, &|ui| {
                    ui.label(egui::RichText::new(n).font(egui::FontId::new(13.0, egui::FontFamily::Proportional)).color(c(C::WarnInk)));
                });
                used += 1;
            }
            for _ in used..lines {
                line(ui, &|_| {});
            }
            ui.add_space(FOOT_ROOM - FIGURE_GAP);
        });
    });
    hit
}

const FIGURE_LIFT: f32 = 5.0;
const FIGURE_GAP: f32 = 5.0;
const FOOT_ROOM: f32 = 3.0;

const USD: &str = "USD";
const SMALL_LINE: f32 = 18.0;

pub(crate) fn top_cards(deposit_vault: bool, payout: bool) -> TopCards {
    match (deposit_vault, payout) {
        (true, true) => TopCards::Both,
        (true, false) => TopCards::Deposit,
        (false, true) => TopCards::Total,
        (false, false) => TopCards::None,
    }
}

fn halves<A, B>(ui: &mut egui::Ui, left: impl FnOnce(&mut egui::Ui) -> A, right: impl FnOnce(&mut egui::Ui) -> B) -> (A, B) {
    let gap = 14.0;
    let w = ((ui.available_width() - gap) / 2.0).max(0.0);
    let at = ui.cursor().min;
    let column = |ui: &mut egui::Ui, x: f32, salt: &str| {
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt(salt).max_rect(egui::Rect::from_min_size(egui::pos2(x, at.y), egui::vec2(w, f32::INFINITY))).layout(egui::Layout::top_down(egui::Align::Min)));
        c.set_width(w);
        c
    };
    let mut lc = column(ui, at.x, "wl-half-l");
    let a = left(&mut lc);
    let mut rc = column(ui, at.x + w + gap, "wl-half-r");
    let b = right(&mut rc);
    let h = lc.min_rect().height().max(rc.min_rect().height());
    ui.allocate_exact_size(egui::vec2(w * 2.0 + gap, h), egui::Sense::hover());
    (a, b)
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
            let stands = v.stands(token, &s.balance, &s.allowance);
            let (mark, said) = (if stands.all() { Mark::Ok } else { Mark::Warn }, stands.said(lang));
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

const VAULT_COIN_W: f32 = 88.0;
const VAULT_FIG_W: f32 = 112.0;
const VAULT_LAST_W: f32 = 120.0;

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
    let mut cols: Vec<table::Column> = vec![table::col(&heads[0], table::Col::Px(VAULT_COIN_W))];
    let n = heads.len() - 1;
    cols.extend(heads[1..].iter().enumerate().map(|(i, h)| table::col_r(h, auto(if i + 1 == n { VAULT_LAST_W } else { VAULT_FIG_W }))));
    cols.push(table::col("", eravon_ui::house::REST));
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
                cells.push(table::Cell::Empty);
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

fn vault_hints(ui: &mut egui::Ui, v: &crate::house::wallet::Vault) {
    for h in &v.hints {
        let say = match h {
            eravon_goods::fund::Hint::LargeDeposit { deposit, amount } => crate::house::i18n::filln(Key::WlHintLargeDeposit, &[&deposit.to_dec(), &amount.to_dec()]),
            eravon_goods::fund::Hint::NewStandard { .. } => crate::house::i18n::t(Key::WlHintNewStandard),
        };
        states::banner(ui, states::Banner::Warn, &say, |_| {});
    }
}

enum FormerHit {
    Adjust(String, String),
    Revoke(String, String),
}

fn former_card(ui: &mut egui::Ui, chain: u64, v: &crate::house::wallet::Vault, pressable: bool) -> Option<FormerHit> {
    let lang = crate::lang::lang();
    let t = |k: Key| crate::house::i18n::get(lang, k).0;
    let left: Vec<&(String, eravon_goods::fund::Former)> = v.former.iter().filter(|(t, f)| f.given() || v.former_waits(t, &f.logic)).collect();
    if left.is_empty() {
        return None;
    }
    let held = v.former_busy.then(|| {
        format!("{} \u{b7} {}", t(Key::ErrEP7FORMEROWED), t(Key::ErrEP7FORMEROWEDNext))
    });
    let mut hit = None;
    card::form(ui, |ui, f| {
        for (token, x) in left {
            let title = format!("{} \u{b7} {} \u{b7} {}", t(Key::OrdersPastPill), t(Key::WlAllowance), crate::house::coin::name(chain, lang, token));
            let a = match &x.allowance {
                Some(n) => crate::house::coin::figure_tip(lang, &n.to_dec(), v.decimals.get(token).copied().flatten()),
                None => eravon_ui::layer::Amount::new(t(Key::WlAllowanceUnread), t(Key::WlAllowanceUnread)),
            };
            let (waits, some) = (v.former_waits(token, &x.logic), x.allowance.is_some_and(|n| !n.is_zero()));
            let (_, (more, off)) = f.line(ui, None, &title, held.as_deref().filter(|_| some).unwrap_or_default(), false, false, c(C::Ink), |ui| {
                let off = some && key::key(ui, &t(Key::WlRevoke), Role::Secondary, pressable && held.is_none()).clicked();
                let more = waits && key::key(ui, &t(Key::WlAdjust), Role::Secondary, pressable).clicked();
                let r = ui.label(egui::RichText::new(&a.shown).font(Type::Mono.font()).color(c(C::Ink)));
                let _ = eravon_ui::layer::amount_tip(r, &a);
                (more, off)
            });
            if off {
                hit = Some(FormerHit::Revoke(token.clone(), x.logic.clone()));
            } else if more {
                hit = Some(FormerHit::Adjust(token.clone(), x.logic.clone()));
            }
        }
    });
    hit
}

fn seller_key_card(ui: &mut egui::Ui, chain: u64, native: &Result<String, eravon_wallet::fault::Fault>, held: &[&eravon_wallet::balance::Coin], stale: Option<(String, String)>, pressable: bool) -> Option<Option<String>> {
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
        if let Some((said, when)) = &stale {
            f.info(ui, said, card::Show::Mark(Mark::Warn, when));
        }
    });
    hit
}

#[cfg(test)]
mod top_card_tests {
    use super::{top_cards, TopCards};

    #[test]
    fn the_top_of_the_seller_wallet_follows_the_two_switches_as_saved() {
        assert_eq!(top_cards(true, true), TopCards::Both, "victim: a seller taking the payout on the seller key who sees only the deposit");
        assert_eq!(top_cards(true, false), TopCards::Deposit, "only the deposit vault: one card, the deposit in flight");
        assert_eq!(top_cards(false, true), TopCards::Total, "only the payout: one card, the available total");
        assert_eq!(top_cards(false, false), TopCards::None, "both off: no card, only setting the vault");
    }

    #[test]
    fn the_two_top_cards_stand_equally_tall_and_carry_no_repeated_title() {
        use super::{money_card, Money};
        let ctx = eravon_ui::egui::Context::default();
        let _ = eravon_ui::fonts::install(&ctx, &eravon_ui::fonts::Found::none());
        let total = Money { title: "可用总额".into(), sub: "当前钥".into(), key: Some("转入".into()), figure: "\u{2248} $0.00".into(), small: Vec::new(), note: None };
        let flying = Money { title: "在途押金".into(), sub: "本机金库".into(), key: None, figure: "\u{2248} $0.00".into(), small: vec![("可用押金".into(), "\u{2248} $0.00".into())], note: Some("2 种币未计价".into()) };
        let lines = total.lines().max(flying.lines());
        let mut tall = (0.0f32, 0.0f32);
        let _ = ctx.run_ui(eravon_ui::egui::RawInput { screen_rect: Some(eravon_ui::egui::Rect::from_min_size(eravon_ui::egui::Pos2::ZERO, eravon_ui::egui::vec2(1200.0, 800.0))), ..Default::default() }, |root| {
            eravon_ui::egui::CentralPanel::default().show_inside(root, |ui| {
                tall.0 = ui.scope(|ui| money_card(ui, &total, lines)).response.rect.height();
                tall.1 = ui.scope(|ui| money_card(ui, &flying, lines)).response.rect.height();
            });
        });
        assert!((tall.0 - tall.1).abs() < 0.5, "victim: a seller seeing one card a step shorter than its neighbour: {tall:?}");
    }
}

#[cfg(test)]
mod limit_card_tests {
    #[test]
    fn the_limit_dialog_names_the_chain_it_signs_on() {
        for chain in [1u64, 8_453] {
            let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::find(), missing: Vec::new() });
            let usdc = eravon_vault::tokens::on_chain(&crate::house::coin::rows(), chain).into_iter().find(|t| t.label == "USDC").expect("its USDC").address;
            sh.desk.vault_adjust = Some(crate::house::wallet::VaultAsk { chain, token: usdc, ..Default::default() });
            let said = super::super::order_cards::drawn_tests::drawn(sh, |w, ctx| w.vault_adjust_card(ctx, &crate::house::wallet::Wallet::default(), false));
            let name = crate::house::coin::chain_name(chain, None);
            assert!(said.contains(&name), "victim: a seller with USDC on three chains who cannot tell which one this signature is for ({name}): {said}");
        }
    }

    #[test]
    fn a_nought_typed_into_the_older_allowance_is_still_an_adjustment_and_taking_back_has_no_field() {
        use crate::house::i18n::{t, Key};
        let old = eravon_literals::constants::FIRST_MAINNET.logic;
        let card = |revoke: bool| {
            let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::find(), missing: Vec::new() });
            sh.desk.vault_adjust = Some(crate::house::wallet::VaultAsk { chain: 1, token: format!("0x{}", "a4".repeat(20)), amount: "0".into(), former: old.into(), revoke });
            super::super::order_cards::drawn_tests::drawn(sh, |w, ctx| w.vault_adjust_card(ctx, &crate::house::wallet::Wallet::default(), false))
        };
        let words = |k: Key| crate::lang::both_of(|| t(k));
        let (adjusting, past, taking) = (words(Key::WlAdjust), words(Key::OrdersPastPill), words(Key::WlRevoke));
        let (adjust, take) = (crate::lang::both_of(|| card(false)), crate::lang::both_of(|| card(true)));
        for (adjust, take, adjusting, past, taking) in [(&adjust.zh, &take.zh, &adjusting.zh, &past.zh, &taking.zh), (&adjust.en, &take.en, &adjusting.en, &past.en, &taking.en)] {
            assert!(adjust.contains(adjusting) && adjust.contains(past) && !adjust.contains(taking), "victim: a seller typing 0.5 whose card turns into taking the allowance back at the first digit: {adjust}");
            assert!(take.contains(taking) && !take.contains(adjusting), "{take}");
        }
    }
}
