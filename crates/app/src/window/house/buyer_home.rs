use super::*;
use crate::house::action::Action as Step;

impl Win {
    fn bhome_now(&mut self) -> Option<crate::house::buyer_home::BHome> {
        let me = self.shell.desk.addr.clone();
        match self.shell.desk.sh.buyer_home.clone() {
            Some(h) if h.fresh_for(&me) => Some(h),
            _ => {
                self.shell.ensure(crate::house::run::Due::BHome);
                None
            }
        }
    }

    pub(super) fn wallet_now(&mut self) -> Option<crate::house::wallet::Wallet> {
        let me = self.shell.desk.addr.clone();
        match self.shell.desk.sh.wallet.clone() {
            Some(w) if w.me.eq_ignore_ascii_case(&me) => Some(w),
            _ => {
                self.shell.ensure(crate::house::run::Due::Wallet);
                None
            }
        }
    }

    pub(super) fn buyer_home_page(&mut self, ui: &mut egui::Ui) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(h) = self.bhome_now() else {
            Self::home_skeleton(ui, 3);
            return;
        };
        if h.stopped {
            eravon_ui::states::banner(ui, eravon_ui::states::Banner::Warn, &t(crate::house::i18n::Key::PinLockedTitle), |_| {});
            return;
        }
        use crate::house::seller::Page;
        let syncing = self.shell.house_in_flight(crate::task::Kind::Sync);
        let num = |v: &Option<Result<u64, crate::house::seller::Said>>| crate::house::shown::order::home_count(v, lang);
        let (balance, balance_sub) = crate::house::shown::order::home_balance(&h, syncing, lang);
        let short = crate::house::shown::home::short_line(&self.shell, &h);
        let mut go: Option<Option<Page>> = None;
        let mut tab: Option<bool> = None;
        let mut row: Option<String> = None;
        let since = self.hx.page_at.1;
        eravon_ui::motion::stagger(ui, egui::Id::new(("eravon-stagger", 0)), since.to_bits(), 0, |ui| {
            eravon_ui::grid::tiles(ui, "tiles-1", HOME_CARDS.len(), |ui, i| {
                let card_kind = HOME_CARDS[i];
                let hit = match card_kind {
                    HomeCard::Balance => {
                        let (title, figure) = super::money_tile(ui, &t(crate::house::i18n::Key::PlStepBalance), &balance);
                        card::tile(ui, &card::Tile { title: &title, figure: &figure, mark: None, figure_colour: None, sub: &balance_sub, mono_figure: false, clickable: true }).clicked()
                    }
                    HomeCard::Active => card::tile(ui, &card::Tile { title: &t(crate::house::i18n::Key::OrdersActive), figure: &num(&h.active), mark: None, figure_colour: None, sub: &crate::house::shown::home::active_sub(&h, syncing, short.as_ref(), lang), mono_figure: false, clickable: true }).clicked(),
                    HomeCard::Done => card::tile(ui, &card::Tile { title: &t(crate::house::i18n::Key::Done), figure: &num(&h.done), mark: None, figure_colour: None, sub: &crate::house::shown::home::done_sub(short.as_ref(), lang), mono_figure: false, clickable: true }).clicked(),
                };
                if hit {
                    go = Some(Some(card_kind.page()));
                    tab = card_kind.done_tab();
                }
            });
        });
        eravon_ui::motion::stagger(ui, egui::Id::new(("eravon-stagger", 1)), since.to_bits(), 1, |ui| {
            let heads = [t(crate::house::i18n::Key::IdSeatAuthor), t(crate::house::i18n::Key::PlTitle), t(crate::house::i18n::Key::OrdersColDeadline), t(crate::house::i18n::Key::OrdersAmount), t(crate::house::i18n::Key::BoColTurn), t(crate::house::i18n::Key::SetZkState)];
            let auto = |min: f32| table::Col::Auto { min, max: f32::MAX };
            let cols = [
                table::col(&heads[0], auto(eravon_ui::house::COL_HOME_WHO)),
                table::col(&heads[1], eravon_ui::house::REST),
                table::col(&heads[2], auto(eravon_ui::house::COL_HOME_DEADLINE)),
                table::col(&heads[4], auto(eravon_ui::house::COL_PILL)),
                table::col(&heads[5], super::STATE_COL),
                table::col_r(&heads[3], auto(eravon_ui::house::COL_HOME_AMOUNT)),
            ];
            let generation = self.shell.desk.rows_gen;
            let make = |i: usize| {
                    let r = &h.orders[i];
                    let name = crate::house::shown::home::row_name(r);
                    let (say, shade) = crate::house::shown::order::row_pill(r, lang, crate::house::shown::order::Past::Unsaid);
                    let tone = super::tone(shade);
                    let turn = r.row.status.as_ref().ok().map(|st| crate::house::shown::order::turn_word(st.word, lang)).unwrap_or_default();
                    let cells = vec![
                        table::Cell::Text(eravon_orders::table::short(&r.seller)),
                        table::Cell::Text(name),
                        table::Cell::Mono(super::day_or(r.row.deadline)),
                        table::Cell::Text(turn),
                        table::Cell::Pill(say, tone),
                        table::Cell::Amount(crate::house::coin::amount_tip(r.row.chain_id, lang, &r.row.amount, r.row.decimals, &r.row.token)),
                    ];
                    table::Row { cells, click: true, gone: false, on: false }
            };
            card::section(ui, &t(crate::house::i18n::Key::NavOrders), "", |ui| {
                let none = t(crate::house::i18n::Key::HomeNone);
                if let Some(i) = (!self.none_yet(ui, crate::task::Kind::BHome, h.orders.len())).then(|| table::table_with(ui, "bhome-orders", table::Spec::new(&cols, generation).head(true).empty(&none), h.orders.len(), make)).and_then(|h| h.clicked) {
                    row = Some(h.orders[i].row.instance.clone());
                }
            });
        });
        eravon_ui::motion::stagger(ui, egui::Id::new(("eravon-stagger", 2)), since.to_bits(), 2, |ui| self.buyer_activity(ui, &h));
        if let Some(i) = row {
            self.step(Step::HomeOrder, &[("i", &i)]);
        } else if let Some(done) = tab {
            self.step(Step::Page, &[("to", "orders"), ("tab", if done { "done" } else { "active" })]);
        } else if let Some(p) = go {
            self.house_go(p);
        }
    }

    fn buyer_activity(&mut self, ui: &mut egui::Ui, h: &crate::house::buyer_home::BHome) {
        let syncing = self.shell.house_in_flight(crate::task::Kind::Sync);
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let cols = [table::col("", table::Col::Px(eravon_ui::house::COL_MARK)), table::col("", eravon_ui::house::REST), table::col_r("", table::Col::Px(eravon_ui::house::COL_TIME))];
        let generation = self.shell.desk.rows_gen;
        card::section(ui, &t(crate::house::i18n::Key::HomeActivity), "", |ui| match &h.activity {
            Some(Ok(v)) => {
                let make = |i: usize| {
                    let a = &v[i];
                    match &a.unread {
                        Some(_) => table::Row { cells: vec![table::Cell::Mark(mark::Mark::Bad), table::Cell::Text(crate::house::shown::home::act_line(lang, a)), table::Cell::Empty], ..Default::default() },
                        None => table::Row { cells: vec![table::Cell::Mark(mark::Mark::Ok), table::Cell::Text(crate::house::shown::home::act_line(lang, a)), table::Cell::Mono(super::short_at(a.at))], click: !a.tx.is_empty(), gone: false, on: false },
                    }
                };
                let none = t(crate::house::i18n::Key::HomeNone);
                if let Some(i) = table::table_with(ui, "bhome-activity", table::Spec::new(&cols, generation).empty(&none), v.len(), make).clicked {
                    let a = &v[i];
                    self.shell.desk.act_open = Some((crate::house::shown::home::act_line(lang, a), a.at, a.tx.clone()));
                }
            }
            Some(Err(e)) if super::unread(&e.name) => super::unread_block(ui, syncing, &[eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_MID]),
            Some(Err(e)) => states::err_box(ui, "bhome-activity", &t(crate::house::i18n::Key::SyncNever), &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail)),
            None => eravon_ui::states::skeleton_lines(ui, &[eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_MID]),
        });
        self.activity_sheet(ui.ctx());
    }

    pub(super) fn buyer_alerts_page(&mut self, ui: &mut egui::Ui) {
        let syncing = self.shell.house_in_flight(crate::task::Kind::Sync);
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(h) = self.bhome_now() else {
            Self::home_skeleton(ui, 0);
            return;
        };
        if h.stopped {
            eravon_ui::states::banner(ui, eravon_ui::states::Banner::Warn, &t(crate::house::i18n::Key::PinLockedTitle), |_| {});
            return;
        }
        let mut handled: Option<String> = None;
        let mut jump: Option<super::NoteGo> = None;
        let since = self.hx.page_at.1;
        eravon_ui::motion::stagger(ui, egui::Id::new(("eravon-stagger", 0)), since.to_bits(), 0, |ui| match &h.notes {
            Some(Ok(v)) => {
                let (h_, j_) = super::home::notes_list(ui, v, &h.marks, "bh.item");
                handled = h_;
                jump = j_;
            }
            Some(Err(e)) if super::unread(&e.name) => super::unread_block(ui, syncing, &[eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_MID]),
            Some(Err(e)) => states::err_box(ui, "balerts", &t(crate::house::i18n::Key::SyncNever), &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail)),
            None => eravon_ui::states::skeleton_lines(ui, &[eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_MID]),
        });
        eravon_ui::motion::stagger(ui, egui::Id::new(("eravon-stagger", 1)), since.to_bits(), 1, |ui| self.buyer_activity(ui, &h));
        if let Some(g @ (super::NoteGo::Goods | super::NoteGo::Account)) = jump {
            self.note_jump(g);
        } else if let Some(super::NoteGo::Order(i)) = jump {
            self.step(Step::HomeOrder, &[("i", &i)]);
        }
        if let Some(key) = handled {
            self.step(Step::NoteHandle, &[("key", &key)]);
        }
    }

    pub(super) fn wallet_page(&mut self, ui: &mut egui::Ui) {
        let syncing = self.shell.house_in_flight(crate::task::Kind::Sync);
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(w) = self.wallet_now() else {
            Self::home_skeleton(ui, 2);
            return;
        };
        let can_send = self.write_banner(ui, crate::house::shell::Write::Chain);
        if let Some(e) = &w.fill_said {
            said_hint(ui, "buyer_home-said-1", lang, &e.name, &e.detail, true);
        }
        let on_wallet = |s: crate::house::action::Action| self.shell.key_busy(crate::task::Kind::Wallet, s);
        let (send_busy, former_busy) = (on_wallet(crate::house::action::Action::WlSend), on_wallet(crate::house::action::Action::WlFormerMove));
        let mut receive = false;
        let mut send_at: Option<(u64, Option<String>)> = None;
        let mut open_tx: Option<String> = None;
        let key_name = match self.shell.identities.as_ref().and_then(|r| r.now().map(|(x, _)| x.label.clone())).filter(|l| !l.trim().is_empty()) {
            Some(l) => l,
            None => short(&w.me),
        };
        let names: Vec<(u64, String)> = self.shell.settings.chains.iter().map(|c| (c.chain_id, crate::house::coin::chain_name(c.chain_id, c.name.as_deref()))).collect();
        let chain_said = |c: u64| names.iter().find(|(x, _)| *x == c).map_or_else(|| crate::house::coin::chain_name(c, None), |(_, n)| n.clone());
        if w.purses.is_empty() {
            match &w.balances {
                Some(Err(e)) if super::unread(&e.name) => super::unread_block(ui, syncing, &[eravon_ui::house::SKEL_FIG, eravon_ui::house::SKEL_MID]),
                Some(Err(e)) => states::err_box(ui, "wl-bal", &t(crate::house::i18n::Key::SyncNever), &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail)),
                _ => eravon_ui::states::skeleton_lines(ui, &[eravon_ui::house::SKEL_FIG, eravon_ui::house::SKEL_MID]),
            }
        } else {
            let sums = w.sums();
            receive |= worth_card(ui, &sums, &t(crate::house::i18n::Key::PlStepBalance), &format!("{} · {key_name}", t(crate::house::i18n::Key::WlCurrent)), &t(crate::house::i18n::Key::WlTokensTotal), &chain_said, &t(crate::house::i18n::Key::WlReceive), None);
            let pressable = !send_busy && can_send;
            let generation = self.shell.desk.rows_gen;
            for (chain, _, _) in &sums.chains {
                let Some(p) = w.purse(*chain) else { continue };
                let title = chain_said(p.chain);
                match &p.balances {
                    Ok(b) => {
                        card::group_head(ui, &title, |_| ());
                        let held: Vec<&eravon_wallet::balance::Coin> = b.coins.iter().filter(|c| c.have.as_ref().is_ok_and(|x| x != "0")).collect();
                        if !held.is_empty() {
                            if let Some((_, token)) = coin_table(ui, &format!("wl-coins-{}", p.chain), generation, p.chain, &held, pressable) {
                                send_at = Some((p.chain, Some(token)));
                            }
                        }
                        let failed: Vec<String> = b.coins.iter().filter(|c| c.have.is_err()).map(|c| if c.symbol.is_empty() { super::short(&c.token) } else { c.symbol.clone() }).collect();
                        if native_card(ui, p.chain, &b.native, &failed, pressable) {
                            send_at = Some((p.chain, None));
                        }
                    }
                    Err(e) if super::unread(&e.name) => {
                        card::section(ui, &title, "", |ui| super::unread_block(ui, syncing, &[eravon_ui::house::SKEL_FIG, eravon_ui::house::SKEL_MID]));
                    }
                    Err(e) => states::err_box(ui, &format!("wl-bal-{}", p.chain), &title, &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail)),
                }
            }
        }
        self.formers_section(ui, &w, former_busy, can_send);
        let heads = [t(crate::house::i18n::Key::WlColTime), t(crate::house::i18n::Key::OrdersOrder), t(crate::house::i18n::Key::WlColKind), t(crate::house::i18n::Key::OrdersAmount)];
        let generation = self.shell.desk.rows_gen;
        card::section(ui, &t(crate::house::i18n::Key::ExRows), "", |ui| match &w.txs {
            Some(Ok(v)) => {
                let amount = |x: &eravon_wallet::tx::Tx| {
                    let dec = w.decimals_of(x.chain, &x.token);
                    if x.amount.is_empty() { eravon_ui::layer::Amount::new("—", "—") } else if x.token.is_empty() { crate::house::coin::native_tip(x.chain, lang, &x.amount) } else { crate::house::coin::amount_tip(x.chain, lang, &x.amount, dec, &x.token) }
                };
                let cols = [table::col(&heads[0], table::Col::Px(eravon_ui::house::COL_TIME)), table::col(&heads[1], eravon_ui::house::REST), table::col(&heads[2], table::Col::Px(eravon_ui::house::COL_KIND)), table::col_r(&heads[3], table::Col::Auto { min: eravon_ui::house::COL_AMOUNT, max: f32::MAX }), table::CHEV];
                let make = |i: usize| {
                    let x = &v[i];
                    let kind = crate::house::wallet::kind_words(lang, &x.kind);
                    let order = if x.order.is_empty() { "—".to_string() } else { super::short(&x.order) };
                    table::Row { cells: vec![table::Cell::Mono(super::short_at(x.at)), table::Cell::Text(order), table::Cell::Text(kind), table::Cell::Amount(amount(x)), table::Cell::Chev], click: true, gone: false, on: false }
                };
                let none = t(crate::house::i18n::Key::HomeNone);
                if let Some(i) = table::table_with(ui, "wl-txs", table::Spec::new(&cols, generation).head(true).empty(&none), v.len(), make).clicked {
                    open_tx = Some(v[i].hash.clone());
                }
            }
            Some(Err(e)) if super::unread(&e.name) => super::unread_block(ui, syncing, &[eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_MID]),
            Some(Err(e)) => states::err_box(ui, "wl-txs", &t(crate::house::i18n::Key::SyncNever), &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail)),
            None => eravon_ui::states::skeleton_lines(ui, &[eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_MID]),
        });
        if w.open_tx.is_some() {
            self.tx_sheet(ui.ctx(), &w);
        }
        if receive || self.shell.desk.wl_receive {
            self.shell.desk.wl_receive = true;
            self.receive_sheet(ui.ctx(), &w, crate::house::i18n::Key::WlReceive);
        }
        if w.sheet {
            self.wallet_sheet(ui.ctx(), &w, false);
        }
        if let Some((chain, token)) = send_at {
            self.open_send(chain, token.as_deref());
        }
        if let Some(h) = open_tx {
            self.step(Step::WlTx, &[("hash", &h)]);
        }
    }

    pub(super) fn open_send(&mut self, chain: u64, token: Option<&str>) {
        let ch = chain.to_string();
        self.step(Step::WlSheet, &[("open", "true"), ("chain", &ch), ("token", token.unwrap_or_default())]);
        if token.is_none() {
            self.step(Step::WlAll, &[("token", ""), ("to", ""), ("chain", &ch), ("fill", "false")]);
        }
    }

    pub(super) fn formers_section(&mut self, ui: &mut egui::Ui, w: &crate::house::wallet::Wallet, busy: bool, can_send: bool) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let mut move_from: Option<(u64, String)> = None;
        if w.purses.iter().any(|p| !p.formers.is_empty()) {
            card::section(ui, &t(crate::house::i18n::Key::WlFormerHead), "", |ui| {
                card::form(ui, |ui, f| {
                    for p in &w.purses {
                    for b in &p.formers {
                        let (shown, whole) = crate::house::shown::wallet::former_held(p.chain, b, lang);
                        let label = t(crate::house::i18n::Key::WlFormerMove);
                        let head = if w.purses.len() > 1 { format!("{} · {}", short(&b.address), crate::house::coin::chain_name(p.chain, self.shell.settings.chain(p.chain).and_then(|c| c.name.as_deref()))) } else { short(&b.address) };
                        let (row, pressed) = f.line(ui, None, &head, &shown, false, false, c(C::Ink), |ui| key::key(ui, &label, Role::Secondary, !busy && can_send).clicked());
                        if shown != whole {
                            let _ = eravon_ui::layer::tip(row, whole);
                        }
                        if pressed {
                            move_from = Some((p.chain, b.address.clone()));
                        }
                    }
                    }
                });
            });
        }
        if let Some((c, a)) = move_from {
            self.step(Step::WlFormerMove, &[("a", &a), ("chain", &c.to_string())]);
        }
    }

    fn tx_sheet(&mut self, ctx: &egui::Context, w: &crate::house::wallet::Wallet) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(x) = w.open_tx.as_ref().and_then(|h| w.tx(h)).cloned() else { return };
        let out = eravon_ui::sheet::show(ctx, eravon_ui::sheet::Spec::new("wl-tx", eravon_ui::metrics::MODAL_W), &mut (), |ui, _| {
            let kind = crate::house::wallet::kind_words(lang, &x.kind);
            let order = if x.order.is_empty() { "—".to_string() } else { super::short(&x.order) };
            eravon_ui::sheet::title(ui, &format!("{kind} · {order}"), "");
            paint::text(ui, &eravon_orders::when::minute(x.at), eravon_ui::tokens::Type::Mono, c(C::Ink2));
            let st = crate::house::shown::wallet::status_word(lang, &x.status);
            let amt = crate::house::shown::wallet::tx_amount(w, &x, lang);
            let fee = if x.fee.is_empty() { eravon_ui::layer::Amount::new(crate::house::shown::wallet::tx_fee(&x, lang), String::new()) } else { crate::house::gasusd::fee(x.chain, lang, &x.fee) };
            kv::kv(ui, &[(&t(crate::house::i18n::Key::OrdersAmount), kv::Val::Text(amt)), (&t(crate::house::i18n::Key::WlFee), kv::Val::Amount(fee)), (&t(crate::house::i18n::Key::SetZkState), kv::Val::Text(st))]);
            eravon_ui::fold::fold(ui, "wl-tx-detail", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                kv::kv(ui, &[(&t(crate::house::i18n::Key::WlHash), kv::Val::Mono(x.hash.clone())), (&t(crate::house::i18n::Key::WlFrom), kv::Val::Mono(x.from.clone()))]);
            });
        }, |ui, _| {
            let close = key::key(ui, &t(crate::house::i18n::Key::ToastClose), Role::Primary, true).clicked();
            if key::key(ui, &t(crate::house::i18n::Key::WlCopyHash), Role::Secondary, true).clicked() {
                ui.ctx().copy_text(x.hash.clone());
                tell_copied(ui.ctx(), Some(x.hash.clone()));
            }
            close
        });
        if out.foot || out.esc {
            self.step(Step::WlTx, &[("open", "false")]);
        }
    }

    pub(super) fn receive_sheet(&mut self, ctx: &egui::Context, w: &crate::house::wallet::Wallet, head: crate::house::i18n::Key) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let (title, key, scan, copy, close_word) = (t(head), t(crate::house::i18n::Key::Address), String::new(), t(crate::house::i18n::Key::IdDoCopy), t(crate::house::i18n::Key::ToastClose));
        let me = w.me.clone();
        let out = eravon_ui::sheet::show(
            ctx,
            eravon_ui::sheet::Spec::new("wl-receive", eravon_ui::house::address_face_w(ctx, &key, qr_plate_w())),
            &mut (),
            |ui, _| {
                eravon_ui::sheet::title(ui, &title, "");
                let code = format!("ethereum:{me}");
                eravon_ui::house::address_face(ui, &key, &me, &scan, qr_plate_w(), |ui| qr_plate(ui, &code));
            },
            |ui, _| {
                let close = key::key(ui, &close_word, Role::Primary, true).clicked();
                let copied = key::key(ui, &copy, Role::Secondary, true).clicked();
                (close, copied)
            },
        );
        let (close, copied) = out.foot;
        if copied {
            ctx.copy_text(w.me.clone());
            tell_copied(ctx, Some(w.me.clone()));
            self.step(Step::WlCopy, &[("item", "address")]);
        }
        if close || out.esc {
            self.shell.desk.wl_receive = false;
        }
    }

    pub(super) fn wallet_sheet(&mut self, ctx: &egui::Context, w: &crate::house::wallet::Wallet, seller: bool) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let form = self.shell.desk.wl_form.clone();
        let (on, token) = form.on.clone().unwrap_or_else(|| (w.chains().first().copied().unwrap_or_default(), None));
        let (mut amount, mut to) = (form.amount.clone(), form.to.clone());
        let mut again = self.shell.desk.wl_again.clone();
        let differ = seller && !again.trim().is_empty() && !again.trim().eq_ignore_ascii_case(to.trim());
        let mut again_focus = false;
        if seller && self.shell.desk.wl_again_focus {
            let pasted = ctx.input_mut(|i| {
                let had = i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)));
                i.events.retain(|e| !matches!(e, egui::Event::Paste(_)));
                had
            });
            if pasted {
                self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Bad, head: t(crate::house::i18n::Key::WlNoPaste), next: String::new(), detail: None });
            }
        }
        let on_wallet = |s: crate::house::action::Action| self.shell.key_busy(crate::task::Kind::Wallet, s);
        let (all_busy, send_busy) = (on_wallet(crate::house::action::Action::WlAll), on_wallet(crate::house::action::Action::WlSend));
        let decimals = match &token {
            None => Some(u64::from(eravon_literals::constants::NATIVE_DECIMALS)),
            Some(tok) => w.decimals_of(on, tok),
        };
        let can = w.all.as_ref().filter(|(c, tok, _)| *c == on && *tok == token).map(|(_, _, got)| got.clone());
        if self.shell.desk.wl_all_fill && !all_busy {
            if let (Some(Ok(raw)), Some(d)) = (&can, decimals.and_then(|d| u8::try_from(d).ok())) {
                amount = eravon_literals::units::units_text(raw, d, false);
            }
            self.shell.desk.wl_all_fill = false;
        }
        let have = match (w.purse(on).map(|p| &p.balances), &token) {
            (Some(Ok(b)), None) => b.native.as_ref().ok().cloned(),
            (Some(Ok(b)), Some(tok)) => b.coin(tok).and_then(|c| c.have.as_ref().ok().cloned()),
            _ => None,
        };
        let coin = match &token {
            None => crate::house::coin::native_name(on, lang),
            Some(tok) => crate::house::coin::name(on, lang, tok),
        };
        let chain_word = crate::house::coin::chain_name(on, self.shell.settings.chain(on).and_then(|c| c.name.as_deref()));
        let tip = |raw: &str| match &token {
            None => crate::house::coin::native_tip(on, lang, raw),
            Some(tok) => crate::house::coin::amount_tip(on, lang, raw, decimals, tok),
        };
        let empty = have.as_deref().is_none_or(|h| h == "0");
        let mut all_pressed = false;
        let all_word = t(crate::house::i18n::Key::WlMax);
        let (_, send, close) = Self::sheet_with(ctx, "wl-send", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &crate::house::i18n::filln(crate::house::i18n::Key::WlSendCoin, &[&coin]), &chain_word);
            field(ui, &t(crate::house::i18n::Key::OrdersAmount), None, |ui| {
                let (_, all) = width::then(
                    ui,
                    |ui| {
                        let all = key::key(ui, &all_word, Role::Secondary, !all_busy).clicked();
                        paint::text(ui, &coin, Type::Note, c(C::Ink2));
                        all
                    },
                    |ui, room| input::line_w(ui, &mut amount, "0", room),
                );
                all_pressed |= all;
            });
            field(ui, &t(crate::house::i18n::Key::WlTo), None, |ui| {
                input::field(ui, &mut to, "0x…", ui.available_width(), input::Look { mono: true, ..input::Look::default() });
            });
            if seller {
                field(ui, &t(crate::house::i18n::Key::WlToAgain), None, |ui| {
                    again_focus = input::field(ui, &mut again, "0x…", ui.available_width(), input::Look { mono: true, bad: differ, ..input::Look::default() }).has_focus();
                    if differ {
                        states::hint_ex(ui, &t(crate::house::i18n::Key::ErrEP7AGAIN), true);
                    }
                });
            }
            let mut rows: Vec<(String, kv::Val)> = Vec::new();
            if let Some(h) = &have {
                rows.push((t(crate::house::i18n::Key::WlHave), kv::Val::Amount(tip(h))));
            }
            if token.is_none() {
                if let Some(kept) = crate::house::shown::wallet::sheet_kept(have.as_deref(), can.as_ref().and_then(|r| r.as_ref().ok()).map(String::as_str)) {
                    rows.push((t(crate::house::i18n::Key::WlFeeKept), kv::Val::Amount(crate::house::gasusd::fee(on, lang, &kept))));
                }
            }
            if !rows.is_empty() {
                let refs: Vec<(&str, kv::Val)> = rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                kv::kv(ui, &refs);
            }
            if let Some(Err(e)) = &can {
                said_hint(ui, "buyer_home-said-2", lang, &e.name, &e.detail, false);
            }
            Self::sheet_said(ui, "wl-send-said", w.said.as_ref());
            let ready = !send_busy && !empty && !amount.trim().is_empty() && !to.trim().is_empty() && (!seller || (!again.trim().is_empty() && !differ));
            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&t(crate::house::i18n::Key::WlSend), Role::Commit, ready)));
        });
        self.shell.desk.wl_form = crate::house::desk::WlForm { on: Some((on, token.clone())), amount: amount.clone(), to: to.clone() };
        self.shell.desk.wl_again = again.clone();
        self.shell.desk.wl_again_focus = again_focus;
        let token = token.unwrap_or_default();
        let ch = on.to_string();
        if close {
            self.step(Step::WlSheet, &[("open", "false")]);
        } else if all_pressed {
            self.step(Step::WlAll, &[("token", &token), ("to", to.trim()), ("chain", &ch)]);
        } else if send && seller {
            self.step(Step::WlSend, &[("token", &token), ("amount", amount.trim()), ("to", to.trim()), ("again", again.trim()), ("chain", &ch)]);
        } else if send {
            self.step(Step::WlSend, &[("token", &token), ("amount", amount.trim()), ("to", to.trim()), ("chain", &ch)]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn worth_card(ui: &mut egui::Ui, sums: &crate::house::wallet::Sums, title: &str, sub: &str, total_word: &str, chain_said: &dyn Fn(u64) -> String, key_word: &str, extra: Option<(&str, String)>) -> bool {
    let mut hit = false;
    card::form(ui, |ui, f| {
        f.summary(ui, Glyph::Vault, card::Tint::Blue, title, None, sub, |ui| {
            hit = key::key(ui, key_word, Role::Secondary, true).clicked();
        });
        let mut facts: Vec<(String, String)> = vec![(total_word.to_string(), crate::house::coin::usd(&sums.total))];
        for c in &sums.top {
            if let Some(u) = sums.chains.iter().find(|x| x.0 == *c).and_then(|x| x.1.as_ref()) {
                facts.push((chain_said(*c), crate::house::coin::usd(u)));
            }
        }
        let refs: Vec<(&str, card::Fact)> = facts.iter().map(|(k, v)| (k.as_str(), card::Fact::Text(v.as_str()))).collect();
        f.facts(ui, &refs);
        if let Some((k, v)) = &extra {
            f.info(ui, k, card::Show::Text(v));
        }
        if sums.unpriced > 0 {
            f.note(ui, &crate::house::i18n::filln(crate::house::i18n::Key::WlUnpricedN, &[&sums.unpriced.to_string()]));
        }
    });
    hit
}

fn coin_table(ui: &mut egui::Ui, id: &str, generation: u64, chain: u64, held: &[&eravon_wallet::balance::Coin], pressable: bool) -> Option<(usize, String)> {
    let lang = crate::lang::lang();
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    let heads = [t(crate::house::i18n::Key::SetSecTokens), t(crate::house::i18n::Key::PlStepBalance), t(crate::house::i18n::Key::WlUsd)];
    let auto = |min: f32| table::Col::Auto { min, max: f32::MAX };
    let cols = [table::col(&heads[0], eravon_ui::house::REST), table::col_r(&heads[1], auto(eravon_ui::house::COL_AMOUNT)), table::col_r(&heads[2], auto(eravon_ui::house::COL_AMOUNT)), table::col_r("", auto(eravon_ui::house::COL_NARROW))];
    let send = t(crate::house::i18n::Key::WlSend);
    let unpriced = t(crate::house::i18n::Key::WlUnpriced);
    let make = |i: usize| {
        let c = held[i];
        let worth = match c.worth.as_ref().and_then(|x| x.cents()) {
            Some(cents) => table::Cell::Mono(crate::house::coin::usd(cents)),
            None => table::Cell::Pill(unpriced.clone(), eravon_ui::palette::Tone::Warn),
        };
        let key = if pressable { table::Cell::Key(send.clone()) } else { table::Cell::Empty };
        table::Row { cells: vec![table::Cell::Text(crate::house::coin::name(chain, lang, &c.token)), table::Cell::Amount(crate::house::coin::figure_tip(lang, c.have.as_deref().unwrap_or("0"), c.decimals)), worth, key], click: false, gone: false, on: false }
    };
    let hit = table::table_with(ui, id, table::Spec::new(&cols, generation).head(true), held.len(), make);
    hit.key.map(|(i, _)| (i, held[i].token.clone()))
}

fn native_card(ui: &mut egui::Ui, chain: u64, native: &Result<String, eravon_wallet::fault::Fault>, failed: &[String], pressable: bool) -> bool {
    let lang = crate::lang::lang();
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    let mut hit = false;
    card::form(ui, |ui, f| {
        let name = crate::house::coin::native_name(chain, lang);
        match native {
            Ok(wei) => {
                let a = crate::house::coin::native_tip(chain, lang, wei);
                let shown = crate::house::coin::figure_tip(lang, wei, Some(u64::from(eravon_literals::constants::NATIVE_DECIMALS)));
                let (_, out) = f.line(ui, None, &name, "", false, false, c(C::Ink), |ui| {
                    let out = key::key(ui, &t(crate::house::i18n::Key::WlSend), Role::Secondary, pressable && wei != "0").clicked();
                    let r = ui.label(egui::RichText::new(&shown.shown).font(Type::Mono.font()).color(c(C::Ink)));
                    let _ = eravon_ui::layer::amount_tip(r, &a);
                    out
                });
                hit = out;
            }
            Err(e) => {
                let _ = f.info(ui, &name, card::Show::Mark(mark::Mark::Warn, &crate::house::refusal::line(lang, &e.token, &e.detail)));
            }
        }
        if !failed.is_empty() {
            f.info(ui, &t(crate::house::i18n::Key::WlUnread), card::Show::Mark(mark::Mark::Warn, &failed.join(&t(crate::house::i18n::Key::ListJoin))));
        }
    });
    hit
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HomeCard {
    Balance,
    Active,
    Done,
}

const HOME_CARDS: [HomeCard; 3] = [HomeCard::Balance, HomeCard::Active, HomeCard::Done];

impl HomeCard {
    fn page(self) -> crate::house::seller::Page {
        match self {
            HomeCard::Balance => crate::house::seller::Page::Wallet,
            HomeCard::Active | HomeCard::Done => crate::house::seller::Page::Orders,
        }
    }

    fn done_tab(self) -> Option<bool> {
        match self {
            HomeCard::Balance => None,
            HomeCard::Active => Some(false),
            HomeCard::Done => Some(true),
        }
    }
}
