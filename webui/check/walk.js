import { mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { browser, serve, sleep, tab } from './browser.js';
import { answerTrouble, stepTrouble } from './shape.js';
import { hands, visitor } from './visitor.js';

const only = process.argv.slice(2).filter((a, i, all) => !a.startsWith('--') && !(all[i - 1] || '').startsWith('--'));
const flag = (n, d) => { const i = process.argv.indexOf('--' + n); return i > 0 ? process.argv[i + 1] : d; };
const LANG = flag('lang', 'zh');
const SITE = 'https://shop.example/paid.html?id=7';
const b64 = (s) => Buffer.from(s).toString('base64url');
const LINK = '/?e=' + b64(JSON.stringify({ chainId: 8453, hash: '0x' + 'c'.repeat(64), tx: '0x' + 'a'.repeat(64), v: 'eravon.link/1' }));
const PIN = 'Walk2026';
const soon = Math.round(Date.now() / 1000) + 600;
const pair = (seat, x = soon) => '/#pair=' + b64('sample pairing key') + '&id=00112233aabbccdd&seat=' + seat + '&x=' + x;
const ask = (kind, more = '', x = soon) => '/?ask=' + kind + '&n=Sample0123456789&x=' + x + '&back=' + b64(SITE) + more;
const clean = (v) => v.until('the address still has what it came with', () => v.t.run('!/ask=|pair=|back=/.test(location.href)'));
const gone = (v, n = 1) => v.until('did not go where it said', () => v.t.run('EW_SIM.left.length === ' + n));

async function newIdentity(v) {
  await v.tap('WSetupNew'); await v.at('new-words');
  await v.tap('IdShowNewWords'); await v.at('new-words.shown');
  const words = await v.until('no words', () => v.t.run('(() => { const w = HANDS.quiet() ? [...document.querySelectorAll("#ev-main .ev-word-w")].map((x) => x.textContent.trim()) : []; return w.length === 12 && w.every(Boolean) ? w : null; })()'));
  await v.tap('IdDoCopied'); await v.at('new-check');
  await v.until('three words to fill in', () => v.t.run('HANDS.quiet() && document.querySelectorAll(".ev-word--pick").length === 3'));
  const picks = await v.t.run('[...document.querySelectorAll(".ev-word--pick .ev-word-n")].map((x) => Number(x.textContent) - 1)');
  for (let i = 0; i < picks.length; i++) await v.fill(i, words[picks[i]]);
  await v.until('no tick on the right words', () => v.t.run('document.querySelectorAll(".ev-word--pick .ev-ic").length === 3'));
  await v.tap('WSetupContinue'); await v.at('passcode-set');
  await v.fill(0, PIN); await v.fill(1, 'Walk2027'); await v.tap('WSetupContinue'); await v.at('passcode-set.fail-differ');
  await v.fill(1, PIN); await v.tap('WSetupContinue'); await v.at('quick-unlock');
  await v.tap('WSetupQuickDo'); await v.at('quick-unlock.done', 'backup-file'); await v.at('backup-file');
  await v.tap('WSetupFileGet'); await v.at('backup-file.made');
  await v.tap('WSetupContinue');
}
async function pass(v) { await v.at('agent-pass.ask'); await v.fill(-1, PIN); await v.tap('WAgentBuild'); }
async function payIn(v) {
  await v.at('order-save.need');
  await v.tap('WFundsSaveGet'); await v.at('order-save.saved');
  await v.tap('WizardNext'); await v.at('order-save.unticked');
  await v.tap('WFundsSaveKept'); await v.tap('WizardNext');
  await v.at('receipt-hand.held', 'pay-address.wait'); await v.at('pay-address.wait');
  await v.tap('WFundsLater'); await v.at('order.pay');
}

const WALKS = {
  'first payment': { scene: 'first', path: LINK + '&n=2&back=' + b64(SITE), files: ['eravon-recovery'], async go(v) {
    await v.at('entry.need-key'); await v.tap('WizardNext'); await v.at('start*');
    await newIdentity(v); await v.at('setup-done*');
    await v.tap('WSetupContinue'); await v.at('pay.pick-needed'); await v.sees('PlKeyNoPick');
    await v.tap('=' + (await v.t.run('document.querySelector(".ev-opt-name").textContent'))); await v.at('pay.payout-empty');
    await v.fill(0, '0x1234'); await v.tap('PlPayoutSave'); await v.at('pay.payout-bad');
    await v.fill(0, '0x' + '5'.repeat(40)); await v.tap('PlPayoutSave'); await v.at('pay.ready');
    await v.tap('WPayPlace'); await v.at('pay-confirm.many'); await v.sees('=0x5555');
  } },
  'order to payment': { at: 'pay.verifying', scene: 'ready', path: '/?e=' + LINK.slice(4) + '&back=' + b64(SITE), files: ['eravon-recovery'], async go(v) {
    await v.at('pay.ready');
    await v.tap('WPayPlace'); await v.at('pay-confirm*'); await v.tap('PhoneSignOrder');
    await v.at('pay-sign.signed', 'order-save.need'); await payIn(v);
  } },
  'waiting for the money': { slow: 0.5, at: 'pay-address.wait', scene: 'signed', path: '/?e=' + LINK.slice(4) + '&back=' + b64(SITE), async go(v) {
    await v.at('pay-address.wait'); await v.tap('IdDoCopy'); await v.sees('SaidCopiedAddress');
    await v.tap('ToastDetail'); await v.sees('WFundsOtherToken');
    await v.at('pay-arrived*'); await v.at('pay-arrived.told');
    await v.tap('HomeGoOrder'); await v.at('order.wait-open');
  } },
  'home and orders': { at: 'home.ready', scene: 'confirm', async go(v) {
    await v.at('home.ready'); await v.tap('=' + (await v.t.run('EW_SIM.page("home").orders[0].name'))); await v.at('order.await-confirm');
    for (const x of ['BoTabDelivery', 'BoTabDispute', 'CandsTabRecords', 'BoTabFee', 'CandsTabOverview']) await v.tap(x);
    await v.sees('GoodsBasics'); await v.tap('OrdersColNo'); await v.at('order-no.ready'); await v.sees('=0x4444'); await v.tap('ToastClose'); await v.at('order.await-confirm');
    await v.tap('PlCands'); await v.at('order-judge.ready'); await v.tap('CandsTabQuotes'); await v.sees('LapseOfferWindowName');
    await v.nav(1); await v.at('orders.active');
    await v.nav(0); await v.at('home.ready');
  } },
  'confirm receipt': { at: 'order.await-confirm', scene: 'confirm', async go(v) {
    await v.at('order.await-confirm'); await v.tap('BoActConfirm'); await v.at('confirm-hand.review');
    await v.tap('WAfterSign'); await v.at('confirm-hand.signed'); await v.tap('BoCopySig'); await v.sees('SaidCopied');
    await v.tap('LeftRefresh'); await v.at('confirm-hand.submitted'); await v.tap('ToastClose', 0); await v.at('order.completed');
  } },
  'ask for a refund': { at: 'order.await-confirm', scene: 'confirm', async go(v) {
    await v.at('order.await-confirm'); await v.tap('BoActDispute'); await v.at('refund.review');
    await v.tap('WAfterLfPay'); await v.at('refund.lf-pay'); await v.tap('LeftRefresh'); await v.at('refund.lf-arrived');
    await v.tap('BoActDispute'); await v.at('refund.done'); await v.tap('ToastClose', 0); await v.at('order.disputed');
  } },
  'no new orders, confirm receipt': { at: 'home.ready', scene: 'confirm', trading: 'off', async go(v) {
    await v.at('home.ready'); await v.tap('=' + (await v.t.run('EW_SIM.page("home").orders[0].name'))); await v.at('order.await-confirm');
    await v.tap('BoActConfirm'); await v.at('confirm-hand.review'); await v.tap('WAfterSign'); await v.at('confirm-hand.signed');
    await v.tap('LeftRefresh'); await v.at('confirm-hand.submitted'); await v.tap('ToastClose', 0); await v.at('order.completed');
    await v.nav(2); await v.at('msg-inbox*'); await v.nav(3); await v.at('settings.normal');
  } },
  'no new orders, cancel': { at: 'home.ready', scene: 'signed', trading: 'off', async go(v) {
    await v.at('home.ready'); await v.tap('=' + (await v.t.run('EW_SIM.page("home").orders[0].name'))); await v.at('order.trading-off'); await v.sees('WTradingOff');
    if (await v.t.run('!!document.querySelector("#ev-main .ev-qr, #ev-main .ev-addr--big") || HANDS.text().includes(HANDS.word("BoOpenInWallet"))')) throw new Error('an address to pay is shown');
    await v.tap('BoActCancel'); await v.at('cancel.review'); await v.tap('BoActCancel'); await v.at('fee-gate*', 'cancel.done');
    if (await v.t.run('HANDS.at() !== "cancel.done"')) { await v.tap('LeftRefresh'); await v.at('cancel.done'); }
    await v.tap('ToastClose', 0); await v.at('order.cancelled');
  } },
  'no new orders, a link': { scene: 'first', trading: 'off', path: LINK + '&back=' + b64(SITE), async go(v) {
    await v.at('pay.trading-off'); await v.sees('WTradingOff');
    if (await v.t.run('[...document.querySelectorAll("#ev-root button")].some((e) => e.textContent.includes(HANDS.word("WPayPlace"))) || !!document.querySelector("#ev-main .ev-bill")')) throw new Error('there is an order key');
    await v.t.run('location.hash = "#/pay-confirm"'); await v.at('pay.trading-off');
    await v.tap('WBackTo|' + (await v.t.run('EW.siteName()')));
    await v.until('did not go back to the site', () => v.t.run('EW_SIM.left.length === 1'));
  } },
  'fee too small': { at: 'order.wait-open', scene: 'paid', async go(v) {
    await v.at('order.wait-open'); await v.tap('BoActCancelRefund'); await v.at('cancel.review-paid');
    await v.tap('WAfterFeeExt'); await v.at('fee-gate.ext'); await v.tap('LeftRefresh');
    await v.at('fee-gate.ext-waiting', 'fee-gate.ext-arrived', 'cancel.done'); await v.at('cancel.done'); await v.tap('ToastClose', 0); await v.at('order.cancelled');
  } },
  'fee from USDC': { at: 'fee-gate.short', scene: 'paid', async go(v) {
    await v.at('fee-gate.short'); await v.tap('AheadSwitch'); await v.at('fee-gate.usdc'); await v.tap('AheadSwitch'); await v.at('fee-gate.usdc-ready');
    await v.tap('AheadStepGo'); await v.at('cancel.done');
  } },
  'messages': { at: 'msg-inbox.ok', scene: 'disputed', async go(v) {
    await v.nav(2); await v.at('msg-inbox*'); await v.t.run('document.querySelector(".ev-main .ev-row, .ev-pane .ev-row").click()'); await v.at('chat*'); await v.at('chat.all');
    await v.fill(-1, 'Hello there'); await v.tap('MsgSend'); await v.at('chat.msg-received'); await v.sees('=Hello there');
    await v.tap('WMsgAdd'); await v.tap('ShipOne'); await v.at('ship-send.ok'); await v.tap('MsgSend'); await v.at('chat.ship-card'); await v.sees('ShipOne');
  } },
  'another browser': { at: 'restore', scene: 'first', async go(v) {
    await v.at('restore'); await v.tap('IdTabWords'); await v.at('restore-words');
    const words = await v.t.run('EW.fake.words');
    for (let i = 0; i < 12; i++) await v.fill(i, words[i]);
    await v.tap('WSetupContinue'); await v.at('passcode-set'); await v.fill(0, PIN); await v.fill(1, PIN); await v.tap('WSetupContinue');
    await v.at('quick-unlock'); await v.tap('WSetupQuickLater'); await v.at('restore-scan.scanning'); await v.at('restore-scan.receipts-fail');
    await v.tap('WSetupContinue'); await v.at('backup-file'); await v.tap('WSetupFileGet'); await v.at('backup-file.made'); await v.tap('WSetupContinue'); await v.at('setup-done');
    await v.tap('WizFinish'); await v.at('home.ready'); await v.sees('NavOrders');
  }, files: ['eravon-recovery'] },
  'no face or fingerprint': { at: 'restore', scene: 'first', quick: 'none', async go(v) {
    await v.at('restore'); await v.tap('IdTabWords'); await v.at('restore-words');
    const words = await v.t.run('EW.fake.words');
    for (let i = 0; i < 12; i++) await v.fill(i, words[i]);
    await v.tap('WSetupContinue'); await v.at('passcode-set'); await v.fill(0, PIN); await v.fill(1, PIN); await v.tap('WSetupContinue');
    await v.at('restore-scan.scanning'); await v.at('restore-scan.receipts-fail');
    await v.tap('WSetupContinue'); await v.at('backup-file'); await v.tap('WSetupFileGet'); await v.at('backup-file.made'); await v.tap('WSetupContinue'); await v.at('setup-done');
    await v.tap('WizFinish'); await v.at('home.ready'); await v.nav(3); await v.at('settings.normal');
    await v.tap('PhoneSecSecurity'); await v.at('set-security.normal'); await v.sees('WSetQuickNone');
  } },
  'face or fingerprint gives no key': { at: 'restore', scene: 'first', quick: 'nokey', async go(v) {
    await v.at('restore'); await v.tap('IdTabWords'); await v.at('restore-words');
    const words = await v.t.run('EW.fake.words');
    for (let i = 0; i < 12; i++) await v.fill(i, words[i]);
    await v.tap('WSetupContinue'); await v.at('passcode-set'); await v.fill(0, PIN); await v.fill(1, PIN); await v.tap('WSetupContinue');
    await v.at('quick-unlock'); await v.tap('WSetupQuickDo'); await v.at('quick-unlock.fail'); await v.sees('WSetupQuickFail');
    await v.tap('FlowRetry'); await v.at('quick-unlock.busy'); await v.at('quick-unlock.fail'); await v.tap('WSetupQuickPinOnly');
    await v.at('restore-scan.receipts-fail'); await v.tap('WSetupContinue'); await v.at('backup-file'); await v.tap('WSetupFileGet'); await v.at('backup-file.made'); await v.tap('WSetupContinue'); await v.at('setup-done');
    await v.tap('WizFinish'); await v.at('home.ready'); await v.nav(3); await v.at('settings.normal');
    await v.tap('PhoneSecSecurity'); await v.at('set-security.normal'); await v.tap('WSetQuick'); await v.fill(0, PIN); await v.tap('WSetQuickDo'); await v.sees('WSetQuickMissed');
    if (await v.t.run('EW_SIM.page("vault").quick !== "off" || document.querySelector("#ev-main [role=switch]").getAttribute("aria-checked") !== "false"')) throw new Error('it says to be on');
  } },
  'fees for later': { at: 'pay.ready', scene: 'ready', async go(v) {
    await v.at('pay.ready'); await v.sees('WPayFuelOn|0.021 USDC'); await v.tap('WPayFuel'); await v.sees('WPayFuelOff'); await v.tap('WPayFuel'); await v.sees('WPayFuelOn|0.021 USDC');
    await v.t.run('EW_SIM.at("pay-address.injected")'); await v.at('pay-address.injected'); await v.sees('WFundsTwo|40.00 USDC|0.021 USDC');
    await v.tap(await v.t.run('EW.band() === "phone" ? "WFundsPayInApp" : "WFundsPayInjected"')); await v.at('pay-arrived*'); await v.sees('WFundsFuelSwap|0.021 USDC');
    await v.t.run('EW_SIM.at("pay-arrived.fuel-due")'); await v.sees('WFundsFuelDue|0.021 USDC'); await v.tap('WFundsFuelSkip');
    await v.until('it is still asked for', () => v.t.run('!HANDS.text().includes(HANDS.word("WPayFuel"))'));
  } },
  'a key for buying': { scene: 'ready', path: pair('buyer'), async go(v) {
    await v.at('agent-link', 'agent-make.buyer'); await clean(v); await v.at('agent-make.buyer');
    await v.fill(0, '0x1234'); await v.fill(0, '0x' + '1'.repeat(40)); await v.at('agent-make.buyer-own');
    await v.tap('WAgentConnect'); await v.at('agent-make.buyer-filled'); await v.tap('WSetupContinue'); await pass(v);
    await v.at('agent-register'); await v.at('agent-done.buyer'); await v.tap('OrdersCopy'); await v.sees('SaidCopied');
    await v.tap('WAgentToGrok'); await v.at('agent-done.sent'); await gone(v); await v.tap('WizFinish'); await v.at('agent-keys.buyer');
  } },
  'a key for a shop': { scene: 'ready', path: pair('seller'), async go(v) {
    await v.at('agent-make.shop'); await v.tap('WAgentConnect'); await v.at('agent-make.shop-have'); await v.sees('WAgentHave|120.00 USDC'); await v.tap('WSetupContinue'); await pass(v);
    await v.at('agent-grant*');
    if (await v.t.run('EW.band() === "phone"')) { await v.tap('WAgentOpenApp'); await v.at('agent-app'); await v.tap('=MetaMask'); await gone(v); await v.at('agent-grant.phone-waiting'); } else await v.tap('WAgentUsePlug');
    await v.at('agent-register'); await v.at('agent-done.shop'); await v.tap('WAgentBind'); await v.at('agent-done.shop-bound'); await v.sees('WAgentBound');
  } },
  'a key, and no wallet yet': { scene: 'first', path: pair('buyer'), files: ['eravon-recovery'], async go(v) {
    await v.at('agent-link.no-wallet'); await v.tap('WAgentNewWallet'); await v.at('new-words'); await v.tap('ModeBack', 0);
    await v.at('agent-link.no-wallet'); await v.tap('PinRecoverTitle'); await v.at('restore'); await v.tap('ModeBack', 0); await v.at('agent-link.no-wallet');
    await v.tap('WAgentNewWallet'); await v.at('new-words'); await v.tap('WizPrev'); await v.at('start*'); await v.sees('WAgentPending');
    await v.t.run('EW_SIM.at("start.pending-agent")'); await v.at('start.pending'); await v.sees('WAgentPending');
    await newIdentity(v); await v.at('setup-done*'); await v.tap('WSetupContinue'); await v.at('agent-make*');
  } },
  'an old link for a key': { scene: 'ready', path: pair('buyer', 1000000000), async go(v) { await v.at('agent-link.expired'); await v.tap('WAgentToGrok'); await gone(v); } },
  'a half link for a key': { scene: 'ready', path: pair('nobody'), async go(v) { await v.at('agent-link.bad-seat'); } },
  'a link for a key to a site without Grok Bot': { scene: 'ready', market: 'off', path: pair('buyer'), async go(v) { await v.at('agent-link.no-site'); } },
  'an order signed with a key for Grok Bot': { at: 'order.agent', scene: 'confirm', async go(v) {
    await v.at('order.await-confirm', 'order.agent'); await v.sees('WAgentSigned');
    if (await v.t.run('EW_SIM.page("order").open.card.main.concat(EW_SIM.page("order").open.ops).some((k) => k.act === "confirmHand")')) throw new Error('a signature is offered');
  } },
  'keys, and stopping one': { at: 'agent-keys.both', scene: 'confirm', async go(v) {
    await v.at('agent-keys.both'); await v.tap('WAgentRefundTo'); await v.at('agent-change.buyer'); await v.fill(0, '0x' + '5'.repeat(40)); await v.fill(1, PIN); await v.tap('ReadNetSave');
    await v.at('agent-change.done'); await v.sees('WAgentHandNew'); await v.tap('ToastClose'); await v.at('agent-keys*'); await v.sees('=0x5555');
    await v.tap('WAgentStop'); await v.at('agent-stop.shop'); await v.fill(0, PIN); await v.tap('WAgentStop'); await v.at('agent-stopping.limit');
    if (await v.t.run('EW.band() === "phone"')) { await v.tap('WAgentOpenApp'); await v.at('agent-app'); await v.tap('=Trust Wallet'); } else await v.tap('WAgentUsePlug');
    await v.at('agent-stopped.shop'); await v.tap('WizFinish'); await v.at('agent-keys.buyer');
  } },
  'a key is stopped while the site says nothing': { at: 'agent-stopping.stuck-site', scene: 'confirm', async go(v) {
    const site = await v.t.run('EW.siteName()');
    await v.at('agent-stopping.stuck-site'); await v.sees('WAgentStuckSite|' + site); await v.sees('WAgentStopUnseen|' + site); await v.tap('WAgentStopAskAgain'); await v.at('agent-stopping.stuck-site');
    await v.tap('WAgentStopUnasked|' + site); await v.at('agent-stopped.buyer');
  } },
  'money for a key': { at: 'agent-topup.lf', scene: 'confirm', async go(v) {
    await v.at('agent-topup.lf'); await v.sees('=2.00');
    if (await v.t.run('EW.band() === "phone"')) { await v.tap('WAgentOpenApp'); await v.at('agent-app'); await v.tap('=OKX Wallet'); } else await v.tap('WAfterFeeExtInjected');
    await v.at('agent-topup.arrived'); await v.tap('WAgentToGrok');
  } },
  'sign in': { scene: 'ready', path: ask('login'), async go(v) {
    await v.at('ask-login'); await clean(v); await v.sees('=shop.example'); await v.tap('LgOk'); await v.at('ask-login.back'); await gone(v);
    if (await v.t.run('EW_SIM.left[0]') !== SITE) throw new Error('it went to ' + await v.t.run('EW_SIM.left[0]'));
  } },
  'sign in, and no wallet yet': { scene: 'first', path: ask('login'), files: ['eravon-recovery'], async go(v) {
    await v.at('ask-login.no-wallet'); await v.tap('WAgentNewWallet'); await v.at('new-words');
    await v.t.run('EW_SIM.at("start.pending")'); await v.at('start.pending'); await v.t.run('EW_SIM.pages().vault.pending = { kind: "login", title: "" }');
    await newIdentity(v); await v.at('setup-done*');
  } },
  'sign in, old or from elsewhere': { scene: 'ready', path: ask('login', '', 1000000000), async go(v) { await v.at('ask-login.expired'); await v.tap('WBackTo|' + (await v.t.run('EW.siteName()'))); await gone(v); } },
  'prove an address': { scene: 'ready', path: ask('prove', '&a=0x' + '1'.repeat(40) + '&u=walker%40x@y'), async go(v) {
    await v.at('ask-prove'); await v.sees('=walker@x@y'); if (!(await v.t.run('EW.entry.query')).endsWith('&u=walker%40x@y')) throw new Error('not letter by letter: ' + await v.t.run('EW.entry.query')); await v.tap('GoodsTabConfirm'); await v.at('ask-prove.back'); await gone(v);
  } },
  'prove an address that is not held': { scene: 'ready', path: ask('prove', '&a=0x' + '2'.repeat(40) + '&u=walker'), async go(v) { await v.at('ask-prove.not-held'); } },
  'a site without Grok Bot': { at: 'settings.normal', scene: 'ready', market: 'off', async go(v) {
    await v.at('settings.normal'); await v.sees('PhoneSecSecurity'); if (await v.t.run('HANDS.text().includes("Grok")')) throw new Error('settings name Grok Bot');
  } },
  'settings': { at: 'settings.normal', scene: 'confirm', files: ['eravon-recovery'], async go(v) {
    const back = async () => { if (await v.t.run('EW.band() === "phone"')) { await v.t.run('history.back()'); await v.at('settings.normal'); } };
    await v.at('settings.normal'); await v.tap('WDisplay'); await v.at('set-display.normal');
    await v.tap('AppearanceDark'); await v.until('not dark', () => v.t.run('document.documentElement.dataset.mode === "dark"'));
    await v.tap('=English'); await v.until('not English', () => v.t.run('document.documentElement.lang === "en" && HANDS.text().includes("Appearance")'));
    await v.tap('=中文'); await v.tap('AppearanceLight'); await v.tap('ZoneUtc'); await v.at('set-display.utc'); await back();
    await v.tap('SetNetwork'); await v.at('set-network.normal'); await v.tap('NetRpcAdd', 0); await v.at('set-node-add.idle');
    await v.fill(0, 'https://base-new.rpc.example'); await v.tap('WSetTest'); await v.at('set-node-add.ok'); await v.tap('ReadNetAdd'); await v.at('set-network.normal'); await v.sees('=base-new.rpc.example');
    if (await v.t.run('EW.band() === "phone"')) { await v.nav(3); await v.at('settings.normal'); }
    await v.tap('WSetNotify'); await v.at('set-notify*'); await v.tap('WSetNotifyBrowser'); await v.sees('On'); await back();
    await v.tap('PhoneSecSecurity'); await v.at('set-security.normal'); await v.tap('WSetQuick'); await v.fill(await v.t.run('EW.band() === "phone" ? 0 : 0'), PIN); await v.tap('WSetQuickDo');
    await v.until('not on', () => v.t.run('document.querySelector("#ev-main [role=switch]").getAttribute("aria-checked") === "true"'));
    await v.tap('WSetMoveApp'); await v.at('set-move-app*'); await v.tap('WSetRecoveryGet'); await v.at('set-recovery.ask'); await v.fill(0, PIN); await v.tap('WSetRecoveryGet'); await v.at('set-recovery.saved');
  } }
};

const server = await serve({ env: {} });
const b = await browser();
let bad = 0, taken = 0;
const names = Object.keys(WALKS).filter((n) => !only.length || only.some((o) => n.includes(o)));
const jobs = names.flatMap((n) => [[n, 390, 844], [n, 1280, 800]]);
const lines = [];
await Promise.all([1, 2, 3, 4].map(async () => {
  while (jobs.length) {
    const [name, width, height] = jobs.shift(), w = WALKS[name];
    const dir = mkdtempSync(join(process.env.TMPDIR || tmpdir(), 'eravon-walk-'));
    const t = await tab(b, server.origin, { env: { scene: w.scene, quick: w.quick || 'yes', trading: w.trading || 'on', market: w.market || 'on', slow: Number(flag('slow', w.slow || 0.12)) }, width, height, lang: LANG, downloads: dir });
    const said = [];
    try {
      await t.open(w.path || '/');
      await t.run(hands);
      if (w.at) await t.run((s) => window.EW_SIM.at(s), w.at);
      await w.go(visitor(t));
    } catch (e) { said.push(String(e.message)); }
    const log = await t.run('EW_SIM.log').catch(() => ({ steps: [], answers: [] }));
    taken += log.steps.length;
    for (const [n, a, at] of log.steps) said.push(...stepTrouble(n, a || {}, at));
    for (const [n, a] of log.answers) if (a) said.push(...(a.lost ? [n + ': ' + a.lost] : answerTrouble(a).map((x) => n + ' ' + x)));
    said.push(...t.errors.map((e) => 'console: ' + e), ...t.outside.map((o) => 'asked outside: ' + o));
    let got = [];
    for (let i = 0; i < 40 && !said.length && !(w.files || []).every((f) => got.some((g) => g.includes(f) && !g.endsWith('.crdownload'))); i++) { got = readdirSync(dir); await sleep(50); }
    for (const f of w.files || []) if (!got.some((g) => g.includes(f))) said.push('no file ' + f + ' was saved');
    rmSync(dir, { recursive: true, force: true });
    await t.close();
    if (said.length) bad += 1;
    lines.push((said.length ? 'NOT ' : 'ok  ') + name + ', ' + width + ' wide' + [...new Set(said)].map((x) => '\n    ' + x).join(''));
  }
}));
await b.close(); server.close();
console.log(lines.sort().join('\n'));
console.log(names.length + ' walks at 2 widths, ' + taken + ' steps taken: ' + (bad ? bad + ' not through' : 'all through'));
process.exit(bad ? 1 : 0);
