# web: the web client's core

A workspace of its own beside the product's crates. It takes the crates that touch no disk and no socket and becomes
one WebAssembly module. The screens (`webui/`) draw what it says and hand it what the visitor does.

| Path | What it is |
|---|---|
| `eravon-web-core/src/web.rs` | the state of one page: steps, turns, answers, what waits to be stored |
| `eravon-web-core/src/setup.rs` | making, bringing in, opening, backing up and clearing an identity |
| `eravon-web-core/src/settings.rs` | the same from the settings: passcode, words, recovery file, locking by itself |
| `eravon-web-core/src/entry.rs` | what a payment link brought, before a node is asked |
| `eravon-web-core/src/reads.rs` | the readings of a chain and the requests to a shop that are under way, beside the steps |
| `eravon-web-core/src/checkout.rs` | the payment page and the pages under it: the checks, the candidates, the refund address, signing; one `Checkout` for each link |
| `eravon-web-core/src/pay.rs` | signing an order and keeping its order file |
| `eravon-web-core/src/gate.rs` | after signing: the file saved, the receipt handed to the shop, the address, the money seen, the way back |
| `eravon-web-core/src/book.rs` | the orders kept here and how far each has come |
| `eravon-web-core/src/orders.rs`, `order.rs` | the home page, notes, activity, the list, one order and the pages under it |
| `eravon-web-core/src/restore.rs` | finding orders on the chain after a restore, and fetching the receipts a shop keeps |
| `eravon-web-core/src/agents.rs`, `agent_pages.rs` | the keys made here for a person's Grok Bot: kept, registered with the market, handed over, changed, found again from the words; what their pages show |
| `eravon-web-core/src/agent_calls.rs` | what an outside wallet is asked to do for such a key, and the small page a wallet's own browser opens for it |
| `eravon-web-core/src/agent_stop.rs` | stopping a key: the deposit limit to 0, the key replaced on each network, paid orders consented to again, the fees sent back |
| `eravon-web-core/src/net.rs` | nodes, balances, the time zone |
| `eravon-web-core/src/post.rs` | taking the messages up when the page opens, the stations and their pages |
| `eravon-web-core/src/chat.rs` | the list of conversations, one conversation, who got what |
| `eravon-web-core/src/ship.rs` | shipping addresses: the list, the sheet, sending one |
| `eravon-web-core/src/sent.rs` | transactions: what is stored before one leaves, one at a time on a chain, and what is cleared once it is settled |
| `eravon-web-core/src/acting.rs`, `after.rs` | confirming, cancelling, taking back, disputing, settling, moving on, collecting, opening a case: the app's own actions, what each page shows, the two ways to fill a fee |
| `eravon-web-core/src/fuel.rs` | changing USDC for a fee, signed and no gas |
| `eravon-web-core/src/purse.rs`, `asked.rs` | asking a wallet in this browser, and when it may be asked again |
| `eravon-web-core/src/later.rs` | later fees brought along with a payment |
| `eravon-web-core/src/hand.rs` | confirmations signed and handed over |
| `eravon-web-core/src/proof.rs` | evidence: listed, lodged, given to the judge, sealed for him; the transcript of a conversation; the dispute of one order |
| `eravon-web-core/src/complaint.rs`, `export.rs` | the complaint file; the dossier and the statement of one order |
| `eravon-web-core/src/quick.rs` | a face or a finger instead of the passcode |
| `eravon-web-core/src/asking.rs` | a site that asks to sign in, or for proof of an address |
| `eravon-web-core/src/pages.rs` | what each screen shows |
| `eravon-web-core/src/safe.rs` | what the browser keeps: the sealed master key, words, orders, the wrong tries |
| `eravon-web-core/src/recovery.rs` | the recovery file |
| `eravon-web-core/words.list` | the app's words the core says; `src/words.rs` is written from them by `crates/app/tests/web_words.rs`, and `src/labels.rs`, the names of an address's lines, with it |
| `eravon-web-post` | case messages in a page: what is asked of the page and what comes back (`air.rs`), what is stored first (`keep.rs`), the lines that stand open and the round every minute (`desk.rs`), an address that goes by itself (`ship.rs`) |
| `eravon-web-module` | the module's calls, and nothing else |
| `eravon-web-drive` | the same core as a program that takes steps line by line; it asks only servers on this machine. Its second program, `eravon-web-build`, makes the module that goes out |

An order is signed by the same crate the command line signs with, `crates/eravon-order-form`. The answers in its
`tests/fixtures/orders.json` hold for both. Messages are sent and received by the same crate the app uses,
`crates/eravon-casepost`, without its sockets; `eravon-web-post/tests/reel.rs` gives a page the answers the app once got
and holds it to the same frames and the same books.

## Reading a chain

The checks are the app's own source, built twice: `crates/eravon-buyer` and the crates under it
(`eravon-standard`, `-scan`, `-cands`, `-watch`, `-dispute`, `-orders`, `-goods`) have a feature `net`, on by default.
Without it they read through `crates/eravon-chain-page`, which has the names of the desktop's reading layer and sits on
`zikaron-webread`. There a reading never waits: a question not answered yet is noted down, the work is thrown away and
run again when the answer is in, and nothing said on a run with a gap leaves it. `tests/buyer_scenes.rs` holds the page
to what the desktop says in every scene under `crates/eravon-buyer/tests/fixtures`; `crates/eravon-cli/tests/buyer_scenes.rs`
holds the desktop to the same file.

Money not there, a case not opened and a registration held are believed only when two nodes say so.

A site's settings name the chains. For each one the core reads:

| In `chains.<id>` | What it is | Left out |
|---|---|---|
| `rpc` | the nodes, `https`, or `http` on this machine. Three or more by different people: two must agree | the chain is not read |
| `logs` | an index of events, one address | events are read from the nodes; the same when it is empty. With no public node to check it, it is not asked |
| `sells` | `false` for a chain the shop has stopped selling on: a link there answers `entry.fail-chain` | `true` |

`relays` and `fileHosts` name the stations for messages and their files. What a site leaves out, or leaves empty, is the
core's own; what a visitor added himself stays beside them. One that is not `wss:` or `https:` makes the whole file unread.

`market` is the origin of the market this site belongs to, `https`. With it the settings have a section `agent`, and a key
made for Grok Bot is registered at `<market>/api/agent-keys` before its line is shown; left out, none of that is offered.

On `restore-scan`, `scan.chains[]` says in `from` where its orders were read: `index` when the chain has an index of events,
`nodes` when they were read from the nodes.

`api.receipts` takes `POST {"receipt"}`. `api.orders` gives receipts back: the core posts to `<api.orders>/challenge` and
`<api.orders>/fetch`, and signs the five lines in `restore.rs::text_to_sign`.

**An address to pay is in a page's answer only** once the order file was handed over and ticked, the shop took the receipt
or it was copied, the site trades, and the chain was read just before: not opened, in date, not taken down, deposit enough,
every gate the app has. Until then `instance` is empty, and lists name an order by its case number (66 characters). Hand it
back as it came; do not show it.

## Building and testing

    cargo test --release --locked                                                          (in web/)
    cargo build --release --locked --target wasm32-unknown-unknown -p eravon-web-module    (in web/)

The second gives `target/wasm32-unknown-unknown/release/eravon_web_module.wasm`, good for trying things out.

The module that goes out is made by

    cargo run --release --locked -p eravon-web-drive --bin eravon-web-build               (in web/, macOS or Linux)

It comes out the same, byte for byte, wherever the source lies: cargo works the full path of a crate outside the
workspace into its symbols, so the source is built through one fixed path, `/tmp/eravon-web-src`, a link that is there
only while it builds, with the paths of this computer written out of it. It stops when that link is taken, and when the
module names this computer or its user. `--source` names another copy, `--into` another folder; the last line says where
the module is. To check one that was published, build the same commit with the toolchain in `rust-toolchain.toml` and
compare SHA-256.

## What the page gives

Seven imports, named in full in `eravon-web-module/tests/browser.rs`. One is called:
`__wbg_getRandomValues_436a51d0629d84e1(at, len)` fills that memory from `crypto.getRandomValues`. If that throws, keep
nothing and call the module's `__wbindgen_exn_store(1028)`. Of the others `__wbg___wbindgen_throw_…(at, len)` throws an
error with that text and `__wbindgen_object_drop_ref` does nothing; the remaining four are never called. Refuse to start
on a name that is not among the seven.

**The core cannot tell good randomness from bad.** A page that fills the memory with zeros gets twelve words anyone can
guess. The page checks what it is about to hand over.

## The module's calls

| Call | What it does |
|---|---|
| `room(len) -> at`, `free(at, len)` | memory for something handed in; `0` when there is none. What is passed to a call below is given up with that call: do not free it |
| `kept(key, len, at, len)`, then `boot()` | hands in everything the browser keeps, one key at a time, then starts |
| `step(name, len, asked, len, nowMs) -> n` | one step; `asked` is JSON, `{"args": …, "at": {"screen", "state", "args"}}`, `at` being the screen it was taken on |
| `page(name, len) -> n` | what a screen shows; `-1` for a page the core does not have, or one not opened yet |
| `file(name, len, at, len) -> id` | a file the visitor picked; the next step names it as `"file": id` |
| `tick(nowMs) -> n` | the next turn |
| `saved(id, took, nowMs) -> n` | whether the browser stored that save |
| `given(id, took, nowMs) -> n` | whether the browser took that file |
| `answer(ticket, came, status, at, len, nowMs) -> n` | what came of one asked for in `ask`: `came` is 0 whole, 1 too late, 2 broken; the body, or for a refusal the text of `X-Reason` |
| `heard(line, what, at, len, nowMs) -> n` | something on an open line: `what` is 0 for one frame of text, 2 when the line is gone |

`n` is the length of the JSON answer that starts at `out()`, or `-1`. It is good until the next call; so are the bytes a
turn points at. The memory may have grown, so take a new view of it after each call. Addresses are unsigned: read what
`room` and `out` return with `>>> 0`.

`step` returns an answer as `webui/core-shape.json` has it, and `more`. When `more` is false that is all. When it is
true, draw, then call `tick` until a turn's `done` is the answer. A turn is `{ask, drop, wakeMs, done, save, give, stir}`:

- `save` is `{id, changes: [{key, at, len}]}`, with `at` null for a key to remove: store all of them or none, and answer
  with `saved`.
- `give` is `{id, name, type, at, len}`: hand the file to the visitor and answer with `given`.
- `done` is null while the step goes on, its answer when it ends, and true when nothing is under way.
- `ask` is a list of things to do on the network; `do` names each. `ticket` comes back in `answer`, once.
  - `{do: "open", ticket, url, withinMs}`: open a WebSocket. Answered 0, the ticket is the line's number from then on.
  - `{do: "say", line, text}`: send that frame. No answer.
  - `{do: "put", ticket, url, headers, at, len, withinMs}`: `PUT` those bytes. `headers` is a list of pairs.
  - `{do: "get", ticket, url, headers, most, idleMs}`: fetch it; stop past `most` bytes or after `idleMs` without any.
  - `{do: "head", ticket, url, headers, withinMs}`: only the status is wanted.
  - `{do: "post", ticket, url, headers, at, len, most, withinMs}`: `POST` those bytes; stop past `most` bytes. Answer with
    the body whatever the status: a shop and a node say what is wrong in it.
  - `{do: "purse", ticket, chain, moves, whole, from}`: ask the wallet in this browser to send `moves`, a list of `{to, value,
    data}`, `value` in wei. `from`, when it is not null, is the one account that may send them: answer `account` when another is
    connected. With `whole` all of them in one `wallet_sendCalls` with `atomicRequired: true`. Switch to
    `chain` first. Answer 0 with the body `{"sent": ["0x…"]}`, the hashes of transactions; `{"sent": [], "why"}` with
    `refused` when the visitor said no, `chain` when the wallet would not change chain, `account` when another account
    was chosen than the one asked. Answer 1 or 2 when the wallet does not answer.
- `drop` is a list of tickets and lines to give up: close the socket or stop the request. Neither is answered.
- `stir` is true when something shown may have changed by itself: draw again.
- `wakeMs` is when to call `tick` next. On a turn that is done it is when the page locks by itself; the answer that turn
  gives has no step waiting for it. `Stay` with no arguments puts that off: send it when the visitor does something that
  is not a step.

Working on a passcode takes a second and 256 MB and stops the page while it runs, so draw between a step and the tick
after it.

The core works beside the steps: call `tick` once after every step and every `Open`, `more` or not, and go on by `wakeMs`.
A turn's `done` may then be an answer no step waits for: it has `goto`, and the page goes there (money arrived, the page
locked). A save may come on any turn, with a step's answer too; there is one at a time.

Two steps are the page's own: `Start` may carry `"store": {"persisted", "iosTab", "writable"}`, and `StoreSaid` brings the
same later. `Start` may also carry `"zone"`, the minutes this clock is ahead of UTC; times are then said in it, and in UTC
without it, and `"quick"`, whether this browser can unlock with a face or a finger (below). `Start`'s `entry` may carry
`query`, the address's own query, and three links that open a page: `pair`, all of `#pair=…`; `topup`, all of `#topup=…`;
`wallet`, what follows `#wallet=`. They open `agent-link`, `agent-topup` and `agent-wallet`. `Start` may carry `origin`,
this page's own origin, which the link for a wallet's browser is made from, and `phone`. `PurseSaid {here, whole, who}`
says whether there is a wallet in this browser, and on which chains `wallet_getCapabilities` answers `atomic` with
`supported` or `ready`, and which account is connected; send it again when that changes. An answer with `leave` is a web
address to leave for. Nothing the core says was done was done before the browser stored it.

`Lock` is taken while another step waits on the network, and so is locking by itself: the other step ends there and
its answer never comes. Any other step taken meanwhile answers `E_WEB_BUSY`.

An answer with `fault` did not do what was asked. `E_WEB_MEMORY`, `E_WEB_RANDOM` and `E_WEB_STORE` are the browser's;
`E_WEB_NO_PAGE` and `E_WEB_NO_STEP` name what this core does not have.

## Sending a transaction

It goes as the app sends one. What is about to leave is stored first, with its place and its fees, and not a byte leaves
before that save took. A page opened again looks for what it sent before it signs anything: found in a block it is done,
held by a node it waits, known to none it is signed anew in the same place. Turned back, or lost, is believed from two
nodes. One chain sends one transaction at a time. `tx-run.unknown` is no failure: nothing may be pressed but looking again.

`fee-gate` has the order service in `usdc`: an offer is signed after it was stored, and one that got no answer is handed
over again with the same signature. Allow `https://api.cow.fi` in `connect-src`. `state` is `enough` with `gap` not null
when the first of two transactions is covered and the second is not.

**A wallet is asked once.** `pay-address.purse` and `fuel.asked` say where that stands: `idle`, `asking`, `sent`,
`silent`, `refused`, `chain`, `account`. After `sent` or `silent` pressing again is refused until the balances were read
again a minute later, nothing has arrived, and every node says it knows none of the transactions named. This is stored,
so closing the page does not open the way to paying twice.

`fuel` on `pay`, `pay-address`, `pay-batch` and `pay-arrived` is what a buyer brings along for later fees: `usdc` to send,
`eth` it becomes, and on the last three `state`: `due`, `swap`, `left` (not changed; the USDC stays), `ok`. `pl-fuel {on}`
before signing; `fuel-ask`, `fuel-skip`, `fuel-retry` after. It is null where nothing is offered: a chain without the
order service, enough ETH there already, no price to be had. None of it holds the payment up.

## A key for Grok Bot

Three ways to a wallet, and `way` says which: `plug`, one in this browser; `phone`, `agent-open-app` lists the wallets and
`agent-app-go {app}` answers `leave`, the link that opens this page in that wallet's own browser; `scan`, the same link as
a code. The page it opens, `agent-wallet`, needs no wallet here and no passcode. Nothing in the link is believed but what
is asked and the key's address: the amounts are shown before the wallet is asked, a case fee goes only to what the chain
says is an order contract of this standard, with the address it refunds to, and a deposit limit or a fee for a shop's key
only when `funds` already holds for that key and the connected account. The first time a shop's key is made there is
nothing to hold it against, and `first` says so.

The line (`agent-done.line`) holds the key, sealed to the computer that asked for it; it is in an answer only after the
market took the registration. `agent-to-grok` answers `leave` with the line in it.

## A face or a finger

`web-unlock.js` of the family asks the browser. `vault.sealed` is `{id, salt}`, in hex, when there is something to open.

1. `quick-unlock`: `QuickEnable` answers `quick-unlock.busy`; make the credential, then `QuickMade {id, salt, secret}` with
   the 32 numbers of the secret, or `QuickRefused {why}`, `missed` or `no-seal`.
2. `set-security`: `SetQuick {on: true, pin}`; when it answers `ok`, the same as above.
3. `unlock.quick`: `QuickUnlock` answers `unlock.quick-busy`; ask for `vault.sealed`, then `QuickSecret {secret}` or
   `QuickRefused`. What opens nothing is removed: `unlock.quick-gone`.

It opens only what five wrong passcodes have not shut. Nothing this page does removes the credential from the device.

## A site that asks to sign in

`?ask=login&…` and `?ask=prove&…` carry what follows `eravon://login?` and `eravon://prove?`. Hand the query over in
`entry.query` and open `ask-login` or `ask-prove`: it says the site, the account to be proven for, the address and until
when. `web-answer {v: "go"}` signs, `ask-return` answers `leave`; `web-back-site` gives the question up and leaves for
`home` of `site.json`. The way back has to be in `back` of `site.json`, or it is `stranger` and nothing is signed. While a
question waits, `vault.pending` says so, and unlocking leads back to it. To prove an address without a wallet here, offer
restoring only: a new wallet cannot hold that address.

## What the browser keeps

| Key | What is in it |
|---|---|
| `vault` | the address, the passcode's cost and salt, and four sealed parts: the master key under the passcode, the passcode's key under the master key, the words under the master key, the master key under the words |
| `tries` | wrong passcodes in a row; written before a passcode is tried |
| `order/<case id>` | one order file, sealed under the master key |
| `marks` | confirmations signed and handed over, and what a recovery file brought that this version does not know; sealed under the master key |
| `backup` | the last recovery file handed over: its name, time, salt, the orders and the handed confirmations in it |
| `quick` | the master key under what a face or a finger gives, in the family's `web-unlock/1` |
| `sent/<name>` | a transaction that may still be under way: what it does, its place, its fees, its hashes; sealed |
| `fuel/<order>` | a signed offer of USDC for ETH, and what it is for; sealed |
| `topup/<chain>-<key>` | what a Grok Bot key held when its fee was asked for, so the page knows the money when it is opened again; sealed, good for half an hour |
| `later/<case id>` | the later fee chosen with that order, and how far it has come; sealed |
| `asked/<case id>` | what a wallet was asked to send, and what it said; sealed |
| `paper/…` | the files of the evidence lodged here, each sealed |
| `exported` | how many dossiers with a compliance part were made here |
| `prefs` | locking by itself, and whether times are said in UTC |
| `order-way/<case id>` | how far that order has come before it is paid: the file ticked, the receipt handed over, whether it ships, the shop to go back to; sealed under the master key |
| `nodes/<chain>` | the visitor's own nodes on that chain |
| `net-every` | how many seconds between two readings of the orders; 0 reads only when asked |
| `messages` | whether messages are on, the relays and the file servers, sealed under the master key |
| `post/…`, `outbox/…` | each order's messages and the evidence not yet handed over, each part sealed under the master key |
| `ship/<id>`, `ship/auto` | the shipping addresses, and whether the default one goes by itself |
| `order-ship/<case id>` | whether that order is shipped, and which message carried the address by itself |

Clearing removes every key. Other keys the page keeps beside these are its own to remove.

## The recovery file

One JSON document: `v` (`eravon-web-recovery/1`), `kdf` (scrypt, `logN` 18, `r` 8, `p` 1, its salt), `nonce`, `ct`
(XChaCha20-Poly1305, bound to `kdf` and `v`), and `sum`, a SHA-256 over the rest, which tells a damaged file from a wrong
passcode. Inside: `address`, `at`, `entropy` of the twelve words, `orders` with each order file as it was signed, and
`marks`, whose kinds this version keeps as they came. A key made for Grok Bot is a mark `agent-key` (its number, addresses and
networks, not the key itself, which comes from the words), an order signed with it a mark `agent-order`.

It is sealed with the page's own passcode. The passcode's key is kept under the master key, so a new file is made after
an order is signed without asking for the passcode. The settings ask for it all the same.

A file is old when an order, or a confirmation handed over, is not in the last one handed over, or when the passcode was
changed since. A confirmation in `marks` is `{kind: "confirm-handed", case, chain, instance, by, at, sig}`.

## A new screen

1. Name it in `arrive` (`setup.rs`): the state it opens in, or the screen the visitor is sent to instead.
2. Give it its fields in `fields` (`pages.rs`), as `webui/core-shape.json` has them; `tests/shape.rs` holds a copy.
3. Give it an arm for its steps. A step ends in `Go`: done, more work, a save (with what follows when it was stored and
   when it was not), or a file to hand over.
