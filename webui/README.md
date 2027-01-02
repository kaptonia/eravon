# webui: the web buyer's screens

Static files, written by hand: HTML, CSS and plain scripts, with no framework, no bundler and nothing fetched from
elsewhere. A site serves the folder as it is, and the page runs in the visitor's browser. It belongs to no site: names,
logos, nodes and colours come from `site.json`. Signing, checking and reading the chain are done by the core
(Rust, compiled to WebAssembly); the screens draw what the core says and pass on what the visitor does.

The core is the module of `web/eravon-web-module`, packed as `core.wasm` beside `index.html`. Without it the page says that
the program did not load. It has the pages of the Eravon web wallet, of a payment, of the orders, of shipping addresses, of
nodes, relays and file servers, of messages and evidence, of everything a buyer can do with an order after it was paid, and of
signing in to a site, and of a key for the visitor's own Grok Bot, where the site names a market. A page or a step it
does not have says "This part is not open yet" and leads back.

## What is where

| Path | What it is |
|---|---|
| `index.html` | the page; the order of its scripts matters |
| `site.json`, `img/site-logo*.svg` | what a site replaces: data and pictures. The ones here are a sample, "Sample Shop" |
| `css/`, `js/ew.*.js` | the shell: components, motion, words, moving between screens. Nothing here is about Eravon. It is the family's component `web-shell`, see below |
| `js/ew.site.js` | reads `site.json`, and refuses what it does not know |
| `js/ev.product.js` | what the shell needs to know about this product: areas, navigation, names of versions, the link's parameters, defaults of a site |
| `js/ev.host.js` | the module and its calls, in plain values: its seven imports by name, memory, randomness |
| `js/ev.net.js` | the network for the core: questions to nodes and to the site's services, lines to relays, files to and from file servers. One answer to each question; what is given up is closed at once |
| `js/ev.purse.js` | asks the wallet in the page for the core: who pays, on which chain, one transfer or several at once, and what became of it. What it does not know it says so |
| `js/ev.when.js` | the times the core writes in full, said short: today, tomorrow, a day and a month |
| `js/web-unlock.js` | a passkey made and asked for, for unlocking with a face or a finger. ZIKARON's, taken as it is, part of the component `web-unlock` |
| `js/ev.core.js` | works for the core: what this browser keeps, files, time, locking by itself, one page at a time |
| `js/page-store.js` | storage where several changes are kept together or not at all, for one page at a time. Taken as it is; `check/from.json` says from where |
| `js/ew.tap.js` | a press while the screen is still changing goes to the key now at that place; a main or a dangerous key has to be pressed again |
| `js/ew.wallet.js` | the wallet in the page, if there is one (EIP-6963, or `window.ethereum`), and the address it gives when it is asked |
| `img/wallets/`, `LICENSES.txt` | the pictures of seven wallets, and the licences of those and of the mark of Grok Bot. They go with every package |
| `screens/` | the screens, one file for a few of them each |
| `i18n/words.*.js` | the words, one file for each language |
| `core-shape.json` | every page, field, state and step of the core. Not part of a package |
| `check/` | the checks, the sample core and its data. Not part of a package |

## The core

`EW_CORE(ports)` returns `{ snapshot(page), step(name, args, at) }` or a promise of it.

- `snapshot(page)` returns that page at once, as plain data. A page has the name of its screen; `shell` and `vault` are
  read on every screen. `state` is the state to draw, by its whole name (`new-check.filled`).
- `step(name, args, at)` returns an answer or a promise of it. `at` is the screen the step was taken on.
- `lacks(screen)`, which may be missing, says whether the core has no such screen.
- `ports.change(answer?)` is called after a change that no step was waiting for, with an answer if it leads somewhere.
- `ports.broke(error)` says that the core stopped for good.

An answer:

| Field | Meaning |
|---|---|
| `applied`, `ok` | the step was taken; it came out well |
| `goto`, `args`, `how` | the screen to show, with its arguments. The core has it open already. `how`: `push`, `replace` (the screen left is not kept to go back to), `peer` (a sibling), `clear` (nothing is kept), `back` |
| `over` | `{ screen, args }`, the page under a sheet that has changed |
| `toast` | a short message |
| `save` | `{ name, type, bytes }`, a file for the visitor |
| `leave` | an address to leave the page for |
| `hit`, `why` | the answer of a question asked in place: a word is right, why a passcode was refused |
| `absent` | `page`: the core does not have the screen that would be shown. `step`: it does not have the step |
| `fault` | `{ code, detail }`, an error by its name |

Rules:

1. **The core decides what is shown.** An address can name a screen, never a state. If a screen may not be shown now, the
   core answers `Open` with another one.
2. The first step is `Start { site, entry, lang, store, zone, quick, phone }`. `entry` is what the link brought, and `entry.query` is
   the same letter by letter. `zone` is how many minutes the clock is ahead of UTC, `quick` whether this browser can unlock with a
   face or a finger, `phone` whether the page is on a phone or a tablet. Then every arrival at a screen is
   `Open { screen, state, args, by, replace }`, also going back; only a screen named in an answer's `goto` is not asked for.
3. Amounts, times, short addresses and the rows of a code to scan come as text that is ready to show. The screens do no
   sums with them.
4. What a visitor types stays on the screen until a step takes it. Passcodes and words go in as arguments and are in no
   page, except the twelve words while they are shown.
5. Face or fingerprint unlock is offered only when `vault.quick` is not `none`. Steps: `QuickEnable`, `QuickSkip`,
   `QuickUnlock`, `SetQuick`, `DropQuick`. When one of them is taken the page asks the browser and hands on what came; another step
   gives the question up.
6. **Whether a wallet may be asked again is the core's to say.** A key that asks it follows `pay-address.purse` and `fuel.asked`, and
   nothing else.
7. With `site.trading` off the core opens `pay.trading-off` where an order would be placed, and `order.trading-off`
   where an order that is signed and not paid would show its payment address. Nothing else changes.
8. A value the core has not read is empty: no chains, no nodes, `sync.state` is `never`. A screen says "Not read yet" there
   and never fills in a number or a state of its own.
9. On a wide window a list stays beside what was opened from it. For that list the page sends one more `Open` with `by`
   `beside`, after the one for the screen itself. It asks what the list shows now; the visitor stays where they are. The core
   must not take it as the screen the visitor is on, and a step says in `at` where it was taken.

### What the page does for it

`web/README.md` has the module's side. On this side:

- **Imports.** The module may ask for its seven imports and nothing else; one more, one less or another name, and it is
  not started.
- **Randomness.** The page looks at what it is about to hand over. All zeros, or the same as the time before, counts as none.
- **Storage.** The store is `eravon.web`. A save is one transaction; the core hears that it was kept once it is on disk.
  When an identity is first kept, the page asks the browser to keep the data for good, and tells the core the answer.
- **One page at a time.** A second page says "Already open in another tab" and can take over; the one before stops at once
  and forgets the identity. `start.other-tab`, `start.storage-off`, `start.unsupported` and `start.missing` are the page's
  own. `missing` is for a browser that once kept an identity here and has none now: a mark in `localStorage` says so. The
  mark goes when the identity is cleared; the language and the look stay.
- **What the visitor came for.** The page keeps the parameters of the payment link in `sessionStorage`, under
  `eravon.web.asked`, as they stood in the address: no secret is in them. A page that is drawn anew, called back or brought
  back with its tab finds the request there; an address opened fresh without one starts with nothing. Another link takes its
  place. It goes when what was asked for is done, and when the visitor cancels and returns to the site. What is broken counts
  as nothing. The parts are `EW.asked` (`keep`, `read`, `drop`) and, in the product, `entryKeys`, `entryTail` and
  `entryEnds(state)`.
- **What else an address brings.** `?ask=login` and `?ask=prove` with `n`, `x`, `back`, and `a`, `u` for a proof: a site asks
  for a sign-in, or for the proof that an address is the visitor's. `#pair=…&id=…&seat=…&x=…`: Grok Bot asks for a key.
  `#topup=fee|lf|limit&chain=…&key=0x…`, with `&order=0x…` or without: Grok Bot asks for a fee or for money for an order.
  `#wallet=…`: the small page that a wallet's own browser opens, for what the wallet outside has to send. It needs no wallet
  of Eravon and no passcode, and asks nothing before the chain says that the key and that wallet belong together. `Start` hands them on unread, as `entry.query`,
  `entry.pair`, `entry.topup` and `entry.wallet`; the core checks them. The address is cleared of them at once. A core
  that has no such screen leads to "This part is not open yet", and the request is let go.
- **An address that names a screen.** `#/orders` leads to the orders. If the page is locked, the screen is shown after it
  was opened. So a site links to `<the page>/?lang=<language>#/orders`.
- **A wallet in the page.** `EW.walletHere()` says whether there is one: an extension on a computer, or the browser inside a
  wallet on a phone. A key for it is shown only when there is one and the core can ask it. `PurseSaid` tells the core whether
  it is there and on which chains it sends several transfers at once. When a key that asks it is pressed, the wallet first says
  who pays. An answer that says neither yes nor no is handed on as none. Of several wallets in one browser, the first that
  answers is asked.
- **Time.** Before anything that counts as using the page it asks whether it is time to lock, so that a computer that slept
  does not come back open. A press or a key that is no step puts the lock off.
- **Work that takes long.** The page draws first and goes on when the drawing is on the glass.
- **Work beside the steps.** After every step and every `Open`, and when the core says so, the page takes one more turn of
  it. A turn may ask something of the network, give something up, store, hand over a file and say that something moved. All
  turns go through one place. A step that waits for the network ends without an answer when the page locks.
- **Several files.** The core holds one picked file at a time. The page gives it one after another, and one that was refused
  once more at the end, so that the page shows why.

In `core-shape.json`, states are written without the name of their screen (`""` is the screen itself). `?` ends a field
that may be absent, `=a|b` is one of these words, `@name` is one of `types`, and `[x]` is a list. `at` says in which
states a step is offered; `*` is all of them.

## Your site

Take a package, and replace `site.json` and the logos it names. Everything else stays as it is: a site has no script and no
style sheet of its own, and `MANIFEST.txt` covers all that runs. These few files are not in it.

`site.json` is one JSON object. A cell that is not in this table, one that is missing or one of another form stops the page,
and the page names it.

| Cell | What it is |
|---|---|
| `v` | `eravon.web.site/1` |
| `name` | the name: one text, or one for each language, `{ "en": … }` |
| `logo`, `logoDark` | pictures beside the page. `logoDark` may be left out |
| `home`, `support` | where "back to the site" and "help" lead. `support` may be left out |
| `back` | the addresses a link may send the visitor back to: an origin, or an origin with the start of a path. Another one is refused, and the page says so |
| `domain` | the domain the site and this page share, such as `shop.example`. While there is an Eravon web wallet in the browser, the page keeps the cookie `ew=1` for it, so that the site's other pages can offer to pay there. Nothing else is in the cookie; it goes when the visitor clears the data. This page must be on that domain or under it, or the browser drops the cookie. Empty or left out: no cookie |
| `langs` | the languages to offer, of those in `js/ev.product.js` |
| `defaultLang` | the language to begin with. May be left out: then it is the browser's |
| `chains` | the chains you serve, by number. `name`; `rpc`, the nodes: give three or more, run by different people, because a reading is used only when two agree; `logs`, a service that finds an address's events faster, and the core checks what it says (may be empty or left out); `sells`, `false` for a chain that is only read (may be left out) |
| `theme` | `default`, `green`, or your own colour and corner, below |
| `eravon.trading` | `false` takes no new orders: a payment link says so and has no order key, and an order that is signed and not paid shows no address to pay. Everything else works as before, for the visitor's existing orders too |
| `eravon.relays` | relays for messages between buyer, seller and judge, `wss:`. Left empty, the core uses its own; those a visitor adds stay beside them |
| `eravon.market` | the site that Grok Bot works with, such as `https://shop.example`, without a path. Empty or left out: nothing here speaks of a key for Grok Bot |
| `eravon.fileHosts` | where encrypted attachments are kept. As with the relays |
| `eravon.api` | your own services: `receipts` takes a receipt, `orders` gives receipts back, `notifyBind` is your page that turns notifications on, see below. Any of them may be empty |

All addresses but the relays are `https:`. Your own theme is a colour, `#rgb` or `#rrggbb`, once for light and once for
dark, and a corner from `0px` to `24px`. Either may be left out:

    "theme": { "brand": { "light": "#2c6a53", "dark": "#a5d3bf" }, "corner": "13px" }

The colour goes on the main keys and on what is chosen; the page writes on it in black or white, whichever is read better.
Every other colour is the program's. Warnings, errors, addresses to pay, amounts and what was verified read nothing of yours.

### Serving it

Serve the folder from an origin of its own, over HTTPS; over plain HTTP the page does not start. What the page keeps is
kept for the origin, so another page on the same origin could read it. Send these headers with every file:

```
Content-Security-Policy: default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' https: wss:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
X-Content-Type-Options: nosniff
Referrer-Policy: no-referrer
Cache-Control: no-cache
```

`index.html` has the same policy, but for `frame-ancestors`, which works only as a header. The page also refuses to run
inside another page.

`connect-src` lets the page reach any address over HTTPS and WSS, and none over plain HTTP or WS. It has to: a visitor may add
nodes and relays of their own, and a seller or a judge receives messages at relays of their choice, which you cannot know.
What guards the keys is that no script runs but the package's: leave `script-src` as it is, without another origin and without
`'unsafe-inline'`, and keep the other headers.

You may narrow `connect-src` to the addresses you know, as one more wall should a script get in after all. The price: nodes and
relays that a visitor adds do not connect, and messages do not reach a seller or a judge whose relays are not in the list; the
page then says that they cannot be reached. The list needs the origins of the nodes and the log services in `chains`, of the
relays, file hosts and services in `eravon`, and `https://api.cow.fi`, the service that swaps USDC for a fee. This line prints
them, in the folder of `site.json`:

    node -e 'const s=require(process.cwd()+"/site.json"),u=["https://api.cow.fi"];(function f(v,k){if(typeof v=="string"){if(/^(https|wss):/.test(v))u.push(new URL(v).origin)}else for(const x in v)f(v[x],x)})([s.chains,s.eravon]);console.log("connect-src \x27self\x27 "+[...new Set(u)].join(" "))'

For messages add the relays and file servers of `crates/eravon-casepost/src/table.rs`.

Narrowed or not, these services must allow the page's origin (CORS).

### Notifications

The page tells a visitor nothing while it is closed; your site can. With `eravon.api.notifyBind` filled in, Settings >
Notifications has a key that leads to that page of yours. It has to lie under one of the addresses in `back`; with another one
the page says that the site has no notifications.

    https://shop.example/notify/bind?address=0x…&state=<32 hex digits>&back=https%3A%2F%2Feravon.shop.example%2F

`address` is the buyer's address of the Eravon web wallet, in small letters. It is said and not proven: where only its owner may
have the notifications, have them sign in to your site with it, or ask for a proof. When you are done, send the visitor to
`back` with your answer and the same `state`:

    https://eravon.shop.example/?notify=on&state=<the same>      turned on
    https://eravon.shop.example/?notify=no&state=<the same>      not turned on

The page shows "On" from then on, in this browser. It takes an answer once, for a question it asked itself within the last hour;
any other changes nothing. Someone who does not come back is asked again the next time. In another browser the page does not
know that they are on; its key leads to you again, and you may answer `on` at once. Turning them off is done at your site.

## The shell, a component of the family

`FAMILY.md` lists it as `web-shell`. Another web page of the family takes the files as they are and writes what is its own:

| Shell | Own |
|---|---|
| `css/app.css`, `css/motion.css`, `css/tokens.css` | `index.html`, `site.json`, `img/` |
| `js/ew.boot.js`, `ew.core.js`, `ew.host.js`, `ew.i18n.js`, `ew.icons.js`, `ew.motion.js`, `ew.router.js`, `ew.site.js`, `ew.tap.js`, `ew.ui.js`, `ew.wallet.js` | the product's description (here `js/ev.product.js`), the way to its core (`js/ev.host.js`, `ev.net.js`, `ev.core.js`), `screens/`, `i18n/` |

What the shell asks of the description:

- `id`, `title`, `areas`, `nav`, `panes`, `langs`, `themes`, `words`, `sync`, `steps`, `root()`: the page and its parts.
- `siteVersion`, `siteCells`, `coreSite(site)`: what may be in `site.json`, and what of it the core is told.
- `entryKeys` (the parameters an address may bring), `entryTail` (an expression for what may stand behind the `#` and is a
  request, not a screen), `readEntry(parameters, text)` (`text` is the
  same letter by letter), `entryScreen(entry)` (where it leads, or `null`), `entryStops` (states
  that end there), `entryEnds(state)` (whether what was asked for is done). **When a page is opened again, the request comes
  from this tab's `sessionStorage`, under `<id>.web.asked`, and not from the address, which was cleared;** an address that
  brings a new one replaces it.
- `carry(from, args, to)`, which may be missing: what of a screen's arguments goes along when a key leads from it to another one
  (here, which order both are about).
- `lock` (the screen that opens the page; the one asked for follows it).

A state of a screen may have `auto: { step, after }`, a step the page takes by itself; with `direct: true` also when an
address led there. These checks guard the shell: `check/switch.js` (one light ground that slides, no empty picture),
`check/frames.js` (words keep off their frames), `check/theme.js` (a theme hides nothing), `check/tap.js` (presses while the
screen changes), `check/draw.js` (every state, width and language), `check/walk.js` (addresses, going back, locking), and in
`check/run.js` the cells of `site.json`.

## Checks and a package

The core is built from `web/` with cargo (`CARGO` names another one) and the target `wasm32-unknown-unknown`. The checks
need Node 22.7 or later and a Chrome without a window; `CHROME` is its path, otherwise `chrome-headless-shell` is looked
for in `PATH`. They serve the folder on 127.0.0.1 and count any other address asked for as an error.

| Command | What it does |
|---|---|
| `node webui/check/run.js` | the drawings and the walks (Chinese, English, right to left), and: scripts parse, no address outside sample names, no name or mark of others but where it is listed, all languages complete, every cell of `site.json` that is wrong is named, a package twice the same, and what a package says without its core, with half of it, with bad settings, and inside another page; the walks with the core in that package; a return address that is not listed; a step that fails |
| `node webui/check/draw.js` | draws every state in nine situations, three network conditions, three widths, in Chinese and English, and in three of them in the other four languages; presses the keys. Looks for errors, missing words, keys that do nothing, steps and fields that are not in `core-shape.json`, content wider than the window, and keys whose words take three lines |
| `node webui/check/draw.js --shots <folder> --only home.ready --as 390-zh,1280-en-dark` | pictures |
| `node webui/check/walk.js [name] [--lang en]` | goes the whole way through thirty-three tasks by real clicks and typing, at 390 and 1280 px |
| `node webui/check/core.js [name] [--as 390-zh,1280-en]` | the core itself in the page: an identity made, locked, opened, backed up, cleared, brought back in another browser; no randomness, no memory, nothing stored, five wrong passcodes, two pages; a face or a finger, with the authenticator Chrome has for trying it; a site that asks to sign in or for a proof; a site's notifications turned on, refused and not answered. Messages and shipping addresses, with a relay on this computer (`eravon-casepost-stand`, built with cargo; `STAND` names one built already). Looks through what the browser keeps for the words, the passcode, the key and the addresses. `CORE` names a module built elsewhere, `--dir` a package |
| `node webui/check/switch.js` | films a press on another part of an order and on another main page, and looks at every picture: one light ground that slides, words in every one, a bar that does not move |
| `node webui/check/net.js` | `js/ev.net.js` by itself: whole, refused, late, broken, given up |
| `node webui/check/theme.js` | draws with themes that try to hide something, and looks at warnings, errors, addresses, amounts and results |
| `node webui/check/frames.js` | the distance between every frame and the words in it: as a key or box lies, under the pointer, with the focus |
| `node webui/check/serve.js` | an address to try the screens with the sample core: `?scene=` `&net=` `&at=<state>` `&trading=off` |
| `node webui/check/pack.js <empty folder>` | builds the core and writes a package and its `MANIFEST.txt`, the SHA-256 of every file. The core is made by `eravon-web-build` (`web/README.md`), so the same source gives the same bytes wherever it lies |

To check a package after copying it: `shasum -a 256 -c MANIFEST.txt` in its folder. All of it has to be the same, also after
you have put in your own `site.json` and logos.
