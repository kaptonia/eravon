# Changelog

[中文](CHANGELOG.md) | English

## Next version

The web client is attached for the first time: the one in the source of 0.1.7.1 could not send case messages, and this version repairs it.

- **The web client sends messages**: a shipping address, a message and evidence leave when you press Send, and no longer stay at "Sending". Turning case messages on and **Try again** read the chain at once.
- **Turning messages off and on for one order** works in the web client.
- **Order notifications of a website**: where the site has filled in `eravon.api.notifyBind`, **Notifications** in Settings takes you there to turn them on and then says that they are on. Where it has not, the row is grey.
- When a step of the web client leads to another website, the browser no longer asks whether to leave.

### The web client

The web client is a folder of static files that a website puts on a domain of its own. A buyer opens the link the website gives and has an Eravon web wallet in the browser. The seller keeps using the app or the command line.

- **Your key stays in the browser**: the page makes the wallet, encrypts it with your passcode and keeps it in this browser; it is not sent to the website. Signing, checking the product and the judge, and comparing what the nodes answer are done in the browser too.
- **Making it and backing it up**: set a passcode, write down 12 words, then download the recovery file. The recovery file holds your recovery phrase, sealed with the passcode, and the file of each order. A browser may clear its data, so keep the recovery file somewhere else as well, and download it again after each new order you sign.
- **Restoring**: the 12 words alone bring back orders whose case has opened; an order paid but not opened yet needs the recovery file, or the receipt the website kept.
- **Face or fingerprint unlock** can be turned on where the browser and the device support it. It replaces the passcode for unlocking only; showing the recovery phrase, downloading the recovery file, changing the passcode and clearing the data still ask for the passcode.
- **Paying**: check the product, the seller, the judge, the deposit and the windows, choose a judge or a guild, enter a refund address, then sign the order. The payment goes from your own external wallet to the payment address of this order: on a computer with a wallet extension or by scanning a code, on a phone by opening it in your wallet app. The page has you save the order file and hands the receipt to the website before it shows the payment address.
- **Bringing a little extra with the payment**: the extra USDC turns into ETH by itself on arrival and is kept for the fees of later steps, such as confirming or cancelling. On Ethereum mainnet and Base; the buyer can turn it off.
- **After paying**: see the money arrive and the case open, confirm receipt (on chain yourself, or signed and handed to the seller to submit), cancel, take the payment back after it lapses, ask for a refund, accept a settlement, move a case on and collect what is left, all on the page. When a fee is short, send ETH from an external wallet, or swap USDC on Ethereum mainnet and Base.
- **Messages and evidence**: exchange messages and files with the seller and the judge, send a shipping address, submit evidence, export the dossier and the statement, and make a complaint file. Messages arrive only while the page is open.
- **Signing in and proving an address**: a website can ask you to sign in with your Eravon web wallet, or to prove that an address is yours.
- **Moving into the app**: import the same recovery phrase in the Eravon app, then the order files, and carry on there; shipping addresses have to be entered again. The balance of the web wallet can only be seen and used for fees until the wallet is moved into the app; changing the key is done in the app too.
- **Languages**: Chinese, English, Spanish, Arabic, French and Indonesian.
- One browser holds one Eravon web wallet, open in one tab at a time. The web client does not take the app's whole-machine backup; use the recovery phrase.

### Putting the web client on your own site

For whoever wants Eravon payments on their own website. Unpack the web package, replace `site.json` and the logo pictures it names with your own, and leave the other files as they are; no server program is needed. How to fill each cell and which headers to send is in `webui/README.md` in the source.

- **An https domain of its own**: put the whole folder on a dedicated domain or subdomain, with no other pages beside it; another page on the same origin could read what it stores. Over http it does not start.
- **`site.json`**: the website's name and home page, the logo pictures, the addresses a visitor may be sent back to (`back`), the languages, the colour, and the chains and nodes to use. The one in the package is a sample whose addresses do not work. With a cell too many, one missing or one filled in wrongly, the page stops and names it.
- **Chains and nodes**: give each chain three or more nodes run by different people; a reading counts only when two agree. The nodes and the log index must allow web pages of other origins to read them.
- **Receipts**: `api.receipts` takes the receipt once a buyer has signed, and `api.orders` gives it back when the buyer changes devices. Have the app or the command line on the seller's side open the case when it gets a receipt.
- **Taking no more orders**: set `eravon.trading` to `false`, and the page takes no new order and no longer shows the payment address of an order not paid yet; existing orders go on as before.
- **Content security policy**: send `Content-Security-Policy` as a header. Allow `'self'` and `'wasm-unsafe-eval'` in `script-src`; in `connect-src`, allow `https:` and `wss:`, because a buyer may add nodes and relays and the other side chooses its own, and a narrower list cuts them off; and add `frame-ancestors 'none'`, as the page does not work inside another page. The whole line is in `webui/README.md`.
- **Sending buyers in**: to pay, `<the web client>/?e=<what follows e= in the payment link>`, with `&n=`, `&max=`, `&ship=`, `&gas=` and `&back=` if you need them, meaning the same as in the app's call form; to see orders, `<the web client>/#/orders`. The page saying that it was paid is no proof: go by the chain and the receipt.
- **`MANIFEST.txt`** lists the SHA-256 of every file in the package, `site.json` and the logo pictures alone excepted. Run `shasum -a 256 -c MANIFEST.txt` in that folder; all of it should match, also after you have put in your own `site.json`.
- The files of the screens are neither bundled nor minified: what you get is the source.

### A key for Grok Bot

You can give your own Grok Bot a dedicated key, so that it places and follows your orders, answers messages, submits evidence and asks for refunds, or looks after a shop. Your main wallet and its recovery phrase stay with you. It is offered only by a website that works with Grok Bot (`eravon.market` filled in in `site.json`).

- **Making it**: on Grok Bot's cloud computer, install this version's command line for Linux x86_64 (`eravon-<version>-linux-x86_64-musl.tar.gz`) and run `eravon agent-pair`; it gives a link that works for one hour. Open the link in your own browser, enter a refund address in your Eravon web wallet (for a shop, a payout address and a deposit limit) and confirm; then hand back the line the page gives, and it takes it with `eravon agent-import`. The line is encrypted, and only the computer it was paired with can open it.
- **Limits**: refunds and payouts go only to the address you registered, and it signs only on the networks you chose. A buyer's key cannot spend what is in your external wallet, and your own wallet still pays for the goods; a shop's key can only draw deposits into order contracts, up to the deposit limit you gave. Networks can be added, not removed; an address can be changed, for later orders only.
- **Topping up**: when fees, a case fee or the deposit limit run short, Grok Bot gives you a link; the page says what it is for, and you pay it from your external wallet. On Ethereum mainnet and Base it can swap USDC for fees by itself; on other chains you send ETH.
- **Stopping it**: at any time, in the settings of your Eravon web wallet. On every network the key is replaced by a new one that only you have, and the old key stops working at once; the fees left are sent back to you, and you carry on with the open orders. For a shop, the deposit limit is set to 0 as well. A buyer with no open order needs no new key, and only the fees are sent back. When the website does not answer, you can choose not to wait for it and stop the key all the same.
- **Backed up by the same recovery phrase**: restoring on the web page, or importing the same phrase in the app, brings the key back. The app looks for it by itself after an import; when a network could not be read, the identity page names it and offers **Look again**.
- **Please note**: if Grok Bot is tricked, it may confirm receipt early, accept a settlement, or use up the deposit limit and the fees. Anyone who gets hold of the key can change it to their own first, and then it cannot be taken back. Open the link that makes a key only from your own chat with Grok Bot.

### Not verified yet

The web client and the dedicated key have been walked through only in a test setup on one computer: one test chain on that machine, Chrome without a window, a sample website and sample wallets. None of the following has been tried with the real thing; please try with small amounts first.

- **A real Grok Bot**: never tried; the command line stood in for it. For "Back to Grok Bot" only the address was checked, and the app was never opened by it; if it does not open, use "Copy" and paste the text into the chat yourself.
- **A real external wallet**: paying, confirming several steps at once, changing accounts and refusing were all answered by a sample wallet. For "Open in wallet app", only the addresses were checked for MetaMask, OKX, Trust, Bitget, Base, TokenPocket and imToken; whether coming back from a wallet app to the browser loses anything is not known.
- **A real website**: registering a dedicated key, taking and giving back receipts, linking a shop and notifications were answered by a sample website. A website that answers very late was not tried.
- **The real service that swaps for fees, and real relays and file servers**: the web client was connected to stand-ins on the same machine. Bringing extra for fees with a payment and swapping USDC for fees do not work on test networks, so they were not tried there either.
- **Phones, tablets and other browsers**: only Chrome without a window was used; no real phone or tablet, and neither Safari nor Firefox.
- **A real face or fingerprint**: only the virtual authenticator of the browser was used.
- **Several networks at once**: the test setup has one chain. Making a dedicated key on two or three networks, adding a network, and a stop left half done were only looked at on screen.
- **Someone else changing the key first, and a judge replaced by a new draw**: not walked through on chain.
- **Checking the dossier after a refund request** did not get as far as every entry matching; the settled order did.
- **The Spanish, French, Arabic and Indonesian text of the web pages**: some of it has not been read by a native speaker.

## 0.1.7.1

Since 0.1.7.

Preview release: not anchored on chain; after downloading, check it against the checksums only.

In this version: a seller can take several products off sale on chain at once, and a take-down cut short no longer reads as finished; an order can be cancelled from the window when ETH is short; after moving to a new machine or changing the key, earlier case messages can be brought back; and the command line signs for several networks at once and takes a product off sale by its link.

It is marked as a pre-release on the release page; 0.1.7's update check does not offer it unless **Receive preview releases** is on in Settings › About. This version has no Android package, so keep using 0.1.7 on the phone; what changed there is listed under "Android app" below and comes with the next stable release.

**Please try it with small amounts first**: the changes have been walked through only in test setups; see "Not verified yet" below.

### Known issues

- **The web client does not work yet**: it cannot send case messages, and a shipping address stays at "Sending". This version has no web package; please do not put one built from this version's source on a website.

### Upgrading from 0.1.7

- **Install over it; existing data is used as it is**, with no step by hand. There is no data to convert. Export a whole-machine backup in Settings › Local data first.
- **Products taken off sale are no longer listed by default**: one taken down on chain on every chain is put away; to see them, turn on **Show unlisted products** in Settings › Display. Their records and the whole-machine backup keep them.
- **A product on sale that is signed on the older contract and not updated yet** now reads **Older contract · update due**, no longer **Listed**; update it in **Update products**, or publish it again.
- **A product whose take-down was cut short** now reads **Not unlisted**: an older version can still be paid. **Send again** sends only what is left.
- **Messages are numbered again once**: on a restored machine or after a key change, the first read brings back earlier messages and `seq` is numbered anew. If you read on by `--after` on the command line, start again from 0.
- **Do not open the same data with an older version afterwards**: 0.1.7 does not know the addresses and networks registered for a dedicated key and would use it as an ordinary identity; a product whose take-down was cut short still reads as unlisted there.
- **Windows**: install this version's msi over the old one (choose the same scope as for 0.1.7).
- If you write scripts, see "Answers and usage that changed" below.

### The web client and the key for Grok Bot (not released yet)

The source of the web client is in the repository (`web/` and `webui/`), and the command line has the verbs that take a dedicated key. The web client will be attached to the next preview, once it can send messages; a dedicated key is made in the web client, so it has to wait for that too.

### Products

- **Take several products off sale on chain at once**: choose them on the products page and take them down together. Before anything is sent, one confirmation gives every name, the number of transactions and each chain's fees; the page counts them as they go; if it stops part way, it says which did not go and why, and pressing again sends only what is left.
- **A take-down cut short no longer leaves an older version behind**: when a product has older versions, those go first and the current one last, and it reads **Unlisted** only once every version is down. It used to be the other way round: cut short, it read as unlisted while an old link could still be paid.
- **What was not updated no longer reads as listed**: **Update products**, the product page and the notice on the home page give each judge's name and the reason; a judge who has not declared a quote under the new contract is said to be so. **Update failed** stays until the update goes through. A link signed on the older contract takes no new order, and the product page no longer gives its QR code or a key to copy it.
- **Products taken down are put away by default**: turn on **Show unlisted products** to see them; a new version can be published straight from the row. One only hidden on this machine is still listed.
- **For a seller who changed the key**: a take-down on chain sends only for the versions the current key signed, and pays no more fees for old links that no longer work; a product fully taken down during a key change reads as unlisted.
- **A chain cannot be removed while an old link on it can still be paid.**
- No deposit vault set when importing in bulk, a publication or a new signature that did not go through, a link too long for a QR code and a few more now each have a sentence and a next step.

### Orders and payment

- **An order can be cancelled in the window without enough ETH**: on Ethereum and Base, **Cancel order** opens **Not enough ETH for fees**, and the cancelling finishes by itself once USDC has been swapped for the fee. Only the command line could do it before. On other chains it says how much is missing.
- **When the seller opened the case first**, a cancellation says so and that the payment has not moved, no longer that the transaction failed.
- **A payment link can carry the fee for later steps**: a website adds `&gas=` to the call form, and **Pay fees with USDC** in the app starts from the amount the buyer chose there; `&gas=0` starts it off. The buyer can change both. See section 5.13 of the user manual. 0.1.7 and earlier do not know it, and the link opens as usual.
- **Importing an order file** whose chain has not been added, or cannot be added to data in test mode, now says why.
- **Transferring all your ETH**: when an earlier transaction is in the way and the higher price is still not enough to replace it, you are now asked to wait until that one is on chain or the nodes have dropped it. When a transfer of everything is sent again and the balance does not cover the fee now, you are asked to press **All** again.

### Case messages

- **Earlier messages come back after moving to a new machine or changing the key**: the app reads the relays again from when the order was opened, and what comes back stands by the time it was written. Only the last two days came before. What a relay has deleted, what a former judge wrote, and what the other side wrote before changing its key do not come back.
- **It says which place cannot be reached**: when a message was not delivered, whether the directory cannot be reached, so that the other side's relay could not be looked up, or the other side's relay did not take it.
- **One key used in two places**: your own copy that did not reach your own relay is stored there again and said so; before relays are published, those published from the other place are taken in.
- **The messages page no longer scrolls on without end**; a message you have just sent comes into view at once, with the line below it that says where it got to.

### Window

- **The Appearance page in Settings is now Display**: its **Theme** row is now **Appearance**; **Show older versions** is now **Show orders on older contracts** and has moved here from Network, and does not appear when the data holds no order on the earliest test contract.
- **The key that leaves no longer looks like the one that cancels**: on the confirmations for cancelling an order, voiding a transaction and revoking an approval, the leaving key now reads as "Return" or "Back" in English and the like in four more languages; before, Cancel stood beside Cancel order.

### Command line and AI apps

- **A dedicated key** (needs the web client, which is not released yet; see above): new `agent-pair` and `agent-import`. With such a key, the refund, payout and deposit addresses need not be given; when ETH is short and there is USDC, a little is swapped first; when it cannot be, `topup` in the answer says how much is missing and where it goes, with a link to pay it. See section 8 of the user manual.
- **Opening a case and drawing its judge in one run**: with a dedicated key, `seller-watch --send true` and `seller-receipt-paste` wait for the next block and draw the judge before they end.
- **Taking a version down by its link**: `seller-product-revoke --link` takes down the version the link names; its terms are read from the chain, so no record of the product is needed on this machine.
- **Signing for several networks at once**: `--link` of `buyer-order-sign` takes links of one product on up to three networks and makes one receipt.
- **Rebuilding an order from its receipt**: `buyer-import --receipt`.
- **The fee first**: `<seat>-commit` without `--send` also answers the fee and what is missing.
- **Not sending when something new came**: with `--seen`, `message-send` and `message-send-file` send nothing if a message came since, and answer `E_MSG_NEWER`.
- **USDC for fees**: when it covers this step but not the later ones, what this step needs is swapped first, where it used to stop.
- **Listing products taken down**: `seller-settings-unlisted --on` is the switch of the window; `seller-product-list --unlisted true` lists them all this once.

### Answers and usage that changed

Scripts that read these need a change:

- **`seller-product-list`** leaves out products taken down on every chain, with the number left out in `hidden`.
- **`seller-product-list` and `seller-product-show`**: `state` has one more value, `past` (signed on the older contract and not updated yet). For such a product, `link` in `seller-product-show` is empty and `seller-product-qr` answers `E_A1_PAST_LISTING`.
- **`seller-product-updates` and `seller-product-refresh`** no longer answer `done` for what was not updated. A judge with no quote declared under the new contract answers `E_GOODS_QUOTE_FORMER`.
- **`seller-product-revoke`** takes the older versions down first and the current one last; when one does not go, the answer is its reason, `state` stays `unrevoked`, and another run sends only what is left.
- **`<seat>-message-list`**: `seq` is numbered again once when earlier messages come back; `ownCopyOwed` is added when a copy did not reach your own relay. `directoryDown` is a new reason for a message not delivered; it used to be part of `relayDown`.
- **`<seat>-direct-resend`** answers `E_TX_ALL_SHORT` when a transfer of everything does not cover the fee now.
- **`buyer-import`** takes either `--pack` or `--receipt`.

### Android app

This version has no Android package. The two items below, and those above that the phone has too, such as earlier messages and cancelling, come with the next stable release.

- **Fingerprint unlock**: when the stored passcode is incomplete, as after a power loss, the app asks for the passcode; before, it closed at every start.
- **Installing an update**: only the result the system hands back is read, so another app cannot use it to have Eravon open a page.

### Not verified yet

- **The changes to the app and the command line** were walked through only in test setups, not on mainnet.
- **Upgrading from 0.1.7** was not tried separately with data in real use.
- **Consenting to a new payout statement**, **moving ETH back to mainnet**, **Nix**, and **finding ZIKARON folders by itself on Windows**: as in 0.1.7, not walked through in full yet.

## 0.1.7

In this version: the ERAVON standard contract has a new version, on which every order from now on opens, and orders in progress are finished as before; the buyer and the seller can settle without a dispute first; a buyer can keep the shipping addresses in use and send one to the seller, and what is said in a conversation can be hidden from the judge; delivering, refunding, cancelling and the other steps can pay their fees in USDC without ETH; when a transfer of all your ETH does not go on chain, transferring again raises the price and replaces it; every preset chain has four nodes.

**Both the buyer and the seller need this version**: 0.1.6 and earlier do not know the new contract; a payment link on it opens with **The logic contract is not the standard contract** and cannot be paid.

**Sellers approve the deposit again after updating**: on the wallet page, approve it for the new contract, and register the deposit vault again when it is an external address. Until then new orders cannot be opened.

**Please check your delivery notes**: if you delivered an order from the command line while the desktop was open, without going through the desktop, the note of that order may not have been kept. Open those orders and look; where the note is missing, write it down again and keep it. From this version on, what cannot be kept is not sent.

This version has every change up to preview 0.1.6.1 and the fixes made after it.

### The standard contract is updated

The ERAVON standard contract has a new version; every new order from now on opens on the new contract.

- **Orders in progress are not affected**: orders placed before the update stay in the orders table and on the phone, marked **Older contract**, and are paid, opened, delivered, confirmed, cancelled, refunded, drawn, disputed and paid out on the contract they were made on; nothing needs to be moved. An order paid only in part takes no further payment and what was paid can be taken back; an installment whose previous one is paid in full or open can still be paid. A key change registers the orders on the older contract too.
- **What the seller does**: approve the deposit for the new contract, and register the deposit vault again when it is an external address; the wallet page reminds of it. Once the judge has declared a quote under the new contract, products on sale are listed in **Update products** with the reason **The standard contract was updated**, and those with automatic updates are updated by themselves.
- **The allowance left on the older contract** is listed on the wallet page. When an order there still waits to open and the allowance is short, **Adjust allowance** raises it; once its orders are finished, **Revoke approval** takes it back.
- **Old payment links**: a link on the older contract takes no new order. Once the seller has updated the product, the old link opens the new version; until then it says why, and the buyer asks the seller for a new link. For installments under way, the old links of the later ones stay up until the series is done.
- **Candidates**: a judge with no quote declared under the new contract says **This judge has not declared a quote under the new standard contract yet**, and a guild that has not engaged there shows **Not engaged** and is no longer choosable.
- **Consents and revocations registered by call** stay on the original contract; register them again on the new contract for new orders.
- **Show older versions**: this switch in Settings › Network has a new name and covers only the cases on the earliest test contract on Sepolia; it does not appear in a home without such cases.
- An installment that does not follow on from the previous one of its series says so on the order.

### Settling without a dispute first

- **The seller**: while the case is open and not closed yet, **Settle** is among the **Actions** of the order's overview; give the buyer's share and how long the offer runs, and send it. In a dispute it is on the dispute tab as before.
- **The buyer**: the home page and the order list say **Settlement offer received**, and the order has **Accept settlement**, on the desktop and on Android. It first says how much you receive, how much the seller keeps, and that accepting cannot be undone; in a dispute it also says that the dispute ends at once and the litigation fee you put up is returned. An offer past its time cannot be accepted.
- **Offers sent can be looked up**: **Settle proposal** shows the share, when the offer was sent and how long it runs, for offers sent from another computer too. An offer cannot be taken back and only lapses with time; if you send another, the buyer can accept either one until it expires.

### Shipping addresses, and messages hidden from the judge

- **Shipping addresses**: the address book has a **Shipping addresses** tab (buyer seat, desktop and Android) for the addresses you use; the fields follow the country or region chosen. They are encrypted and kept only on this machine. Send one to the seller from the order's overview or from the conversation: the seller sees it whole and can copy each line; the judge sees only that address information was sent. Send again and the new one stands.
- **Send shipping address automatically** (off by default): once on, for an order whose payment link says the goods ship, the default address goes to the seller when the judge accepts, once per order; the payment sheet says which one will go.
- **Hide from the judge**: text and files in the conversation can be for the buyer and the seller only; the judge gets what kind of thing was sent and a fingerprint. In a dispute either party can submit it as evidence, and the judge checks by the fingerprint that nothing was changed. A file the seller sends while delivery is due is hidden by default; what automatic delivery sends is no longer shown to the judge, and arrives with the delivery files if there is a dispute.
- **Submitted evidence is kept encrypted**: the copy kept in the data folder of evidence submitted from a conversation is now encrypted. Folders kept before the update are left as they are.
- **Checked before it is submitted**: when the judge could not verify a record of messages, for example because the sender's message key is not found in public, the reason is shown at once; nothing is submitted and no gas is spent.
- **Messages not fetched before a key change** still arrive after it.
- **The content is in Messages**: the buyer's **Delivery** tab says so only once what the seller sent has arrived.
- **For websites**: the call form can carry `&ship=1` or `&ship=0`, saying whether the goods ship; see section 5.13 of the user manual.
- **With older versions**: 0.1.6 and earlier do not know `&ship=`; the link opens as usual and only whether the goods ship is not shown. The stand-in for a hidden message reads there as a piece of text (what kind of thing was sent, and its fingerprint); no message is lost and no error is shown.
- A backup with shipping addresses needs 0.1.6.1 or later to restore; 0.1.6 and earlier refuse it.

### A whole order without ETH

- **Every step can pay its fee in USDC**: on Ethereum or Base, when confirming receipt, asking for a refund, cancelling, changing keys, paying an old order, delivering, refunding, settling, funding the deposit and so on lack the ETH for the fee, **Not enough ETH for fees** opens with the USDC used and the least ETH you get; **Get ETH and continue** finishes the step by itself once the ETH arrives. On desktop and Android. Command-line verbs that send take `--gasless true`, and the answer lists each swap.
- **Leaving midway**: when you go back or lock during the exchange, it says that the step was not sent and to do it again once the ETH arrives. Paying and publishing go on after you unlock, as before.
- **Open on payment**: when the ETH will not cover the next automatic opening, the home page says so and leads to the swap; it never swaps by itself.
- **No more false "not enough ETH" after a swap**: a node that lags no longer makes you press again.

### Transfers and sending

- **Transferring all your ETH**: on OP Mainnet and Base, when such a transfer does not go on chain, transferring **All** once more raises the price and replaces it instead of being refused every time; a little less goes out. Moving what is left on an old key to the current key after a key change works the same way. A transfer of everything sets aside twice the L1 data fee, and the little left over, usually far below a cent, stays where it is. Sending again from the transaction list still uses the original amount; moving all your ETH between chains, back to mainnet or into WETH does not replace itself yet.
- **The gas limit is estimated on chain**: every transaction takes one and a half times the chain's estimate instead of a fixed number, and is no longer refused because the estimate is large. A later step of a swap or a move between chains is estimated once the step before is on chain; one the chain says would fail stops there, and no fee is spent on it.
- **Nonces**: two nodes that agree are enough to pick the next one, and the others are no longer waited for; a transaction sent from this machine that only one node counts holds its nonce and is not replaced by the next one. Before a transaction is sent again this is checked first: with an earlier nonce empty nothing is sent, and the reason and the way out are shown (send any transaction from the same account on this chain first).
- **"Failed", said by one node, does not count**: when only one node says a transaction was reverted and the others do not answer, it is no longer taken as failed; it reads **The transaction was sent; the result is unknown**. Check it first and do not send it again. Running the same command again, the next check of an order, pressing Pay again and automatic delivery all go by this and send nothing a second time. Two nodes saying so, or a chain with a single node, are as before.
- **"Not there", said by one node, does not count either**: when the others do not answer, nothing is paid again, given up or taken off the record on that word. Records read from a log index node are not part of this; its answer still counts.
  - *Swaps, moves between chains and the transaction list*: one that only one node says was reverted is no longer shown as failed. It stays **In transit**, and no new swap starts until it is settled.
  - *Giving up a transaction on its way*: not while a node still holds it, or when only one node cannot find it; it is not said to have missed the chain either.
  - *Paying again*: paying the same order kept on this machine again, or signing the same installment again, checks first that that order was not paid; when only one node says it was not, nothing is paid or signed. An order paid from an outside wallet, with no record on this machine, is not recognised: check it before paying again. The first payment of a new order is not affected.
  - *Key changes, updating products and the deposit allowance*: when only one node says a seat was never used, its key is not changed yet; when only one node says an order was not paid, that product version is not taken down and the allowance given to the old contract is not taken back.
  - *Settling for the whole amount*: when it cannot be read whether the order can be refunded, an offer giving the buyer 100% is no longer signed. It used to go out, and the seller paid the judge's fee on top.
- **One node refuses and the others do not answer**: this is no longer called a refusal by the chain; the reason shown is that of the node that did not answer. The order is no longer marked **The checks before opening the case did not pass** for it and is checked again next time.
- **Consenting to a new payout statement**: waiting for the result no longer goes through sending, so it cannot send a second transaction; the record is kept even if you lock right after sending.
- **An automatic payment is made once**: a list of transfers under way that finishes reading after the payment is done no longer makes the same link pay again.

### Key changes and identities

- **When a key was not changed, it says where to go**: for a seat whose nodes did not all answer, the preview and the result both name the seat, the chain and where to add a node.
- **What is still on the old key**: after a key change it says on which chain the old key still holds something and how much, and which chains could not be read. The same goes for a change that does not keep the identity.
- **When only one seat changed**: the backup status goes back to **Not backed up**, and **Show recovery phrase** gives the words of that seat's current key. It used to go on saying backed up and could show the old words; if you have changed a key, check the words you wrote down.
- **Deleting an identity** no longer deletes a key that another identity on this machine still uses. When the key of a seat does not come from the recovery phrase kept here, export its key file first; then the identity can be deleted.
- **Identity menu**: for an identity whose key changed, the address at the top left is the one now in use.
- **Opening the other seat for the first time**: **Keep current** keeps the networks you have; picking others no longer replaces the nodes set up for the seat you came from.
- **Joining a Zikaron identity**: the role follows the seat you are on; there is nothing to choose.

### Nodes and reading the chain

- **Four nodes on every preset chain**: Ethereum mainnet, OP Mainnet, Base, Arbitrum and the three test networks each have four; the services added are 1RPC, PublicNode, dRPC and thirdweb. A chain whose nodes you never changed takes them by itself when opened; one you changed is left alone. **Settings › Network** lists them, and you can add and remove nodes there.
- **What a log index gives is used as given**: public nodes are no longer asked a receipt for each record, so an order list or a board with many records reads faster. On a chain with a log index, whether a record is there and which block it is in go by the log index; its content still proves itself by hash and signature, and an order's state and amounts are still read from the contract.
- **No more waiting on a broken node again and again**: a node that does not say its chain ID, because it is limited or out of quota, is asked for it only once in an action. A node that once says it lacks a method is asked again seconds later instead of being set aside for a day.
- **A slow node is no longer refused by mistake**: when one node gives its answer before its chain ID, it is asked for the chain ID there and then.
- **Checking a dossier**: a node that provides call traces but is on another chain is no longer asked, and no longer makes the dossier read as not matching.

### Products

- **A product that was not updated says why**: when an automatic update did not go through, the list says **Update failed** and the product page gives the reason with an **Update products** key; the old version stays on sale, and the mark goes once the update is done. The notice that came back every few minutes is gone.
- **An older version can be taken down alone**: when changed terms went up as a new version and an older one is still on sale, the product page lists each with its price and expiry, and **Unlist** takes down only that one.
- **Told before it changes**: when switching **Use the seller key as the deposit vault** or **Use the seller key as the payout address** makes products on sale sign and list again, it first says how many and about how much gas, and changes nothing until you agree.
- **A short deposit says what is missing**: the bundle page, the publishing sheet, orders and home notices tell balance, allowance and registration apart and say how much is missing.
- **A product taken down stays down**: automatic updates and the batch update no longer sign or list again a product taken down on chain, from another device too. One whose take-down reported an error reads **Not unlisted** and is left out of the batch.
- **Units delivered automatically**: when a product changes from the same content for every order to one unit each, orders still waiting count among the units, so none is oversold.

### Orders and conversations

- **The seller confirms before a case opens**: **Open the case now** first says that the deposit is locked in the contract and that this cannot be undone; press again to send.
- **Confirm refund** says the seller pays the judge's fee; it used to say, wrongly, that the fee came out of the buyer's share.
- **Refund tiers say when they apply**: the pay page shows the seller's condition under each tier, on desktop and Android.
- **While you stay on one order**, the other orders and the home page go on updating every minute.
- **Paste receipt**: a receipt put in the box while the one before is still being handled is no longer lost.
- **The conversation follows the order**: going from one order to another no longer carries over the conversation and the messages picked; pressing another order's notice opens that order.
- **When no relay took your settings**, it says so and names each one and why; do the same again to send them once more.
- **What is known of an order no longer goes back to an older reading**; the counts of active and finished orders match the list.
- **Orders**: a delivery is one line in the home activity; when the other party has changed keys there is a **Current address** line; you can go back to the list while an order opens. An order link opened over an unsaved product asks about the draft first, then opens the order.
- **Case messages**: a key no longer in office is refused on **Everyone**, and nothing is kept; a notice that receiving was closed or reopened can be sent again with **Resend** when it did not arrive. When the key was changed again on another device, sending a message says that the one here is no longer current.
- **Statements**: the deposit is listed once, on the row of the opening, and the buyer's payment no longer includes it.
- **Files you receive are marked as from outside**: files kept from case messages, and what the other party wrote in evidence and dossiers you export, carry the system's mark, so macOS or Windows checks them on opening as it does a download; on Linux they are not executable.

### Window

- The **Command line signature request** card stays until the work is done: once you agree it says it is under way, and then that it is done, or that it did not complete and why.
- Before **With a credential** is turned off, it says how many program keys are voided with it.
- **Locked again after the right passcode**: locking while a payment or a sync is still finishing and unlocking right away no longer locks the app again, and what was being saved is saved in full.
- The small words of the side bar are one shade darker; the choices for how long a settlement offer runs are whole in every language; amounts of products have thousands separators.

### Command line and AI apps

- **Claude and other AI apps can use every tool**: 53 tools that read were refused before, because a parameter was listed twice. Each parameter says what it is and what it takes; without `now` this machine's clock is used; on connecting, the order in which to use the tools is given.
- **Kept first, then sent**: while the desktop is open, a command that must keep something here and does not go through the desktop (delivering, submitting evidence, listing and unlisting, changing keys, opening and cancelling an order and the like) answers `E_STORE_LOCKED` at once and signs and sends nothing. Add `--desktop` to have the desktop do it, or quit the desktop first. What needs nothing kept, such as paying and confirming, is sent as before.
- **Cut off right after paying**: `buyer-show` and `buyer-list` carry the text of the receipt, to hand to the seller again; an order that expired and was returned says how much was paid and whether it came back.
- **A buyer looking up an order** is told that what was delivered is in the messages, whether the shipping address was sent, and which verb comes next.
- **A seller looking up an order**: `seller-order-show`, `seller-order-list` and the quote of a settlement list the offers already sent that still wait for the buyer.
- **Only the order you ask about is read**: asking for the messages of one order reads that one alone, and pasting a receipt no longer reads the whole order list again. Messages and evidence of other orders still to be sent go with `<seat>-message-inbox`, or while the desktop is open.
- **New verbs**: `buyer-shipto-list`, `-show`, `-add`, `-edit`, `-remove`, `-auto` and `-send`. `message-send` and `message-send-file` take `--hidden`; `terms-export` takes `--logic`; `buyer-order-label` works without the desktop too.
- **Nodes**: with the desktop closed, `--endpoint`, `--table`, `--roots` and `--proxy` now work for the verbs the desktop otherwise runs too (`wallet-balance` still takes neither of the first two; the nodes given are used for their one chain); with the desktop open its own nodes answer, and a flag it would not use is refused `E_ARGS` with the way out.
- **Signing in to a site**: while a program key is on, `login-sign` is signed at once, without approval on the desktop; `address-prove` still asks a person.
- **A first key in test mode**: `<seat>-vault-init --test-mode on` puts both seats on the test networks.

### Answers and usage that changed

Scripts that read these need a change:

- **Reverted, said by one node only**: `E_V_UNCONFIRMED` (exit code 3); it was `E_V_REVERTED` (exit code 1). Giving up a transaction on its way answers `E_WATCH_NOT_VOID` or `E_CHAIN_UNREAD`; paying the same order again, `E_CHAIN_UNREAD`, `E_P3_SERIES_SAME` or `E_ORDER_ID_HELD`; a key change, `E_V_ROTATE_UNSURE` with the command that adds a node.
- **One node refuses and the others do not answer**: `E_CHAIN_TRANSPORT` or `E_CHAIN_ENDPOINT` (exit code 4); it was `E_CHAIN_EXECUTION` (exit code 1). What that node said is in `detail`.
- **Answers of a send**: `gasSource` is new (`estimate`, `given`, `record`, `fallback`). For a transfer of all your ETH, `amount` is what went; a price still too low to replace the earlier one answers `E_SEND_IN_THE_WAY` with the transaction in the way in `tx`, and running the same command again raises the price again. An empty earlier nonce answers `E_NONCE_GAP`.
- **`buyer-order-sign`** signs only the version `buyer-open` last showed; when the seller has published another since, it answers `E_ORDER_REVISED` and signs nothing.
- **`buyer-pay`**: its payments are kept in this machine's transaction list; when the budget address already holds enough for the order it does not pay again (`E_V_STATE`).
- **`buyer-show`**: `detail.delivery` no longer has `files` and `note`; it answers `done`, `at`, `tx`, `inMessages` and `say`; `shipTo`, `receipt` and `payment` are new. Each row of `buyer-list` also has `shipTo`, `payment` and `offerUntil`.
- **`buyer-open`**: `rungs` has a new member, `note`.
- **`seller-receipt-paste`**: `sentFor` is new (`open` for the opening, `return` for a return to the buyer); the `--endpoint` or `--table` given is used on the chain of the receipt's product.
- **`<seat>-expire`**: an order whose case was opened is refused `E_OPEN_OPENED` and gets no transaction; to collect or move on after a deadline use `<seat>-advance`.
- **`seller-claim`**: `detail` tells apart a judge not drawn yet, one who has not accepted yet and one who did not accept in time. A delivery sent whose record could not be kept here answers `E_LOCAL_AFTER_SEND` with the whole manifest and the note in `unkept`; `<seat>-commit` does the same.
- **A product not signed again**: `seller-product-refresh` and the like answer the real reason; `E_RELIST_NONE` only means that nothing needs an update. One whose take-down reported an error is updated only when named with `--id`.
- **`seller-product-publish --bundle`** given a product's own cell as well, such as `--price` or `--max-count`, answers `E_ARGS` and says where to change it; before, it was taken and not used.
- **`seller-product-save`, `seller-product-publish`**: `depositShort` has a new member, `lacks`.
- **`seller-fund-check`**: `former` is new (the allowance and binding left on the older contract; `null` where it could not be read). `seller-fund-setup` with the older contract's `--logic`: `--amount 0` takes that allowance back and an amount sets it; while an order there still needs it, taking it back is refused `E_P7_FORMER_OWED`.
- **`seller-order-list --tab`**: the installments of one sale count together and go to `done` once every one has ended.
- **`seller-statement-export`**: the deposit is on the `init` row alone; a `fund` row holds only what the buyer paid.
- **`<seat>-vault-rotate`**: `unswept` also lists the chains where the old key still holds something, and `unsweptWhy` gives the address and how much (`E_V_ROTATE_HELD`).
- **`message-evidence`**: no longer answers `folder` nor each file's `file`; give `--out` for the files. A sender's message key not found in public answers `E_MSG_TRANSCRIPT_UNBOUND`.
- **`message-lines`, `message-list`**: without the desktop the members are read each time; when they cannot be, `membersRead` is `false` and the list kept from last time is not given.
- **`settings-messages`, and adding or removing a relay or a file server**: refused when none took it (`E_MSG_RELAY_DOWN` or `E_MSG_RELAY_REFUSED`); the setting is kept on this machine, and each one has `why`.
- **`--gasless true`**: when the fee is short on a chain other than Ethereum and Base it answers `E_GL_CHAIN` and signs nothing.
- **"With a credential" on and the desktop open**: transfers, swaps and the other wallet commands answer `E_CREDENTIAL_DESKTOP_HOLDS`, as the other commands do.
- **Joining a Zikaron identity**: a `--role` that does not fit the verb is refused.
- **`message-status --check true`** given `--proxy` and the like while the desktop is open is refused `E_ARGS`.
- **A read of several chains that was not complete** also answers `downToken`; `seller-direct-check`, `seller-direct-resend` and `seller-direct-give-up` given an order's transaction name the order and the verb to use.
- **`seller-watch --terms`** works out the budget address by the contract named in the terms.

### Upgrading from 0.1.6

- **Install over it; existing data is used as it is**, with no step by hand; from 0.1.6.1 too. Export a whole-machine backup in **Settings › Local data** first.
- On opening old data: the standard contract kept in the settings for each chain changes from the old contract to the new one, and a contract you entered yourself stays as it is; a chain whose nodes you never changed takes the four factory nodes, and one you changed is left alone.
- **Sellers**: approve the deposit for the new contract on the wallet page; until then new orders cannot be opened. Products on sale with automatic updates on list themselves again and spend gas once the judge has declared a quote under the new contract; to stop it, turn the switch off on the product edit page.
- **Do not open the same data with an older version afterwards**: 0.1.6 does not know the records of shipping addresses and cannot handle orders on the new contract; 0.1.6.1 drops two new fields when it saves the settings of automatic delivery.
- **Windows**: install this version's msi over the old one, choosing the same scope as before.
- **Android**: install over the old one (version code 10701, above 0.1.6's 10601 and 0.1.6.1's 10602; it must be signed with the same key).

### Not verified yet

- **Mainnet**: nothing this version changes has been walked through on mainnet yet; try it with a small amount first. Whole orders on the new contract, settling without a dispute, shipping addresses and hidden messages, key changes, and finishing the orders 0.1.6 left behind have worked on public test networks, in builds made before this version was final.
- **These were walked through only in a test environment on one machine**:
  - **Replacing a transfer of all your ETH**: checked against simulated nodes; none was sent on OP Mainnet or Base.
  - **Paying the fees of the other steps in USDC**: not checked against the live CoW Protocol service.
  - **Adjusting the allowance on the older contract**, and the sentence the result now has when a key was not changed.
- **Android**: shipping addresses, conversations and the payment sheet were looked at only on an emulator, not on a phone; the other screens changed here, such as accepting a settlement, have not been looked at. Scanning is checked only with a picture chosen from the album, not with the camera.
- **The mark on files you receive**: not yet looked at by opening one on Windows or Linux.
- **Consenting to a new payout statement** (`eravon://consent`), **back to mainnet**, **Nix** and **finding ZIKARON's folder by itself on Windows**: as in 0.1.6, not yet walked through in full.
- **Upgrading from an older version**: data written by 0.1.6 was opened in homes on test networks; it was not tested with data in real use.

## 0.1.6.1

Since 0.1.6.

Preview: not on chain; after downloading, only the checksum is checked.

In this version: the ERAVON standard contract has a new version, on which every order from now on opens, and orders in progress are finished as before; a buyer can keep the shipping addresses in use and send one to the seller, and what is said in a conversation can be hidden from the judge; delivering, refunding, cancelling and the other steps can pay their fees in USDC without ETH; when only one node says a transaction failed or an order was not paid, nothing is paid again on that word. The Android package comes with this version.

**Both the buyer and the seller need this version**: 0.1.6 and earlier do not know the new contract; a payment link on it opens with **The logic contract is not the standard contract** and cannot be paid.

### The standard contract is updated

The ERAVON standard contract has a new version; every new order from now on opens on the new contract.

- **Orders in progress are not affected**: orders placed before the update stay in the orders table and on the phone, marked **Older contract**, and are paid, opened, delivered, confirmed, cancelled, refunded, drawn, disputed and paid out on the contract they were made on; nothing needs to be moved. An order paid only in part takes no further payment and what was paid can be taken back; an installment whose previous one is paid in full or open can still be paid. A key change registers the orders on the older contract too.
- **What the seller does**: approve the deposit for the new contract, and register the deposit vault again when it is an external address; the wallet page reminds of it. Once the judge has declared a quote under the new contract, products on sale are listed in **Update products** with the reason **The standard contract was updated**, and those with automatic updates are updated by themselves. The allowance left on the older contract is listed on the wallet page and can be taken back with **Revoke approval** once its orders are finished.
- **Old payment links**: a link on the older contract takes no new order. Once the seller has updated the product, the old link opens the new version; until then it says why, and the buyer asks the seller for a new link. For installments under way, the old links of the later ones stay up until the series is done.
- **Candidates**: a judge with no quote declared under the new contract says **This judge has not declared a quote under the new standard contract yet**, and a guild that has not engaged there shows **Not engaged** and is no longer choosable.
- **Consents and revocations registered by call** stay on the original contract; register them again on the new contract for new orders.
- **Show older versions**: the "Show past contracts" switch has a new name and covers only the cases on the earliest test contract on Sepolia; it does not appear in a home without such cases.
- **Signing on the command line**: `buyer-order-sign` signs only the version `buyer-open` last showed. When the seller has published another since, it stops, names the new version and signs nothing (`E_ORDER_REVISED`); open it with `buyer-open`, then sign.
- **Command line**: `terms-export` takes `--logic`; `seller-fund-check` also answers `former` (the allowance and binding left on the older contract); `seller-fund-setup` with the older contract's `--logic` and `--amount 0` takes that allowance back.
- An installment that does not follow on from the previous one of its series says so on the order.

### Shipping addresses, and messages hidden from the judge

- **Shipping addresses**: the address book has a **Shipping addresses** tab (buyer seat, desktop and Android) for the addresses you use; the fields follow the country or region chosen. They are encrypted and kept only on this machine. Send one to the seller from the order's overview or from the conversation: the seller sees it whole and can copy each line; the judge sees only that address information was sent. Send again and the new one stands.
- **Send shipping address automatically** (off by default): once on, for an order whose payment link says the goods ship, the default address goes to the seller when the judge accepts, once per order; the payment sheet says which one will go.
- **Hide from the judge**: text and files in the conversation can be for the buyer and the seller only; the judge gets what kind of thing was sent and a fingerprint. In a dispute either party can submit it as evidence, and the judge checks by the fingerprint that nothing was changed. A file the seller sends while delivery is due is hidden by default; what automatic delivery sends is no longer shown to the judge, and arrives with the delivery files if there is a dispute.
- **Submitted evidence is kept encrypted**: the copy kept in the data folder of evidence submitted from a conversation is now encrypted; for a readable one, submit from the command line with `--out` and a folder. Folders kept before the update are left as they are.
- **The content is in Messages**: the buyer's **Delivery** tab says so only once what the seller sent has arrived.
- **For websites**: the call form can carry `&ship=1` or `&ship=0`, saying whether the goods ship; see section 5.13 of the user manual.
- **Command line**: new `buyer-shipto-list`, `-show`, `-add`, `-edit`, `-remove`, `-auto` and `-send`; `message-send` and `message-send-file` take `--hidden`; `message-evidence` no longer answers `folder` nor each file's `file`; give `--out` for the files.
- **With older versions**: 0.1.6 and earlier do not know `&ship=`; the link opens as usual and only whether the goods ship is not shown. The stand-in for a hidden message reads there as a piece of text (what kind of thing was sent, and its fingerprint); no message is lost and no error is shown.
- A backup with shipping addresses needs 0.1.6.1 or later to restore; 0.1.6 and earlier refuse it.

### Other changes

- **A whole order without ETH**: on Ethereum or Base, when confirming receipt, asking for a refund, cancelling, changing keys, paying an old order, delivering, refunding, settling, funding the deposit and so on lack the ETH for the fee, **Not enough ETH for fees** opens with the USDC used and the least ETH you get; **Get ETH and continue** finishes the step by itself once the ETH arrives. On desktop and Android. Command-line verbs that send take `--gasless true`, and the answer lists each swap.
- **Open on payment**: when the ETH will not cover the next automatic opening, the home page says so and leads to the swap; it never swaps by itself.
- **No more false "not enough ETH" after a swap**: a node that lags no longer makes you press again.
- **Identities with a changed key**: the identity menu at the top left shows the address now in use; it used to show the old one.
- **Joining a Zikaron identity**: the role follows the seat you are on, the seller seat signing as seller and the buyer seat as buyer; there is nothing to choose. The command line is the same, and a `--role` that does not fit the verb is refused.
- **A short deposit says what is missing**: the bundle page, the publishing sheet, orders and home notices tell balance, allowance and registration apart and say how much is missing; a short allowance used to read only "deposit is short", with the whole amount given as the gap. `depositShort` in `seller-product-save` and `seller-product-publish` has a new member, `lacks`.
- **Consenting to a new payout statement**: waiting for the result no longer goes through sending, so it cannot send a second transaction; the record is kept even if you lock right after sending.
- **Nonces are checked before a transaction is sent again**: when an earlier transaction nonce is empty, a later transaction cannot go on chain. Payments, transfers, swaps, deliveries and the rest now check first when they are sent again; with an earlier nonce empty nothing is sent, and the reason and the way out are shown (send any transaction from the same account on this chain first). The command line answers `E_NONCE_GAP`. Before, only opening an order and raising its fee were checked.
- **How the next nonce is picked**: two nodes that agree are enough and the others are no longer waited for; a transaction sent from this machine that only one node counts holds its nonce and is not replaced by the next one; with a single node, each send reads once more. When checking for an empty nonce, a node that counts transactions waiting behind it no longer hides it; when a node cannot be read, the transaction is sent as usual.
- **Locked again after the right passcode**: locking while a payment or a sync is still finishing and unlocking right away no longer locks the app again, and what was being saved is saved in full.
- **"Failed", said by one node, does not count**: when only one node says a transaction was reverted and the others do not answer, it is no longer taken as failed; it reads **The transaction was sent; the result is unknown**. Check it first and do not send it again. The command line answers `E_V_UNCONFIRMED` (exit 3; `E_V_REVERTED`, exit 1, before). Running the same command again, the next check of an order, checking a transaction on its way, pressing Pay again and automatic delivery all go by this: the record is kept and nothing is sent a second time; the activity on the home page also says the result is unknown. A product already sent to be published is no longer published again, with its fee paid again, when one node alone cannot find it or while a node still holds it waiting for a block. Two nodes saying so, or a chain with a single node, are as before.
- **"Not there", said by one node, does not count either**: when the others do not answer, nothing is paid again, given up or taken off the record on that word. Two nodes saying so, or a chain with a single node, are as before. Records read from a log index node are not part of this; its answer still counts.
  - *Swaps, moves between chains and the transaction list*: one that only one node says was reverted is no longer shown as failed. It stays **In transit**, and no new swap starts until it is settled; the transaction list leaves its result open and reads it again on the next refresh.
  - *Giving up a transaction on its way*: not while a node still holds it, or when only one node cannot find it; it is not said to have missed the chain either. The command line answers `E_WATCH_NOT_VOID` or `E_CHAIN_UNREAD`.
  - *Gas-free swaps*: past the expiry, an order that only one node shows no trade of is not said to have expired. With the factory settings of Ethereum and Base the trade is looked up on a log index node, whose answer still counts.
  - *An approval left standing*: when only one node says the allowance is 0, the row with **Continue swap** stays, and **Revoke approval** does not take it as already revoked (`E_CHAIN_UNREAD` on the command line).
  - *Paying twice*: paying the same order kept on this machine again (paid from here before, or brought from another device), signing the same installment again, placing an order whose opening deadline is the moment the offer ends, and giving `--id` an older order's number all check first that that order was not paid. When only one node says it was not, nothing is paid, signed or written over; the command line answers `E_CHAIN_UNREAD`, `E_P3_SERIES_SAME` or `E_ORDER_ID_HELD`. The same goes for `buyer-pay` on the command line, whose payments are now kept in this machine's transaction list; when the budget address already holds enough for the order it does not pay again (`E_V_STATE`). An order paid from an outside wallet, with no record on this machine, is not recognised: check it before paying again. Apart from these, the first payment of a new order is not affected and goes through with one node answering.
  - *Changing keys*: when only one node says a seat was never used, its key is not changed yet (`E_V_ROTATE_UNSURE` on the command line); when only one node says an order was not paid, its product version is not taken down, and a buyer's order is still listed among those handed to the new key, with a note that it was not read (`casesUnread`).
  - *Updating products and the deposit allowance*: when only one node says an order of the old version was not paid, updating a product or a bundle does not take the old version down, and the deposit allowance given to the old contract is not taken back (`E_P7_FORMER_OWED` on the command line).
  - *Settling for the whole amount*: when it cannot be read whether the order can be refunded, an offer giving the buyer 100% is no longer signed, and the reason is shown. It used to go out, and the seller paid the judge's fee on top.
- **One node refuses and the others do not answer**: when estimating fees, sending, and checking before a case is opened, this is no longer called a refusal by the chain; the reason shown is that of the node that did not answer. The order is no longer marked **The checks before opening the case did not pass** for it and is checked again next time. The command line answers `E_CHAIN_TRANSPORT` or `E_CHAIN_ENDPOINT` (exit 4; `E_CHAIN_EXECUTION`, exit 1, before), with what that node said in `detail`.
- **Checking a dossier**: a node that provides call traces but is on another chain is no longer asked, and no longer makes the dossier read as not matching.
- **A product taken down stays down**: automatic updates and the batch update no longer sign or list again a product taken down on chain, from another device too, even when a new version was waiting to go up; this machine's state is corrected by the refresh, and when it cannot be told, nothing is sent this time. One whose take-down reported an error reads **Not unlisted** and is left out of the batch; on the command line it is updated only when named with `--id`.
- **Files you receive are marked as from outside**: files kept from case messages, and what the other party wrote in evidence and dossiers you export (the zip too), carry the system's mark, so macOS or Windows checks them on opening as it does a download; on Linux they are not executable.
- **Refund tiers say when they apply**: the pay page shows the seller's condition under each tier, on desktop and Android; `rungs` in `buyer-open` has a new member, `note`.
- **Orders**: a delivery is one line in the home activity; when the other party has changed keys there is a **Current address** line; when the content was sent in the messages, the **Delivery** tab says **The content is in Messages** and leads there; an order on an older contract says **Older contract** in its title.
- **Case messages**: a key no longer in office is refused on **Everyone**, and nothing is kept; a notice that receiving was closed or reopened can be sent again with **Resend** when it did not arrive.
- **Back works while an order opens**: go back to the list while waiting, and the result no longer pulls the page back or says the order was not found. An order link opened over an unsaved product asks about the draft first, then opens the order.
- **A slow node is no longer refused by mistake**: when one node gives its answer before its chain ID, it is asked for the chain ID there and then instead of the page saying nothing was read.
- **Nodes on the command line**: with the desktop closed, `--endpoint`, `--table`, `--roots` and `--proxy` now work for the verbs the desktop otherwise runs too (`wallet-balance` still takes neither of the first two; the nodes given are used for their one chain); with the desktop open its own nodes answer, and a flag it would not use is refused `E_ARGS` with the way out.
- **Signing in to a site from the command line**: while a program key is on, `login-sign` is signed at once, without approval on the desktop; `address-prove` still asks a person.
- **Command-line answers**: a read of several chains that was not complete also answers `downToken`; `seller-direct-check`, `seller-direct-resend` and `seller-direct-give-up` given an order's transaction name the order and the verb to use.

### Upgrading from 0.1.6

- **Install over it; existing data is used as it is**, with no step by hand. Export a whole-machine backup in **Settings › Local data** first.
- On opening old data, the standard contract kept in the settings for each chain changes from the old contract to the new one; a contract you entered yourself stays as it is.
- **Sellers**: approve the deposit for the new contract on the wallet page; until then new orders cannot be opened. Products on sale with automatic updates on list themselves again and spend gas once the judge has declared a quote under the new contract; to stop it, turn the switch off on the product edit page.
- **Do not open the same data with an older version afterwards**: 0.1.6 does not know the records of shipping addresses and cannot handle orders on the new contract.
- **Windows**: install this version's msi over the old one, choosing the same scope as for 0.1.6.
- **Android**: install over the old one (version code 10602, above 0.1.6's 10601; it must be signed with the same key).

### Not verified yet

- **What this version changes was walked through only in a test environment on one machine, not on a public test network or on mainnet; try it with a small amount first**:
  - **The new standard contract**: it is deployed on the chains above, but no order has been taken from start to finish on it on a public test network or on mainnet; finishing orders on the older contract after the update was also walked through only on that machine.
  - **Reading the chain and sending**: how the next nonce is picked, the check for an empty nonce, and the places where nothing is paid again on one node's word.
  - **Shipping addresses and messages hidden from the judge**: not yet sent through the public relays and file servers.
  - **Paying the fees of the other steps in USDC**: not checked against the live CoW Protocol service.
- **Android**: shipping addresses, conversations and the payment sheet were looked at only on an emulator, not on a phone; the other screens changed here, such as the mark of an order on an older contract and the notices of an unknown result, have not been looked at. Scanning is checked only with a picture chosen from the album, not with the camera.
- **The mark on files you receive**: not yet looked at by opening one on Windows or Linux.
- **Consenting to a new payout statement** (`eravon://consent`), **back to mainnet**, **Nix** and **finding ZIKARON's folder by itself on Windows**: as in 0.1.6, not yet walked through in full.
- **Upgrading from 0.1.6**: data written by the older version was opened in a test environment; it was not tested with data in real use.

## 0.1.6

In this version: without ETH, fees can be paid in USDC to finish paying and publishing; a website's product bundle can update the products you already sell; products on sale update themselves when a judge changes the covenant; digital products can be delivered automatically; after a buyer pays, the seller opens the case with one click from the website; one payment link can buy several at once; case messages are kept the moment you press send and arrive at once; Android gains four languages.

After a seller changes the key, product links sent out before that can no longer be paid.

This version has every change up to preview 0.1.5.2 and the fixes made after it.

### Paying and publishing without ETH

- **Paying**: on Ethereum or Base, when there is not enough ETH for fees, the confirmation card has one more line, **Pay fees with USDC**, on by default. One press on **Pay** turns a little USDC into ETH first, through the outside service CoW Protocol, and pays once that is filled. The card shows the USDC used, the service fee, the least ETH you get and the most you can spend in total; the amount of ETH can be changed. On the desktop and on Android.
- **Publishing**: the confirmation sheets for publishing, updating a product bundle, taking down and renewing have the same line, and each chain is handled on its own. Only the USDC in the wallet is used; the deposit vault is not touched.
- **Closed halfway**: open Eravon again and unlock, and it goes on from there, without exchanging twice and without paying or publishing twice. After more than an hour it does not pay or publish by itself; press once more.
- **When the exchange fails**: if it expires unfilled or is refused, nothing is paid or published and the reason is shown. Try again, or turn the line off and use your own ETH.
- **OP Mainnet** is not supported; when ETH is short there, the ways to get ETH and move it are shown as before.

### Product bundles

- **Import a product bundle**: the Products page's main key is now **Import product bundle** (with **New product** beside it), and a bundle can be dropped on the page. A preview comes first: the site it came from, its fingerprint, each product's price, deadlines, ladder, images and description, each judge's fees and the deposit on each chain, and the judges the bundle adds; anything missing is listed with where to fix it. **Keep as drafts**, or publish to each chain; installments go in order, and a bundle partly published has **Publish the rest**.
- **Updating products**: when the website numbers its products, importing its bundle again updates those products instead of making new ones. The bundle page lists updates, new products, take-downs and how many have no change, with old and new values side by side; variants the website has withdrawn are taken down by default, and each can be turned off.
- **Publishing updates**: everything is signed first, then each new version goes up and its old one comes down. If one fails it stops, says which, and can go on from there. An old version with a paid order not yet opened is left up. When publishing to several chains, one that fails does not hold up the others; the chain that stopped has **Publish** on the product page, to go on from there.
- **Restocking, renewing and putting back on sale**: when a product in the bundle has changed, its orders left are counted afresh from the bundle, and importing the same bundle again never brings back what was sold. A product that has ended or ends within 7 days can be renewed with nothing changed. One you took down yourself can be turned back on from the bundle page; it is off by default.
- **Only the fees on screen are signed**: publishing signs the fees the page showed; if a judge changed the quote after the page opened, nothing is signed, and the page says the fees changed and shows the old fee.
- **Where a judge came from**: a judge added from a product bundle shows on the candidate table which site it came from, with the fingerprint on hover.
- **Up to 64 products in a bundle** when the website uses the new bundle format (the old format still holds 16). Bundles in the old format import as before; the previews up to 0.1.5.2 cannot import the new format.
- **Command line**: new verb `seller-product-import` (`--dry-run true` previews only; the answer says for each product whether it is new, updated, unchanged or to be taken down; `--keep` leaves one on sale, and `--relist` puts one you took down back); `seller-product-publish --bundle <fingerprint>` publishes a whole bundle.

### Products update themselves

- **Relisted when a judge changes the covenant**: on the seller seat's timed refresh, with or without the Products page open, the client checks whether the chosen judges and guilds changed their covenant or quote, whether payment links are about to expire, and whether the payout or deposit address changed; any of these calls for re-signing. Notifications show one line per reason and open the **Update products** page.
- **Update products page**: lists the products on sale each reason touches and their state; where fees changed, the previous and new fees are side by side. **Update and publish N** first adds up the gas per chain and sends nothing when it is short; when one product fails, the others stay done and you can continue. Company products still go through a proposal.
- **Automatic**: the product edit page has a switch, **Re-sign and relist automatically**, one per product and on by default (the seat's default is set with `seller-payways-set --auto-relist`). A product whose fees did not change has its new version posted and its old one taken down by itself, and **this spends gas**; turn the switch off to stop it. A product whose fees changed is never updated by itself. A judge who changes only how orders are taken or the ruling window, with the fees unchanged, does not stop automatic updates.
- **Old links lead to the latest version**: after a republish with the product unchanged, a buyer who opens an old link gets the seller's latest version, with **Old link** and how many updates there were at the top. Only versions signed by the same seller key count, and a version whose price, windows, refund ladder or descriptions differ is not followed.
- **Old versions** are taken down with the update; one with a paid order not yet opened stays up for now. Old versions that have expired are not paid for any more.
- **Changing the payout or deposit address**: when products on sale need re-signing and some are not set to update automatically, a dialog asks whether to update and publish.

### Automatic delivery of digital products

- **Automatic delivery**: fill in the content on the **Delivery** tab of the product editor. For orders opened from then on, it is sent to the buyer once the judge accepts, and delivery is submitted for you once the buyer has it. Every order can get the same text and files, or each order one unit of its own (a licence code, for example), never given twice.
- **What is sent**: the content you filled in for that product, over the order's messages; then one transaction that submits delivery, with the fee paid by your key.
- **When it cannot be sent**: if the buyer has not set up messages, it waits, delivery is not submitted, and it goes out once they do. When the units run out, the product is taken down and you are notified. When the delivery deadline is near and nothing has gone out, the notification says why.
- **Off by default**: the content is stored encrypted on this machine, never on chain or in the terms. It runs only while the desktop app is open and unlocked, or when a timer calls `seller-watch --scan true --send true`.
- **Command line**: new verb `seller-product-autodeliver`; `seller-watch` also answers `delivered`.

### Open a case from the website

- **New link `eravon://receipt?`**: the website hands a paid order's receipt to Eravon, and the seller gets an **Open case** card with the product, the amount and whether it has arrived, the buyer, the order address, the chain, the time left to open, the deposit and the network fee. The order is written down and a transaction sent only when you press **Open case**; **Cancel** leaves nothing behind. This holds with **Open on payment** turned on too.
- **Several at once**: up to 10 orders in one link, opened one after another. One that cannot be opened says why and holds up no other.
- **Checked as before**: the receipt is checked against your product records here, and the payment and the order are read from the chain. Pasting a receipt works as it did, and takes the whole link too.
- **Orders of another identity**: the card says which one, and you press **Switch and continue**.

### Address proof, sign-in and consent

- **Address proof**: a website can ask you to prove that an Eravon address is yours; confirm it in Eravon, and no transaction is sent. It can be used to review your own orders on Akhuzan Market. The key of any identity on this device can sign, former keys included.
- **Sign in to a website with Eravon**: choose an identity in Eravon and confirm, and no transaction is sent.
- **Only this text is signed**: it names the website, a one-time code, the time it ends and the SHA-256 of the return address, and it goes back only to the website it names. An expired link is not signed; neither link switches the current identity or leaves a record on this device.
- **Consent to a new payout declaration** (new link `eravon://consent?`): a broker whose payout address is an Eravon identity can follow a link from the website and consent in Eravon to a new payout declaration. The card names the website, the identity it is sent from, the ids of the current and the new declaration, the chain and the network fee; once confirmed, one transaction goes out from the address the current declaration names, and the browser returns to the website with its hash. A former key works too. It cannot be withdrawn. The contract address, the call data and the amount are set by Eravon itself and are not in the link; Eravon does not read the declarations and does not judge for you whether to consent.
- **Android**: tapping a link opens the same card; the scanner takes an address proof link, but not a sign-in or a consent link.
- **Command line and MCP**: new verbs `<seat>-address-prove`, `<seat>-login-sign` and `<seat>-consent-send`. The first two need your agreement every time: given `--passcode` with the command, they sign at once; every other way goes to an approval card on the desktop.
- How a website uses them and checks the signature is in section 5.13 of the user manual.

### Buying

- **Buying several at once**: the pay page adds **Quantity** (1 to 10), and an app's call can carry a quantity. Each is a separate order, signed, paid, opened and confirmed on its own; the confirmation card shows the quantity, the amount per order and the total. Before paying, the balance and fees are checked for the whole quantity; if short, no order is signed. **Stop** ends after the current order; orders already placed stay, and you can go on with the rest; one paid but not opened is opened first, never paid twice. A series, company mode and an offer whose opening deadline is fixed take 1 order at a time.
- **Maximum quantity per purchase**: a seller can set 1 to 10 for each product, and the buyer's **Quantity** stops there. It holds at once, with no new publish; links already sent out do not carry it, so send buyers the new one. Suggested by [@SakuraRainn](https://github.com/SakuraRainn); thank you.
- **Back to the app**: it returns once, after all are paid, with the quantity and every order's address; orders left for the seller to open share one batch receipt, which the seller pastes once.
- **Opening a payment link again** points to the order already paid under it and waiting to be opened, with a key to open it.
- **An order past its opening time is no longer paid**; the pay page checks on opening whether the version has expired. While a failed payment is being tried again, the earlier failure is no longer shown.
- **Not read is no longer called failed**: when a node or a lookup service does not answer, a check says it was not read.
- **Installment products**: after an earlier installment is refunded in full, the next one says **This installment will not open** and can be cancelled for a refund right away; the pay page says which installment it is.
- **The only candidate is picked for you**; you still press pay.
- **Opening with your own gas**: the gas limit of the opening is now set from the chain's estimate after the order's contract is deployed, so an opening with a long roster or a routed guild no longer fails on a limit set too low. The fee shown before paying is an upper bound and is higher than before; what is spent is the same.

### Key changes

- **Every old link ends**: the client no longer pays the old links of a seller whose key changed; the pay page says **The seller has changed the key, so this link no longer works**, on the desktop, on Android and on the command line alike. A change takes every version on sale down on chain; publish the products again with the new key and share the new links.
- **Paid orders go on**: an order paid and not opened yet can still be topped up, opened or refunded at its deadline after the change, and the version it was bought from is not taken down. The deposit its opening needs stays on the old key; the card names the orders and the amount, and transferring the old key's balance leaves that part alone.
- **Installment products**: after a change, installments the buyer has not paid can no longer be paid; those paid go on as before.
- **Payments follow to the new key**: when the payout address is your own seller key, payments go to the new key after a change instead of staying with the old one. If you changed the key earlier and the payout is still the old key, after the update payments go to the key in office, and products on sale are listed for updating.
- **An identity never used on chain** takes its new key on this machine, with no transaction and no fee.
- **Not read means not changed**: when the key's record on a chain cannot be read, no key is changed and nothing is sent; try again later or change that chain's nodes.
- **Finishing an interrupted change**: what it has to do is settled when it starts, so when a chain drops out midway and products change meanwhile, it still goes on as first settled.
- **What is left to do is named**: the seat, the address and how much is missing when the fee is short; the chains where a deposit vault of your own has to register the new key; the chains where the new key has no allowance to the contract yet.
- **Transferring an old key's balance** first shows a sheet with the old key, the chain, each amount and the most the fees can be, and sends only once confirmed. ETH too little to cover its own fee is no longer listed.

### Paying and sending

- **Locked or quit while paying through the desktop**: when the desktop locks or quits while the command line or an AI app pays through it, that transaction shows in the transaction records at once, and the answer carries its hash and says where to look first; running the same transfer again within a day answers with that transaction and pays nothing more. Swaps are not covered.
- **Cancel means nothing was sent**: on the desktop's sheets, pressing **Cancel** before the first transaction goes out always means nothing was sent; after that the key becomes **Close**, and the sheet says it is sending.
- **Sending everything**: with orders paid and not opened yet, **All** leaves the deposits their openings need and says how much and for which orders, a later installment included. When a deposit cannot be worked out, because a node does not answer, a price source is out of date for the moment or a judge has paused taking orders, **All** stops, says why and sends nothing. An amount you give is sent, and the orders whose deposits it takes are named. Unwrapping WETH, swapping, moving to another chain and withdrawing to mainnet work the same way.
- Sending all ETH on an L2 leaves room for a moving fee, and is no longer refused for being a hair short.
- **Transactions of one key** go out one after another and no longer take the same nonce; the records of transactions on their way are kept encrypted on this machine.
- **Running a command again when its transaction is not on chain**: when no node holds it, the same command sends the very same transaction again; with higher fees or a new `--gas-limit`, it is signed again at the same nonce with what you gave.
- **When every node limits requests**, a transaction is handed over again as it is after a few waits (about half a minute in all). If none takes it, you are told the nodes are busy and to send it again in a minute or two, not to raise the fee.
- **Too little balance** is now said as such, not as a connection failure.

### Orders and evidence

- **Faster reads**: an order nobody touched is no longer looked up in the logs; the orders of several chains are read at the same time; one slow node no longer holds up the whole read.
- **Evidence without a dispute**: evidence can be submitted from the opening of a case until it ends. Disclosure packages are told apart by file name and date. The same messages are submitted once; submitting them again gives the first transaction. An evidence folder that holds a link to a file is refused, naming it.
- **Deliveries always reach the judge**: a delivery is queued for the judge as soon as its transaction is signed. If the transaction lands late and the case is disputed, the files are still sent once the claim is on chain.
- **Sign to confirm receipt; seller submits**: it says that it only signs, sends no transaction, and that signing agrees to release the payment; then **Copy signature** and send it to the seller. One already signed can be shown again.
- **Disputes**: once the buyer requests a refund, an open order page shows the Dispute tab and the key to submit evidence right away. After the settlement sheet is closed, **Settle proposal** has **Copy link** until the offer expires.
- **Settling at the deadline** first lists what the buyer, the seller and the judge each receive.
- **Return to the source page**: an order paid through another app's call can open the original return address from its details. It began as an outside pull request to this repository (<https://github.com/kaptonia/eravon/pull/6>, by [@SakuraRainn](https://github.com/SakuraRainn)); thank you.
- **Order links**: another app can open one order with `eravon://order?…`; it only opens the orders page and never signs or pays. The form is in section 5.13 of the user manual.
- **The seller's transaction records**: the seller's wallet now has them, and a transfer shows who was paid and on which chain.
- **A name lands on the address you pressed**: a name given to a judge from an order used to be saved on the other party instead. Names already saved wrongly are not changed back; please go through your address book once.
- **Transfers after an order closed**: what strangers send to a closed order, and transfers of zero, are no longer listed in its dossier and no longer make the dossier check read as incomplete.
- **A program that quit while opening a case**: the order can be worked on at once, not after ten minutes.
- In the refund confirmation, USDC is no longer shown as unlisted for an order on another chain than the home's main one; the sheet that adjusts an allowance names the chain.

### Case messages

- **Sending at once**: pressing send keeps the words on this machine and shows them in the conversation at once; the members are then checked on chain, and the message is signed and delivered to every recipient in parallel, a tick as each one gets it. After closing the window, restarting or locking, the next open or unlock finishes it. When the chain cannot be read, nothing is sent and the words go back to the input box with why. **Resend** seals anew with each member's current key.
- **Receiving at once**: while unlocked the app keeps a live connection to each relay and shows a new message as it arrives, with no timed polling; a dropped connection reconnects and catches up. With one relay down, sending no longer waits long for it.
- **Members stay current**: after the judge changes or anyone changes a key, the order's message members and the evidence still to deliver follow on the next refresh. A party who closed receiving is named above the messages and is not shown as having got them.
- **When the judge cannot be reached**: it says whether the judge's document cannot be found, the judge's ledger cannot be read or has a gap, the judge's receiving key cannot be used, or the judge has none. When the judge changes, what the new judge has not received goes to the new judge.
- **Deliverables**: the deliverable card on the judge line says it is waiting; when an order ends with no dispute, the originals kept here for it are cleared.
- **Files too large**: a file over 16 MiB is refused before it is read; a file server refusing a file for its size is named on its own.
- **Motion**: your own message springs from the lower right, others' slide in from the left, and delivery shows a tick. With reduced motion set in the system, only fades remain.

### Wallet and other chains

- **From Base to Ethereum**: ETH on Base and the USDT minted by Base's official bridge can be withdrawn to Ethereum over the official bridge (start, prove, claim), and Ethereum's USDT can be deposited to Base over the same bridge. The sheet and reminders say when it can be claimed. Withdrawing with another chain's token address on a chain is refused by name, nothing sent.
- **A proof from the next node**: when withdrawing to mainnet, a proof that does not match its block is passed over for the next node, and it stops only when none matches. A withdrawal step that was lost says so and can be sent again.

### Reading chains, nodes and networks

- **Mainnet orders load**: Ethereum mainnet is read from the block this product's contracts were deployed in; before, the reads started at block 0 and orders did not load.
- **Known chains use the preset log index node by default**: on Ethereum mainnet, OP Mainnet, Base and the three test networks, as long as the chain has one node on the public internet (your own included), logs are asked of the preset log index node `logs.galeed.xyz` first, and that service sees what you look up. A chain whose nodes are all on this machine or a private network does not use it. Each chain in **Settings › Network** can add its own and remove one; one you removed is not put back.
- **A log counts once a node confirms it**: a log the log index gives counts on a public node only where that node's receipt of its transaction holds it. A read by event alone (the order list, the board, successor records) asks only the log index on a chain that has one; when it cannot be read, it is named: try again later or add another.
- **Factory nodes**: on OP Mainnet, Ethereum Sepolia and OP Sepolia one node is now dRPC's. A home still on its factory nodes takes it when opened; it can be removed and is not put back. Nodes you changed yourself stay as they are.
- **Nodes that answer in part**: when one node does not keep an older receipt, orders and records still read, and it is named; with a node that does not answer, the window no longer stays on Syncing.
- **Test mode on three chains**: a home in test mode stands on Ethereum Sepolia, OP Sepolia and Base Sepolia, and an existing test home takes Base Sepolia when it is opened; it can add and remove custom networks.
- **A custom network entered at the first run** is there for both the buyer and the seller seat.
- Block explorer services other than Etherscan can be added without a key.
- **Proxy**: changing the proxy in Settings takes effect after the command line or an AI app has gone through the desktop, too.

### Preview releases

- **Receive preview releases**: a new switch in **Settings › About** (Android too), off on a stable release. With it on, checking for updates also lists previews. A preview has no on-chain record: only the checksum is checked after download, and it is never downloaded by itself. A stable release still has to pass its on-chain record before it can be installed. A preview has four numbers, such as 0.1.5.2. If you used a preview, the switch stays as it was after moving to a stable release; turn it off if you want no more of them.

### Android

- **Four new languages**: Spanish, Arabic, French and Indonesian, with Chinese and English six in all. The first open follows the phone's system language, English when it is none of the six; change it any time in **Settings › Language and time**. If you had already chosen 中文 or English in settings, the update keeps it.
- **Arabic runs right to left**; addresses, hashes, amounts and dates still read left to right. A passcode or an amount can be typed with Arabic digits (٠ to ٩).
- **Background notifications** use the language chosen on the phone. What sellers write themselves (product names, descriptions, messages) is shown as written, not translated; exported dossiers, statements and transcripts are in English under these four languages.
- **Pay page and order page**: the quantity, checks that were not read, old links that ended, and evidence before a dispute work as on the desktop; when something in a sheet cannot be done, the reason is written in the sheet.
- **Key changes**: whether a fee is due is said at the top of the card; transferring an old key's balance first shows a sheet and sends only once confirmed.
- The first-start banner sits at the foot of the page and no longer covers the content; turning the phone or switching between light and dark no longer clears what you filled in when adding a network.

### Window and other

- **Less power**: an idle window with nothing new reads no order again and writes nothing to the disk, and asks the nodes far less.
- **Opening a link no longer freezes the window**: on macOS and Linux, opening a link or showing a file in its folder no longer waits once it is handed over. From an outside pull request to this repository (<https://github.com/kaptonia/eravon/pull/7>, by [@SakuraRainn](https://github.com/SakuraRainn)); thank you.
- **Build and install with Nix** (Linux on x86_64 and aarch64): `nix run github:kaptonia/eravon/stable`. From an outside pull request to this repository (<https://github.com/kaptonia/eravon/pull/9>, by [@SakuraRainn](https://github.com/SakuraRainn)); thank you.
- **Dialog keys**: cancel, close, back, previous and exit always sit at the lower left of a dialog and confirm at the right; Android too. Work in progress is shown by a small moving track, no longer by a turning arc.
- **Numbers as written**: numbered lines such as "1." and "2." in terms and descriptions keep their numbers instead of showing as dots. On the order records page in English, the names of events are no longer in Chinese.
- **Errors say what happened first**: the first line of an error no longer repeats what to do about it, and a missing file or missing permission names the file.
- **Product editor**: the product description and the delivery note are a card each; the tabs and **Publish** stay in place while the page scrolls. **Publish** and **Save** no longer turn grey every minute. Taking a product down first says how many transactions each chain needs and about what they cost.
- **An identity or seat another window is writing** cannot be switched to, and it says why; once that window is closed, a read-only window goes on writing at one press.
- A new identity says **Not backed up** until its recovery words are checked; an identity without a name is shown by the key of the seat in use.
- Deleting a program key asks first; when the command line asks for a signature, the approval card names the product, the order and the chain.
- **ZIKARON**: automatic discovery follows the way ZIKARON finds its own folder. A folder left by an older version is no longer used, and `ZIKARON_DATA` is honoured.
- The key on a home page notification now reads **Mark handled**; long descriptions no longer run over the rows below.
- The base of specifications carried with the source is at its current version, with `galeed.payout/1` and its split contract added.

### Command line and AI apps

- **New verbs**: `buyer-link-pay` (pays as the pay page does, `--count` for the quantity; without `--send true` it answers the total and whether the balance covers it), `seller-product-updates` and `seller-product-refresh` (the products to update, and updating them), `seller-product-import`, `seller-product-autodeliver`, `<seat>-address-prove`, `<seat>-login-sign`, `<seat>-consent-send`, `<seat>-settings-update-small`.
- **Watching several chains**: `seller-watch --scan true` without `--chain` looks at every trade chain; one that cannot be read is named and the answer is not done. A product that could not be renewed says why on its own line, and the answer is still done when every order was seen to.
- **An order number does not push out an older order**: when the `--id` given to `buyer-order-sign` or `buyer-import` already names another order that is paid, opened, may have a payment on its way or cannot be read, it is refused and nothing is signed (`E_ORDER_ID_HELD`).
- **Key changes check before they act**: `<seat>-vault-rotate` with `--let-expire` but no `--continue true`, or naming an order this device does not have, is refused before any key changes.
- **Earlier versions still on sale are named**: publishing a new version with `--id` does not take the earlier one down; the answer and `seller-product-updates` list the versions buyers can still pay and give the command that takes them down.
- **A balance asked right after a transfer** is the one after it, or is refused by name, never the one before.
- **`message-evidence`** only quotes without `--send true`; with it, it submits and keeps the originals in the data folder.
- A command run through the desktop answers with its own result, whatever the window shows at that moment.
- The MCP tool list says that `now` is required through the desktop too.
- **Each node question in a file**: with `ERAVON_ASKS_OUT=<file>` set, one line is added to that file for each question to a node or a message station, with no address in the clear. At 8 MiB the file is moved to `<file>.1` and a new one is started.
- `erc`, `erk`, `erx`, `erq` and `terms-export` take `--log-index`.

### Answers and usage that changed

Scripts that read these need a change:

- **What was not done answers `ok:false`**: `seller-watch --send true`, `seller-deploy`, `seller-pending-bump`, `<seat>-vault-rotate`, `<seat>-chain-home`, `<seat>-commit` and `seller-claim` answer a refusal, exit code 1, when one item was not done or was done and not kept; the reason is in `downToken` (`E_SOME_UNDONE` when the reasons differ) and the members of what was done stay. Some of these answered `ok:true` before. What the command line or MCP refused before sending no longer answers done either.
- **Sent and in no block yet**: `seller-deploy`, `seller-pending-bump`, `seller-product-publish` and `seller-product-post` answer `E_V_UNCONFIRMED` (exit code 3) with the transaction hash. When a node says the replacement is underpriced, the answer is `E_TX_NOT_YET` (exit code 4) and the first transaction is still on its way.
- **Nodes that only limit requests**: `E_SEND_BUSY` (exit code 1); no node holds the transaction, so run the same command again in a minute or two.
- **`--desktop`**: when the desktop locks or quits midway, a request that signs, sends or writes answers `E_OUTCOME_LOST` (exit code 4) and may already have been sent; one that only reads answers `CLOSED`.
- **`buyer-confirm`**: only `--hand-over true` signs a confirmation for the seller (answered in `bySig`); `--send true` only sends; with neither, it answers only the transaction it would send.
- **`buyer-pay`**: with `--to` alone, it also recognises the order kept on this device and checks it the same way; past the opening time it answers `E_ORDER_LATE` and pays nothing.
- **`buyer-open`, `buyer-order-sign`, `buyer-choose`**: when the link's version cannot be paid and the seller has a newer one, they answer the newer one and say `followed`; when it cannot be read, `E_FOLLOW_UNREAD`.
- **`<seat>-vault-rotate`**: `--revoke` is gone; the versions on sale are in `terms` and those left up in `kept`; the answer adds `usedOnChain`, `vaultsToRegister`, `allowanceGone` and `allowanceUnread`. Run again with nothing left to finish, it answers `E_V_ROTATE_NOTHING_LEFT`; add `--once-more true` to change once more. When only a balance is left to transfer, it answers `ok:true` with `unswept` and `unsweptWhy`. New refusals: `E_V_ROTATE_FEE`, `E_V_ROTATE_UNSURE`.
- **`seller-wallet-send`**: without `--amount` it keeps the deposits back and says so in `depositsKept`; an amount that takes some of them names the orders in `depositsMoved`, and `depositsUnread` says when the deposits could not be read; when the balance is deposits only, `E_P7_DEPOSITS_ONLY`.
- **`<seat>-wallet-former-move`**: adds `feeAtMost` and `kept`; when the fee cannot be paid it answers `E_P7_FORMER_FEE`.
- **`<seat>-wallet-tx`**: a transaction is listed from before it goes out; an empty `status` means it is not seen on chain yet, `lost` that it is not on chain.
- **`seller-watch`**: adds `chains` when it looks at several; `E_WATCH_ORDER_BUSY`, nothing sent, while another program is working on the order.
- **`seller-order-show`**: an order not opened yet answers `ok:true` with `agreement` and `status` `null`; `dispute.evidence` no longer counts the delivery (`buyer-show` too).
- **`seller-product-edit`, `seller-product-save`, `seller-product-publish --id`**: they start from the saved draft, not from the version on sale. `seller-product-publish` and `seller-product-updates` add `oldOnSale`.
- **`seller-product-show`, `seller-product-qr`**: links from before a key change are no longer listed (`linksEnded` says how many); with a quantity limit set, `maxCount` and `call` are added.
- **`<seat>-payout-set`**: an address that is this seat's own key turns `--own` on, and the answer adds `payoutOwn`.
- **`message-send`, `message-send-file`, `message-resend`**: `E_MSG_UNSENT` (exit code 4) when a member did not get it, with `id`, `seq` and `to` kept: resend that `id`; `E_MSG_CHAIN_UNREAD` when the chain could not be read before sending, and the message is not kept. For a key no longer current, `message-resend` and `message-receiving` answer `E_MSG_NOT_CURRENT`.
- **`<seat>-message-lines`, `<seat>-message-list`**: an order that is not this seat's answers `E_MSG_NO_CASE`; while the members are not read yet, `membersRead: false`.
- **`message-evidence`**: without `--send true` it no longer writes files to the downloads folder and answers `quote`, `manifest`, `files`, `fee` and the transaction it would send; with it, the files are in the data folder's `evidence` folder and the answer has `folder`, `txHash` and `outbox`. When the originals kept were changed, or a file is missing or was added, `E_EVIDENCE_CHANGED`.
- **`commit`**: a manifest already on chain is not sent again; it answers the first `txHash` with `already:true`.
- **Commands that read by event alone** (order lists, the board): when the log index node cannot be read they answer `E_CHAIN_LOG_INDEX` (exit code 4) and do not turn to the public nodes. The verbs the desktop runs itself do not take `--log-index`.
- **`settings-rest-remove`, `settings-log-index-remove`**: a row not in the list answers `E_NOT_IN_LIST`.
- **The update verbs**: a new member `takesSmall`; `phase` has a new value `summed` (a preview downloaded, only its checksum checked); `version` can have four parts.
- **`chain-list`, `chain-add`**: for a known chain that uses only your own public nodes, the preset log index node is now in `logIndexes` and no longer counts as idle; `chain-add` also answers `logIndexes`.
- **`<seat>-order-label`**: `--to` names the address.
- **Node addresses**: one with `?` or `#` right after the host (such as `https://host?key=…`) is no longer taken; a `/` must come first.

### Upgrading from 0.1.5

- **Install over it; existing data is used as it is**, with no step by hand; from 0.1.5.1 and 0.1.5.2 too. Export a whole-machine backup in **Settings › Local data** first.
- On opening old data: the settings' records start block for Ethereum mainnet is rewritten from 0 to the block the succession book was deployed in on mainnet; a chain that uses only your own public nodes takes the preset log index node; OP Mainnet, Ethereum Sepolia and OP Sepolia still on their factory nodes each take one dRPC node; a home in test mode takes Base Sepolia.
- **Re-sign and relist automatically** is on by default: after a judge updates the covenant, a link expires, or the payout or deposit address changes, products on sale whose fees did not change relist themselves and spend gas. To stop it, turn the switch off on the product edit page, or set the seat's default with `seller-payways-set --auto-relist false`.
- **A seller who changed the key**: product links sent out before the change can no longer be paid; publish the products again with the new key and share the new links. In a change left half done, products it was to register again are taken down instead.
- If the settings hold a node address with `?` or `#` right after the host, that chain says the address is wrong: remove it in **Settings › Network** and add it again with a `/` after the host.
- A message 0.1.5 left half sent when it closed goes on being delivered after the upgrade. A reminder of a product about to expire that you marked as handled shows once more.
- **Do not open the same data with an older version afterwards**: 0.1.5 and the two previews do not know the records this version adds and drop the new fields when they save a product draft; 0.1.5 also loses letters still waiting to be judged.
- **Windows**: install this version's msi over the old one (choose the same install scope as 0.1.5).
- **Android**: install over the old one (version code 10601, above 0.1.5's 10501 and 0.1.5.2's 10503; the package must be signed with the same key). If you never chose a language in settings, the app follows the phone's system language after the update.

### Not verified yet

- **These have been checked only in a test environment on one machine, and have not been walked through on a public test network or on mainnet; please try them with a small amount first**:
  - **Paying and publishing without ETH**: not checked against CoW Protocol's live service either. When a node lags behind, it may still say the fees are short after the exchange for fees is done; press once more, and no money is lost.
  - **Automatic delivery of digital products**.
  - **Opening a case from the website** (`eravon://receipt`).
  - **Consent to a new payout declaration** (`eravon://consent`).
- **Updating products from a bundle**: updating and renewing on the command line have worked on public test networks; putting a product back on sale, and updating, renewing and putting back on sale in the window, have not been walked through on a public test network or on mainnet.
- **Android**: the phone screens changed in this version have not been looked at on a phone; scanning was checked only with a picture chosen from the album, not with the camera.
- **Back to mainnet**: on mainnet only the receipts of two public withdrawals were read; no withdrawal has been started for real. Depositing to an L2 was walked through on test networks.
- **Nix**: building and installing with it has not been run.
- **Finding the ZIKARON folder on Windows** automatically has not been run on Windows.
- **Upgrading from an older version**: that old data reads was checked in the code, place by place; no upgrade was installed over real data to test it.

### Thanks

- [@SakuraRainn](https://github.com/SakuraRainn): [#9](https://github.com/kaptonia/eravon/pull/9), building and installing with Nix; [#7](https://github.com/kaptonia/eravon/pull/7), opening a link no longer freezes the window; [#6](https://github.com/kaptonia/eravon/pull/6), an order keeps the return address of the page it came from; the suggestion of a maximum quantity per purchase; [#5](https://github.com/kaptonia/eravon/pull/5), the command line without a window and the Linux server packages (released with 0.1.5, and in this version too).

## 0.1.5.2

Since 0.1.5.1.

Preview: not on chain; after downloading, only the checksum is checked.

From this version on, product links a seller sent out before a key rotation can no longer be paid; a payment made through the desktop and cut off by a lock or a quit can be looked up and is not paid twice; an idle window uses much less power; a seller can limit how many a buyer buys at once; evidence can be submitted before a dispute. The Android package comes with this version.

### Not verified yet

- **Android**: the phone screens changed in this version (see "Android") have not been looked at on a phone; scanning is still checked only with a picture chosen from the album, not with the camera.
- **Back to mainnet**: on mainnet only the receipts of two public withdrawals were read; no withdrawal has been started for real. Depositing to an L2 was walked through on test networks.
- **Nix**: building and installing with it has not been run.
- **Upgrading from 0.1.5.1**: that old data reads was checked in the code, place by place; no upgrade was installed over real data to test it. Export a whole-machine backup in "Settings › Local data" before upgrading.

### Installing

- A 0.1.5.1 with "Receive preview releases" on lists this version when it checks for updates; 0.1.5 does not announce it, so download it from the release page. Check it against `SHA256SUMS.txt` and install over the old one.
- **Build and install with Nix** (Linux on x86_64 and aarch64): `nix run github:kaptonia/eravon`. From an outside pull request to this repository (<https://github.com/kaptonia/eravon/pull/9>, by [@SakuraRainn](https://github.com/SakuraRainn)); thank you.

### Key rotation

- **Every old link ends**: from this version on, the client no longer pays the old links of a seller whose key changed; the pay page says "The seller has changed the key, so this link no longer works", on the desktop, on Android and on the command line alike. The notes of 0.1.5.1 said old links end, but in that version an old link could still be paid. A rotation takes every version on sale down on chain; publish the products again with the new key and share the new links.
- **Paid orders go on**: an order paid and not opened yet can still be topped up, opened or refunded at its deadline after the rotation, and the version it was bought from is not taken down. The deposit its opening needs stays on the old key; the rotation card names the orders and the amount, and transferring the old key's balance leaves that part alone.
- **Installment products**: after a rotation, installments the buyer has not paid can no longer be paid; those paid go on as before.
- **An identity never used on chain** takes its new key on this machine, with no transaction and no fee. One that published a product, signed an order, signed in to a website or proved its address counts as used.
- **Not read means not rotated**: when the key's record on a chain cannot be read, no key is changed and nothing is sent; try again later or change that chain's nodes.
- **Finishing an interrupted rotation**: what it has to do is settled when it starts, so when a chain drops out midway and products change meanwhile, it still goes on as first settled. For a rotation 0.1.5.1 left half done, products it was to register again are taken down instead.
- **Not enough for the fee**: it names the seat, the address and how much is missing.
- **A deposit vault of your own**: the rotation card and the publish confirmation name the chains where the vault has to register the new key; until it does, buyers cannot pay for newly published products.
- **Transferring an old key's balance** first shows a sheet with the old key, the chain, each amount and the most the fees can be, and sends only once confirmed. ETH too little to cover its own fee is no longer listed.

### Paying and sending

- **Locked or quit while paying through the desktop**: when the desktop locks or quits while the command line or an AI app pays through it, that transaction shows in the transaction records at once, and the answer carries its hash and says where to look first; running the same transfer again within a day answers with that transaction and pays nothing more. Swaps are not covered: once the first one has settled, running it again is a new swap.
- **Cancel means nothing was sent**: on the desktop's sheets, pressing **Cancel** before the first transaction goes out always means nothing was sent; after that the key becomes **Close**, with "Sending now; closing does not stop it".
- **Sending everything**: with orders paid and not opened yet, **All** leaves the deposits their openings need and says how much and for which orders; an order already opened no longer has a second share held back. A later installment, a price source that is out of date for the moment and a judge who has paused taking orders are not counted yet: in those cases keep enough back yourself before sending everything. Sending all ETH on an L2 leaves room for a moving fee, and is no longer refused for being a hair short.
- **Too little balance** is now said as such, not as a connection failure.
- **Transactions of one key** go out one after another, and two things under way no longer take the same nonce. When two nodes say the nonce is already used, it says nothing was sent, and it can be sent again at once.

### Buying

- **Maximum quantity per purchase**: a seller can set 1 to 10 for each product, and the buyer's **Quantity** stops there. It holds at once, with no new publish; links already sent out do not carry it, so send buyers the new one. On the command line it is `--max-count`; for websites see section 5.13 of the user manual. Suggested by [@SakuraRainn](https://github.com/SakuraRainn); thank you.
- **Opening a payment link again** points to the order already paid under it and waiting to be opened, with a key to open it.
- **Not read is no longer called failed**: when a node or a lookup service does not answer, a check says it was not read.
- **Installment products**: after an earlier installment is refunded in full, the next one says "This installment will not open" and can be cancelled for a refund right away; the pay page says which installment it is.

### Orders

- **Evidence without a dispute**: evidence can be submitted from the opening of a case until it ends. Disclosure packages are told apart by file name and date.
- **Sign to confirm receipt; seller submits** (it used to say hand over the confirmation): it says that it only signs, sends no transaction, and that signing agrees to release the payment; then **Copy signature** and send it to the seller. One already signed can be shown again.
- **Settling at the deadline** first lists what the buyer, the seller and the judge each receive.
- **The seller's transaction records**: the seller's wallet now has them, and a transfer shows who was paid and on which chain.
- **A name lands on the address you pressed**: a name given to a judge from an order used to be saved on the other party instead. Names already saved wrongly are not changed back; please go through your address book once.
- **Transfers after an order closed**: what strangers send to a closed order, and transfers of zero, are no longer listed in its dossier and no longer make the dossier check read as incomplete.
- **A program that quit while opening a case**: the order can be worked on at once, not after ten minutes.

### Products

- Taking a product down first says how many transactions each chain needs and about what they cost; old versions that have expired are not paid for any more.
- A product sent to the board and not read back yet says so, and publishing again reads that one back instead of paying for another.
- A judge who changes only how orders are taken or the ruling window, with the fees unchanged, no longer stops automatic updates; the same content is not signed again and again.
- A product published again after being taken down is on sale again.
- The product description and the delivery note are a card each; the tabs and **Publish** stay in place while the edit page scrolls.
- **Publish** and **Save** no longer turn grey every minute.

### Messages

- With one relay down, sending a message no longer waits long for it.
- A member who closed receiving stays shown as closed in the member list.
- Command line: while the members are not read yet, `message-lines` and `message-list` say `membersRead: false`; an order the window has not opened is read from the chain on the spot.

### Window, nodes and proxy

- **Less power**: an idle window with nothing new reads no order again and writes nothing to the disk, and asks the nodes far less.
- **Proxy**: changing the proxy in Settings works again after the command line or an AI app has gone through the desktop. In 0.1.5.1 the window could then keep its earlier way out (a direct connection, for example) with nothing on screen to show it; if you use a proxy to hide your IP address, please upgrade.
- **Factory nodes**: on OP Mainnet, Ethereum Sepolia and OP Sepolia one node is now dRPC's, in place of one that refused requests or did not keep older receipts. A home still on its factory nodes takes it when opened; remove it in "Settings › Network" and it is not put back. Nodes you changed yourself stay as they are.
- When one node does not keep an older receipt, orders and records still read, and it is named.
- **A custom network entered at the first run** is there for both the buyer and the seller seat.
- **Block explorer services** other than Etherscan can be added without a key.
- An identity or seat another window is writing cannot be switched to, and it says why; once that window is closed, a read-only window goes on writing at one press.
- A new identity says **Not backed up** until its recovery words are checked.
- Deleting a program key asks first.
- When the command line asks for a signature, the approval card names the product, the order and the chain.
- A website's sign-in or address proof link is no longer held up by the finished card of the one before.

### Android

- Pay page: the quantity stops at the seller's limit; an order already paid under the link and waiting to be opened is named, with **View order**; checks can say not read; a link from before the seller's key rotation says it no longer works.
- Order page: signing to confirm receipt shows only the buyer's signature, and **Copy signature** is what you send to the seller; evidence can be submitted before a dispute, with packages shown by file name and date; "This installment will not open" says why; when something in a sheet cannot be done, the reason is written in the sheet.
- Key rotation: whether a fee is due is said at the top of the card; transferring an old key's balance first shows a sheet and sends only once confirmed.
- Messages: it says who submitted the evidence; when a relay you add is refused, the reason no longer vanishes.
- The signing certificate is the one of 0.1.5.1: install over the old version and your data is used as it is.

### Other

- The base of specifications carried with the source is at its current version, with `galeed.payout/1` and its split contract added; Eravon does not use them.

### Answers and usage that changed

Scripts that read these need a change:

- **`buyer-confirm`**: only `--hand-over true` signs a confirmation for the seller (answered in `bySig`); `--send true` only sends; with neither, it answers only the transaction it would send.
- **`<seat>-vault-rotate`**: `--revoke` is gone; the versions on sale are in `terms` and those left up in `kept`; the answer adds `usedOnChain` and `vaultsToRegister`. Run again with nothing left to finish, it answers `E_V_ROTATE_NOTHING_LEFT`; add `--once-more true` to rotate once more. When only a balance is left to transfer, it answers `ok:true` with `unswept` and `unsweptWhy`. New refusals: `E_V_ROTATE_FEE`, `E_V_ROTATE_UNSURE`.
- **Sent and in no block yet**: `seller-deploy`, `seller-pending-bump`, `seller-product-publish` and `seller-product-post` answer `E_V_UNCONFIRMED` (exit code 3) with the transaction hash.
- **`seller-wallet-send`**: without `--amount` it keeps the deposits back and says so in `depositsKept`; an amount that takes some of them names the orders in `depositsMoved`; when the balance is deposits only, `E_P7_DEPOSITS_ONLY`.
- **`<seat>-wallet-former-move`**: adds `feeAtMost` and `kept`; when the fee cannot be paid it answers `E_P7_FORMER_FEE`, and still `E_P7_AMOUNT` when the key holds nothing.
- **`seller-watch --send true`**: `E_WATCH_ORDER_BUSY`, nothing sent, while another program is working on the order.
- **`--desktop`**: when the desktop locks or quits midway, a request that signs, sends or writes answers `E_OUTCOME_LOST` (exit code 4) and may already have been sent; one that only reads answers `CLOSED`.
- **`<seat>-message-lines`, `<seat>-message-list`**: an order that is not this seat's answers `E_MSG_NO_CASE`, no longer `E_MSG_CHAIN_UNREAD`. When a member did not get a `message-send`, the answer keeps `id`, `seq` and `to`: resend that `id`.
- **`seller-product-show`, `seller-product-qr`**: links from before a rotation are no longer listed (`linksEnded` says how many); with a quantity limit set, `maxCount` and `call` are added.
- **`<seat>-order-label`**: `--to` names the address.
- **`<seat>-wallet-tx`**: a transaction is listed from before it goes out; an empty `status` means it is not seen on chain yet, `lost` that it is not on chain.
- **`ERAVON_ASKS_OUT`**: at 8 MiB the file is moved to `<file>.1` and a new one is started, instead of stopping.

## 0.1.5.1

Since 0.1.5.

Preview: not on chain; after downloading, only the checksum is checked.

This version lets you prove an Eravon address to a website and sign in to one with it; orders, payments and exports read the chain faster; a seller's products update themselves when a judge changes the covenant; one payment link can buy several at once; case messages are kept the moment you press send and arrive at once while unlocked. The Android package comes with this version.

### Not verified yet

- **The two links** (address proof and sign-in): the signature, the return address and each refusal have tests, but the full round with a real website has not been walked.
- **Android**: scanning was checked with a picture chosen from the album, not with the camera; the phone's screens were looked at in Chinese only.
- **The faster chain reads** (order lists, payments, exporting terms documents and statements) and **what is left on a key after a rotation**: checked against simulated nodes on one machine; still being checked on real chains.
- **Upgrading from 0.1.5**: that old data reads was checked in the code, place by place; no upgrade has been installed over real data. Export a whole-machine backup in "Settings › Local data" before upgrading.

### Address proof and sign-in links

- **Address proof**: a website can ask you to prove that an Eravon address is yours; confirm it in Eravon, and no transaction is sent. It can be used to review your own orders on Akhuzan Market. The card names the website, the website account and the address; the key of any identity on this device can sign, former keys included.
- **Sign in to a website with Eravon**: a website can ask you to sign in with an Eravon identity; choose one in Eravon and confirm, and no transaction is sent.
- **Only this text is signed**: it names the website, a one-time code, the time it ends and the SHA-256 of the return address, and it goes back only to the website it names. An expired link is not signed; neither link switches the current identity or leaves a record on this device. When the browser did not open, the return address can be copied.
- **Android**: tapping a link opens the same card; the scanner also takes an address proof link, so you can look at the website on a computer and confirm on the phone. A sign-in link is not taken by the scanner: open it on the device where you started.
- **Command line and MCP**: new verbs `<seat>-address-prove` and `<seat>-login-sign`. You agree every time: given `--passcode` with the command, it signs at once; every other way (a credential, a passcode file, MCP) goes to an approval card on the desktop, with *Send automatically* on as well.
- How a website uses them and checks the signature is in section 5.13 of the user manual. 0.1.5 and earlier call both links invalid.

### Preview releases

- **Receive preview releases**: a new switch in "Settings › About" (Android too). It is off on a stable release; a preview turns it on after unlocking when you have not chosen. With it on, checking for updates also lists previews. A preview has no on-chain record: only the checksum is checked after download, and it is never downloaded by itself. A stable release still has to pass its on-chain record before it can be installed.
- **How to install this one**: 0.1.5 does not announce it. Download the package from the release page, check it against `SHA256SUMS.txt` and install over the old one. A later stable release is announced as before.
- **Four-part version**: a preview shows four numbers (such as 0.1.5.1) on the About page, in the version MCP reports and in the package names. The Windows installer holds only the first three, so a preview and the stable release of the same number install over each other.
- **Command line**: new verb `<seat>-settings-update-small --on true|false` (through the open desktop).

### Log index nodes

- **Known chains use the preset log index node by default**: on Ethereum mainnet, OP Mainnet, Base and the three test networks, as long as the chain has one node on the public internet (your own included), logs are asked of the preset log index node `logs.galeed.xyz` first, and that service sees what you look up. In 0.1.5 it was no longer used once all the nodes were your own. A chain whose nodes are all on this machine or a private network does not use it, and the network page says Not in use.
- **Adding and removing**: each chain in "Settings › Network" has a "Log index nodes" group where you add your own, with a remove key at each row's end; one that was filled in for you and that you removed is not put back. On the command line, `settings-log-index-add` and `settings-log-index-remove`.
- **A cell when adding a network**: the Add network sheet, the first run and Android's Add network sheet have a "Log index nodes" cell; it is filled in for a chain the app knows, and can be changed or emptied.

### Reading mainnet

- **Mainnet is read from the block this product's contracts were deployed in**: orders, the board and the registers are read on Ethereum mainnet from the block the succession book landed in, as on the other chains. Before, the reads started at block 0, the log index refused them, and the factory nodes could not read the whole range in pieces, so orders did not load.
- **Log index**: `erc`, `erk`, `erx`, `erq` and `terms-export` take `--log-index` and ask it for logs first; the verbs the desktop runs itself (settings, chain, wallet, message and address book) refuse `--log-index` by name (add one to the settings with `settings-log-index-add`). A log the log index gives counts on a public node only where that node's receipt of its transaction holds it, and a log checked on a node is not checked there again; for a read with a contract address, a node whose receipt does not hold it reads that range itself, and the reading's `left` names the transaction. A read by event alone (no contract address: the order list, the board, successor records) asks only the log index on a chain that has one: when it fails, gives a log a node does not hold, or is behind the range read, the public nodes are not asked; the read fails with `E_CHAIN_LOG_INDEX`, naming the log index node and what it said, and the window and the command line say to try again later or add another log index node. A chain with no log index node asks the public nodes as before. In the per-question file `lane` says the way the question went: `index` for logs asked of a log index node, `node` for a public node (the receipts checking those logs included), and a batch line read ahead gives each question's block range.

### Products update themselves

- **Relisted when a judge changes the covenant**: on the seller seat's timed refresh (with or without the Products page open), while products are on sale, the client checks whether the chosen judges and guilds changed their covenant or quote, whether payment links are about to expire, and whether the payout or deposit address changed; any of these re-signs the product. Notifications show one line per reason, such as "Judge A updated the covenant · 2 products to update", and open the Update products page.
- **Update products page**: lists the products on sale each reason touches and their state; where fees changed, the previous and new fees are side by side. "Update and publish N" first adds up the gas per chain (for N products on one chain, 2N+1 transactions: posting, taking the old version down, and one successor record) and sends nothing when it is short; cancelling on the confirmation sends nothing; when one product fails, the others stay done and you can continue. Company products still go through a proposal.
- **Automatic**: next to "Open on payment" on the product edit page there is a switch, "Re-sign and relist automatically", one per product and on by default (the seat's default is set with `seller-payways-set --auto-relist`). With it on and the fees unchanged, the timed refresh posts the new version, leaves a successor record and takes the old version down, and the notification reads "N updated automatically". This spends gas; turn the switch off to stop it. A product whose fees changed is never updated by itself: review the new fees on the page first.
- **Old links lead to the latest version**: each republish with the product unchanged leaves a successor record for the previous version on the board. When a buyer opens an old link whose version is taken down, expired, or whose judge changed the covenant, the client finds the seller's latest version and shows it, with "Old link · Updated by the seller N times with the product unchanged; this is the latest version" at the top. Only successor records signed by the seller's key count, and a version whose price, windows, refund ladder or descriptions differ is not followed. A link that can still be paid reads nothing more.
- **Old versions are taken down with the update**: after the new version is posted and the successor record is sent, the old version is taken down; while an order paid into the old version is not yet opened, that version stays up this round.
- **Changing the payout or deposit address**: once saved, when products on sale need re-signing and some are not set to update automatically, a dialog asks whether to "Update and publish"; pressing it first waits for that sweep to finish (the page says **Reading products**), then lists the products to update and checks gas; the automatic ones update by themselves.
- **Expiry on the pay page**: the pay page checks on opening whether the version has expired and says so on the page.
- **Command line**: new verbs `seller-product-updates` (products waiting for an update as the last check found them, the lines by reason, gas per chain, the fees digest and when that check ran, `sweptAt`) and `seller-product-refresh` (it checks the products on sale first; without `--send true` it then only previews; changed fees need the `--fees-seen` digest the read gave); `seller-product-save` takes `--auto-open` and `--auto-relist`; `seller-payout-set` and `seller-payways-set --fund` answer which products they touch; `buyer-open` and `buyer-order-sign` answer `followed` when they follow to a newer version and `followUnsought` when no newer version was looked for; `seller-watch --scan true --send true` also runs the automatic updates.
- **The only candidate is picked for you**: when, after the checks, only one judge or guild can be chosen on the pay page, it is picked; you still press pay. `buyer-link-pay` without `--candidate` does the same.
- **Old links end with a key rotation**: an old link follows the latest version under the same seller key only; after a key rotation every product link sent out before it no longer works: publish again and share the new links.

### Product bundles

- **Import a product bundle**: the Products page's main key is now **Import product bundle** (with **New product** beside it), and a bundle can be dropped on the page. A preview comes first: the site it came from, its fingerprint, each product's price, deadlines, ladder, images and description, each judge's fees and the deposit on each chain, and the judges added to the candidate table only by this import (marked "Added by a bundle"). Anything missing (payout address, deposit, node, settlement token, a fee or a judge that cannot be read) is listed with where to fix it. The preview changes neither the candidate table nor the products; **Keep as drafts** saves drafts, and **Publish to N chains** signs and lists each product on each chain, installments in order, an installment whose previous one did not publish left out. A bundle partly published shows "Published k/n" and **Publish the rest**. Importing the same bundle again asks first: open the imported products, or import another copy.
- **Where a judge came from**: a judge added from a product bundle shows on the candidate table which site it came from, with the fingerprint on hover; `seller-candidate-list` answers the same as `from`.
- **Only the fees on screen are signed**: publishing signs the fees the page showed; if a judge changed the quote after the page opened, nothing is signed, the page says the fees changed and shows the old fee, and **Publish with the new fees** signs the new ones.
- **Command line**: new verb `seller-product-import` (`--dry-run true` previews only); `seller-product-publish --bundle <fingerprint>` publishes a whole bundle.

### Buying several at once

- **Quantity**: the pay page adds **Quantity** (1 to 10), and an app's call can carry a quantity. Above 1, that many separate orders are placed one after another, each signed, paid, opened or left for the seller to open, and confirmed on its own; the confirmation card shows the quantity, the amount per order and the total. Before paying, the balance and fees are checked for the whole quantity; if short, no order is signed and the page says how much is missing and how many the balance covers. **Stop** while paying ends after the current order; orders already placed stay, and **Place N more** continues. After a stop, **Quantity** is how many are still to place, and changing it leaves the paid ones alone; an order paid but not opened is opened first when you press pay again, never paid twice; when only that is left, the key says **Open the case myself**. A series, company mode and an offer whose opening deadline is pinned take 1 order at a time.
- **Back to the app**: it returns once, after all are paid, with the quantity and every order's address; orders left for the seller to open share one batch receipt. When the receipts are too long for the system to open the return address in full, it does not return and offers **Copy all receipts**. A seller pastes the batch receipt once, on the Orders page or with `seller-receipt-paste`, and each order is recorded.
- **Command line**: new verb `buyer-link-pay` with `--count`; without `--send true` it answers the total and whether the balance covers it; with `--desktop` the desktop does it, leaving the pay page open in the window alone.
- **Opening with your own gas**: the gas limit of the opening is now set from the chain's estimate after the order's contract is deployed, so an opening with a long roster or a routed guild no longer fails on a limit set too low. The fee shown before paying is an upper bound and is higher than before; what is spent is the same. When, after the deployment, the balance is short or the estimate says it would fail, the opening is not sent: the order stops at paid and not yet opened, with why. Cancelling works the same way.

### Orders

- **Return to source page**: an order paid through another app's call gets **Return to the source page** in its details, opening the original return address (checked again before opening). It began as an outside pull request to this repository (<https://github.com/kaptonia/eravon/pull/6>, by [@SakuraRainn](https://github.com/SakuraRainn)); thank you.
- **Order links**: another app can open one order with `eravon://order?…`; it only opens the orders page and never signs or pays. The form is in section 5.13 of the user manual.
- **Faster reads**: an order nobody touched (paid and not opened, expired, cancelled) is no longer looked up in the logs; the orders of several chains are read at the same time; one slow node no longer holds up the whole read.
- **Members follow a change of judge**: after the judge changes or anyone rotates a key, the order's message members and the evidence still to deliver follow on the next refresh, without a message having to be sent first.

### Case messages

- **Sending at once**: pressing send keeps the words on this machine and shows them in the conversation at once, turning while on their way; the members are then checked on chain, and the message is signed and delivered to every recipient in parallel, a tick as each one gets it. After closing the window, restarting or locking, the next open or unlock finishes it; words not signed yet when the app closed are back in the input box (a file has to be chosen again). When the chain cannot be read, nothing is sent and the words go back to the input box with why. Before it goes out it checks that you are still the seat's current key, and if not it is not sent and says "No longer the current key · Not sent". **Resend** seals anew with each member's current key, so one who set up later or changed keys gets it.
- **Receiving at once**: while unlocked the app keeps a live connection to each relay and shows a new message as it arrives, with no timed polling; a dropped connection reconnects and catches up, and each relay's state shows in Settings › Messages and notifications. A chain read that fails no longer holds messages up: a letter that arrives while the chain cannot be read waits and is judged again once it can.
- **When the judge cannot be reached**: when sealing for the judge fails, it says whether the judge's document cannot be found, the judge's ledger cannot be read right now, the ledger has a gap or a fork, the judge's receiving key cannot be used, or the judge has none; the command line also gives the refusal underneath. When the judge changes, what the new judge has not received goes to the new judge, and what the old judge received is sent too; originals that moved are asked to be chosen again.
- **Deliverables**: the deliverable card on the judge line says "Waiting · Sent to the judge once a dispute opens"; an order that ends with no dispute says "Not delivered · The order has ended", and the originals kept here for it are cleared.
- **Motion**: your own message springs from the lower right, others' slide in from the left; the delivery tick pops, evidence cards and the new-message line fade in, the unread count bumps, and **Back to bottom** scrolls smoothly. With reduced motion set in the system, only fades remain.
- **Files too large**: a file over 16 MiB is refused before it is read, naming the limit; a file server refusing a file for its size is named on its own, with a suggestion to choose another file server.
- **Receiving again after taking over**: after taking over writing from another machine, the app reconnects to the relays at once, so messages sent before the takeover arrive as usual.
- **Closing and reopening receiving**: only the seat's current key closes or reopens an order's receiving; a key no longer current is told so and the switch stays as it was. When the switch changes but no other member got the notice, it says **No relay took the message**.
- **A resend that reaches no one is refused**: `message-resend` on the command line and MCP answers `E_MSG_UNSENT` when no member it went to (or the one named by `--to`) got it, judged as a send is.

### Back to mainnet

- **From Base to Ethereum**: ETH on Base and the USDT minted by Base's official bridge can be withdrawn to Ethereum over the official bridge (start, prove, claim; proving and claiming are sent on Ethereum), and Ethereum's USDT can be deposited to Base over the same bridge. When a withdrawal can be claimed is the later of its game's own resolution and the portal's proof wait, and the sheet and reminders say so. Withdrawing with another chain's token address on a chain is refused by name, nothing sent.
- **A proof from the next node**: when withdrawing to mainnet, a proof from the first node that does not match its block is passed over for the next node; it stops only when none matches, saying what each node answered.

### Evidence and orders

- **Evidence from the command line**: `message-evidence` without `--send true` only quotes (the manifest, each file's hash, the fee and the transaction it would send) and writes and sends nothing; with it, it commits, keeps the originals in the data folder and records the delivery to the judge.
- **The same messages are submitted once**: submitting the same messages again (in another order, with the app in another language, or after a key rotation) is recognised: it says they were already submitted and gives the first transaction, and no second one is sent. Only originals kept in the data folder are recognised: what 0.1.5 submitted is not, and counts as a new set. When the originals kept were changed, or a file is missing or was added, the answer is `E_EVIDENCE_CHANGED` with the folder and the transaction.
- **Refused means refused**: sending, writing candidates, exporting, paying, company opening, importing an order file, fund moves, moving a former key's coins and transfers done through the drive door, the command line or MCP answer refused when refused before sending, never done.
- **The orders page no longer hangs**: a read voided while in flight no longer leaves the orders page loading; opening an order from a message still lands on that order after a void.
- **Products whose opening deadline is fixed**: paying the same link again says the link pays one order at a time, instead of answering paid while nothing was paid.

### Other

- **Each node question in a file**: with `ERAVON_ASKS_OUT=<file>` set, the command line, the desktop and its window, MCP and the peer programs that read a chain add one line to that file for each question to a node or a message station (when, the process, the sha256 of where the node is, the method, the block range, how long, how it ended); no address in the clear; unset, nothing is written, and answers and exits stay the same.
- Go keys (such as **Go to Settings › Tokens**, **Go to Settings › Network**) open that section of Settings.
- Publishing from the edit page before it ever showed the fees first stops and shows them; pressing again signs.
- A home the command line wrote, copied to another machine, opens that seat read-only instead of falling into the first run.
- With a program key set and this machine's data folder not found, the answer says the folder cannot be found, with why and the path.
- A refused `vault-init` and a command with a mistyped `--data` no longer leave an empty lock file there, nor make the mistyped folder.
- A node address written as `https://host?apikey=…` (no slash after the host) is refused when added, saying a `/` must follow the host; one kept from before no longer shows its key in errors or on screen.
- A judge whose covenant entry says it is a copy of a guild's covenant has no personal covenant: the candidate table, publishing and paying refuse it by name and it cannot be chosen.
- Key names in hints come from the keys themselves (such as **Export sealed package**), matching the keys.
- On Android, the first-start banner sits at the foot of the page and no longer covers the content.
- **Opening a link no longer freezes the window**: on macOS and Linux, opening a link or showing a file in its folder no longer waits once it is handed over, and on Linux the window no longer hangs until the browser closes; one that fails at once is still reported. From an outside pull request to this repository (<https://github.com/kaptonia/eravon/pull/7>, by [@SakuraRainn](https://github.com/SakuraRainn)); thank you.
- **Dialog keys**: cancel, close, back, previous and exit always sit at the lower left of a dialog and confirm at the right; Android too.
- **Running a command again when its transaction is not on chain**: when no node holds it, the same command sends the very same transaction again; with higher fees or a new `--gas-limit`, it is signed again at the same nonce with what you gave.
- **What is left on a former key**: the little ETH left after a former key is emptied (no more than 63000 times the current base fee) is no longer listed, and no longer fails the whole refresh.
- **A command run through the desktop** answers with its own result, whatever the window shows at that moment.
- **Reads that hung**: with a node that does not answer, the window no longer stays on Syncing.
- On Android, turning the phone or switching between light and dark no longer clears what you filled in when adding a network.
- **Test mode on three chains**: a home in test mode stands on Ethereum Sepolia, OP Sepolia and Base Sepolia, one for each of an ordinary home's Ethereum mainnet, OP Mainnet and Base; an existing test home takes Base Sepolia when it is opened. USDC and ETH on Base Sepolia are valued from the official price feeds, and ETH can be deposited to it from Ethereum Sepolia through the official bridge.
- **Test mode adds custom networks**: a home in test mode can add a custom network in Settings › Network, with `chain-add` and on the phone, read and removed like a chain added in an ordinary home; a main network still cannot be added, the preset test networks still cannot be removed and the home chain still stays.
- A message sent after the other side has closed case messages shows that member as **Receiving closed**, not as delivered; each send asks the directory whether the other side receives, and when the directory cannot be reached the send fails and can be resent.
- Removing a REST row or log index node no longer in the list answers that the item named is not in the list, not that the settings are malformed.
- In a read that names a block, a node that answers only that the block is not there yet is waited for as a node a block behind, not passed over for a single-source reading.

### Answers and usage that changed

Scripts that read these need a change:

- **What was not done answers `ok:false`**: `seller-watch --send true`, `seller-deploy`, `seller-pending-bump`, `<seat>-vault-rotate`, `<seat>-chain-home`, `<seat>-commit` and `seller-claim` answer a refusal, exit code 1, when one item was not done or was done and not kept; the reason is in `downToken` (`E_SOME_UNDONE` when the reasons differ) and the members of what was done stay. Some of these answered `ok:true` before.
- **`message-send`, `message-send-file`, `message-resend`**: `E_MSG_UNSENT` (exit code 4) when a member did not get it; `E_MSG_CHAIN_UNREAD` when the chain could not be read before sending, and the message is not kept. For a key no longer current, `message-resend` and `message-receiving` answer `E_MSG_NOT_CURRENT`.
- **`message-evidence`**: without `--send true` it no longer writes files to the downloads folder and answers `quote`, `manifest`, `files`, `fee` and the transaction it would send; with it, the files are in the data folder's `evidence` folder and the answer has `folder`, `txHash` and `outbox`.
- **`commit`**: a manifest already on chain is not sent again; it answers the first `txHash` with `already:true`.
- **Commands that read by event alone** (order lists, the board): when the log index node cannot be read they answer `E_CHAIN_LOG_INDEX` (exit code 4) and no longer turn to the public nodes. The verbs the desktop runs itself no longer take `--log-index`.
- **`buyer-open`, `buyer-order-sign`, `buyer-choose`**: when the link's version cannot be paid and the seller has a newer one, they answer the newer one; when it cannot be read, `E_FOLLOW_UNREAD`.
- **`seller-order-show`**: an order not opened yet answers `ok:true` with `agreement` and `status` `null`; `dispute.evidence` no longer counts the delivery (`buyer-show` too).
- **`seller-product-edit`, `seller-product-save`, `seller-product-publish --id`**: they start from the saved draft, not from the version on sale.
- **`settings-rest-remove`, `settings-log-index-remove`**: a row not in the list answers `E_NOT_IN_LIST`.
- **The update verbs**: a new member `takesSmall`; `phase` has a new value `summed` (a preview downloaded, only its checksum checked); `version` can have four parts.
- **`chain-list`, `chain-add`**: for a known chain that uses only your own public nodes, the preset log index node is now in `logIndexes` and no longer counts as idle; `chain-add` also answers `logIndexes`.
- **Node addresses**: one with `?` or `#` right after the host (such as `https://host?key=…`) is no longer taken; a `/` must come first.
- When a node says the replacement is underpriced, the answer is `E_TX_NOT_YET` (exit code 4) and the first transaction is still on its way.

### Upgrading from 0.1.5

- Install over it; existing data is used as it is. Export a whole-machine backup first. On opening old data, the settings' records start block for Ethereum mainnet is rewritten from 0 to the block the succession book was deployed in on mainnet (the column in `chain-list` changes with it); a chain that uses only your own public nodes takes the preset log index node; a home in test mode takes Base Sepolia.
- If the settings hold a node address with `?` or `#` right after the host, that chain says the address is wrong: remove it in "Settings › Network" and add it again with a `/` after the host.
- "Re-sign and relist automatically" is on by default: after a judge updates the covenant, a link expires, or the payout or deposit address changes, products on sale whose fees did not change relist themselves and spend gas. To stop it, turn the switch off on the product edit page, or set the seat's default with `seller-payways-set --auto-relist false`.
- A message 0.1.5 left half sent when it closed goes on being delivered after the upgrade. A reminder of a product about to expire that you marked as handled shows once more.
- **Do not open the same data with 0.1.5 afterwards**: 0.1.5 does not know the records this version adds, drops the new fields when it saves a product draft, and loses letters still waiting to be judged.
- **Windows**: install this version's msi over the old one (choose the same install scope as 0.1.5).
- **Android**: install over the old one (version code 10502, above 0.1.5's 10501; the package must be signed with the same key), and existing data is used as it is.

### Thanks

- [@SakuraRainn](https://github.com/SakuraRainn): [#7](https://github.com/kaptonia/eravon/pull/7), opening a link no longer freezes the window; [#6](https://github.com/kaptonia/eravon/pull/6), an order keeps the return address of the page it came from; [#5](https://github.com/kaptonia/eravon/pull/5), the command line without a window and the Linux server packages (released with 0.1.5, and in this version too).

## 0.1.5

In this release every order has messages: one group for the buyer, the seller and the judge, and a private line from each of buyer and seller to the judge; messages are signed and files travel encrypted through file servers. Once evidence is submitted, the originals reach the judge on the private line by themselves. The wallet can swap USDC to ETH gas-free (on Ethereum mainnet and Base) and move ETH from OP back to Ethereum mainnet. A trade chain can be set as the home chain, and test mode lives on two chains, Ethereum Sepolia and OP Sepolia. Android downloads, verifies and installs new versions inside the app; the Windows installer speaks Chinese and English; and there are new command-line packages for Linux servers.

### Case messages

- **Three lines**: from the moment a case opens, every order has three lines: "Everyone" (buyer, seller and the judge in office), the buyer's private line with the judge and the seller's private line with the judge. Order details add a **Messages** tab, switched between "Everyone" and "Judge". Members are worked out from each party's current key and the judge in office as read on chain; a message from a key that has since been replaced is not taken in or shown, and after the judge changes, earlier messages are not visible to the new judge.
- **Sending and receiving**: send text and files. Each message is signed by its sender, messages and files are end-to-end encrypted, and relays and file servers hold only ciphertext. Before sending, the app checks that you are still that seat's current key, and if not, sends nothing and says so. Delivery shows for each recipient on their own ("Reached the inbox", "Not set up", "Receiving closed", "The relay cannot be reached"), and each can be sent again with **Resend**. Text has no receipt; a file shows as received once the other side has fetched it and checked its hash. Fetched files are saved to the Downloads folder in your user folder. In the member list you come first; a member with a nickname in the address book shows by that nickname, and tapping a member saves a nickname (the judge too) into the address book.
- **Setting up**: **Settings › Notifications** becomes **Messages and notifications**, with a **Receive case messages** master switch and two groups, relays and file servers (relays nos.lol, relay.damus.io and relay.primal.net, file servers nostr.download and files.sovbit.host out of the box; add or remove them, each shows its check result). Once set up, the other two parties of an order can send you messages and files; setting up publishes your messaging address and links it to your identity. Turning the master switch off stops receiving for every order.
- **Mute and Close receiving**: each order can be muted (still received, no reminders) or set to **Close receiving**: messages sent while it is closed are not kept and cannot be recovered, and the other members see that you have closed it. You can open it again at any time.
- **Reminders**: new messages of each order gather into one item under **Notifications** in the sidebar; the **Messages** column at the top of the Notifications page lists the conversations with new messages, and a click opens that line of that order. A message counts as read when it is on screen in its line. While the desktop is locked no messages are received; they are fetched after unlocking.
- **Company sellers**: on an order where a company is the seller, the company is not in the messages; evidence still goes to the judge by **Export sealed package**.

### Evidence

- **Submitted evidence reaches the judge**: submitting evidence still puts the manifest hash on chain; once that submission is read on chain, each original (encrypted) goes to the judge on your private line with the judge by itself, and an evidence card on that line shows "Waiting to land", "Recorded on chain", "Reached the inbox" and "The judge has it" in turn (the judge's side sends its receipt only when all three hashes match). The originals are encrypted into a send record on this machine at submission, so sending goes on after closing the window or restarting.
- **When it cannot be delivered**: the judge has not set up messages, has closed receiving, the relay cannot be reached, the file server refuses, or a file is over the limit: each has its own reason. The send record stays, is sent again by itself once the condition clears, and can be resent by hand. When the judge changes, delivery stops and says to submit again to the new judge. **Export sealed package** still works.
- **Messages as evidence**: **More › Submit as evidence…** on the Messages tab: pick some messages and a conversation transcript is made (HTML, no scripts, no outside resources, the signed originals inside so the judge's side can verify them); it is submitted with the files in the chosen messages, in one transaction on chain. Files in the chosen messages that have not been fetched yet are fetched first.
- **Evidence lines in the group**: when a member submits evidence, the group shows a line that that party submitted evidence to the judge; the line follows the submission records on chain, and one not submitted by a member's address is not shown. On the Dispute tab, evidence the judge submitted reads "Judge".
- **Deliveries and the judge**: a delivery is not sent to the judge; once a dispute opens, the delivery's sealed package goes on the seller's private line to the judge in office by itself.

### Orders and delivery

- **Past a deadline, the state says so**: orders judged by the chain's time take four more states: acceptance overdue, delivery overdue, confirmation closed and ruling overdue. The card's head says what the chain still takes, and the main key becomes **Issue a refund** or **Settle at deadline**; notifications become to-dos that name the next step. When the chain's time cannot be read the state says so instead of guessing by this machine's clock. Past confirmation, **Request refund** is no longer offered, and the command line and MCP `acts` agree; a seller's `acts` past a deadline list `refund`, `advance` and `settle`.
- **Delivery gate**: past the delivery deadline (`E_DELIVER_LATE`), or before the judge has accepted (`E_DELIVER_PHASE`), the window and the command line send nothing and refuse by name.
- **Delivery files and note are optional**: either or both may be left empty; the old refusal for nothing to deliver (`E_DELIVER_EMPTY`) is gone.
- **Contract refusals in words**: a step the contract refuses is headed by what happened (for example "The deadline has passed; the contract refused"); when the node gives no reason, the message says so. Command line and MCP refusals carry a `contractError` member with the contract's error name; a transaction that failed on chain by its receipt has none.
- **Export terms file**: the **Actions** group of an order adds **Export terms file**; the command line adds `terms-export`, with no seat (by `--instance`, or `--terms-hash` with `--seller`, to `--out`), which works from a data folder that never saw the order and writes only when the terms' sha256 equals the terms hash on chain. MCP has it too.

### Wallet

- **Get ETH gas-free**: on Ethereum mainnet and Base, swapping USDC to ETH shows a **Gas-free** switch on the swap form: the trade is filled by the third-party service CoW Protocol, you sign one order and send no transaction, and the service fee comes out of the USDC you pay. It is on by default when this chain's ETH cannot pay the swap fee, off when it can. With it on the form lists the quote, the minimum received, the service fee and the validity; before signing the settlement contract is checked on chain, and only this order's amount is approved; when CoW's quote is below your node's price nothing is submitted. The order can be cancelled from **In transit**; a fill counts once your node reads it. CoW Protocol can see your address and network address and may refuse or delay the order; it cannot move your funds. OP has no such switch; when ETH on OP runs short, the form says to get ETH gas-free on Ethereum mainnet first and then move it to OP.
- **From OP back to Ethereum mainnet**: **Move to mainnet** in the OP group of the network page takes ETH from OP back to mainnet by the official bridge (the wallet command line can also move old USDT on OP back; USD₮0 is not among them). One transaction on OP, then two on Ethereum mainnet: **Prove** once it can be proven, and **Collect** after the challenge period (about 7 days); before starting, the app checks that the mainnet balance can pay those two, and if not, sends nothing. Each step carries its key on the in-transit row and rings under **Notifications** when it can be proven and when it can be collected; when a proof is voided it can be proven again (**Prove again**). The portal's parameters and dispute game are always read from chain. A changed data folder finds the withdrawal again from its transaction hash on OP.
- **Fees include the L1 data fee**: fees on OP and the like are booked as the sum of what the receipt charged, L1 data fee included; one whose node receipt lacks that part is marked incomplete.
- **Other**: in-transit reminders ring once for each flow and step; an in-transit record of a kind the app does not know is listed apart as "Transfer in flight" instead of staying in transit forever.

### Network and data

- **Set home chain**: the "⋯" menu on each chain group's head under **Settings › Network** has **Set as home chain** and **Remove**; setting a home chain moves that trade chain to the top, and another seat in the same data folder that has the chain moves with it. The command line adds `<seat>-chain-home`.
- **Chains of a new identity**: the three chains out of the box, Ethereum mainnet, OP Mainnet and Base, are all trade chains (Base was a wallet chain), and the setup's network item reads "Ethereum mainnet / OP Mainnet / Base". A key made during first-run setup is not placed on any chain until the network step picks the chains.
- **Test mode on two chains**: a test-mode identity lives on Ethereum Sepolia and OP Sepolia and publishes on OP Sepolia by default; these two chains cannot be removed or set as the home chain. An older test identity only on Sepolia gets OP Sepolia when opened.
- **Log index nodes**: each preset chain comes with one log index node, used only to read logs; each chain on the network page can add or remove them. When all of a chain's nodes are your own, the preset one is marked "Not in use" and is no longer used.
- **Move the data folder**: **Settings › Local data** adds **Move to an empty folder**, which moves the whole data folder into an empty folder and reads and writes there. Switching to an empty folder makes a new data folder there, and the old folder's data stays where it was.
- **No plain-text notifications**: when no system notifications are available and no notification file is set, notifications are no longer written to `notify.log` in the data folder; such a plain-text file left by an earlier version is deleted at unlock.

### Identity

- **Recovery words on a full page**: importing at first run, **Settings › Identity › Import** and **Recover the passcode with the recovery words** on the lock screen all use the same full page as creating an identity: 12 numbered boxes, a pasted phrase fills them all, hidden by default with an eye to show; a word not in the English word list is marked by its number, and the import key stays grey with the reason.

### Interface and desktop

- **Sidebar**: **Pending** moves between **Export** and **Notifications**; the seller's **Payment methods** page is gone and its payout address row moves to the **Deposit and payout** section of the **Wallet** page, hidden while **Use the seller key as the payout address** is on. The old page name `payways` still works in the drive gate and the command line and lands on the wallet page.
- **This app's licence**: **Settings › About** adds a **This app's licence** fold (`LICENSE-NOTICE`, `LICENSE`, `LICENSE-CC0`): the protocol and specification are in the public domain (CC0 1.0) and the client is MIT; the installer's licence page and the licence files in the package come from the same source.
- **Wording**: the English "Give it up" now reads "Void"; the interface text has been reworked once more with the shared components, and error messages first say what happened, then what to do.
- **Requests through the desktop**: when the desktop has just opened and its first chain read is not finished, command-line and AI-app requests through the desktop wait for it instead of answering that it is not synced yet.

### Windows

- **Installer in two languages**: the `.msi` installer holds Chinese and English, showing Chinese pages when the Windows display language is Chinese and English otherwise.
- **System notifications**: the Windows version now uses system notifications (the 0.1.4 Windows version wrote notification text to `notify.log` in the data folder).

### Linux server packages

- **Command line without a window**: two new Linux server packages, `eravon-0.1.5-linux-x86_64-musl.tar.gz` and `eravon-0.1.5-linux-aarch64-musl.tar.gz`, hold only the command-line program `eravon` (no window, statically linked, needing no system libraries) and the licence files, for those who work with the command line and AI apps (`eravon mcp`) on a server or a machine without a desktop. Unpack and put `eravon` on your `PATH`. The windowless command line and the Linux server packages began as an outside pull request to this project's public repository (<https://github.com/kaptonia/eravon/pull/5>, by [@SakuraRainn](https://github.com/SakuraRainn)); thank you.

### Android

- **In-app update**: **Settings › About** can **Download update**: it fetches the package for this device's architecture, checks `SHA256SUMS.txt`, then checks the publisher's record on Ethereum mainnet, and only then offers **Install**, handing it to the system installer; it can be cancelled; a download cut off midway starts over next time, and a package already downloaded and verified stays installable after a restart. A failed check, an unreadable mainnet and a failed install (blocked by the system, a different signature, too little space, an unsupported device and so on) each have their own reason. The first install goes to system settings: please turn on **Allow from this source** for Eravon.
- **Background reminders are not lost**: a reminder from the background watch counts as given only once the system has really shown the notification; one that was not shown (notification permission withdrawn, channel turned off) is given again in the next round. When the background watch cannot read the chain, opening the app shows a reminder.
- **Case messages**: a floating button at the bottom right of order details (with the unread count) opens that order's messages on a full page; the messages icon next to the bell in the home page's top bar opens the **Messages** page, listing the conversations of all open orders, newest first, with unread ones marked. Submitting as evidence and the **Messages and notifications** settings are as on the desktop. The phone does not receive messages in the background, only while the app is open.
- **Other**: adding an identity can choose test mode; entering recovery words uses a full page; an order's overdue states are as on the desktop.

### Command line and AI apps

- **Case messages**: both seats add 17 verbs: `message-lines`, `message-list` (`--after` pages by the order this machine received them in), `message-inbox`, `message-status`, `message-read`, `message-send`, `message-send-file`, `message-resend`, `message-fetch`, `message-mute`, `message-receiving`, `message-evidence`, `settings-messages`, `settings-inbox-add`, `settings-inbox-remove`, `settings-files-add`, `settings-files-remove`; answers carry each message's delivery state and reason, file fetch state, and the evidence's on-chain state and judge receipt. Without the desktop open, the reading verbs pull the relays once before answering. Those sent in your own name (sending messages, sending files, resending, closing and reopening receiving, setting up and the master switch) stop at the desktop's approval card under "Queue only". Refusals add the `E_MSG_*` family. Also added: `buyer-order-label`, and both seats' `order-label` take `--role judge` (a nickname for the order's judge in office).
- **Evidence**: `commit` with `--manifest-dir` or `--kit` also starts delivery and answers `outbox` (record id, delivery state and reason); evidence lines in `message-list` carry `state` and `why`.
- **Wallet**: `wallet-quote` and `wallet-swap` take `--gasless true|false`; the new verb `<seat>-wallet-swap-cancel` cancels an order (a sending verb); `wallet-bridge --from-chain 10 --to-chain 1` starts a withdrawal from OP to mainnet (ETH, or old USDT with `--token`), and `wallet-bridge-next` answers a withdrawal with `await-game`, `provable`, `proven`, `finalizable` or `reprove`; `wallet-flows` adds members for each kind; each `wallet-tx` entry adds `l1Fee` and `feePartial`. Refusals add a few `E_GL_*` and `E_FLOW_*` names.
- **Network and data**: new verbs `<seat>-chain-home`, `settings-log-index-add`, `settings-log-index-remove` and `home-move`; each `chain-list` row adds `home`, `logIndexes` and `logIndexesIdle`; `vault-init` and `vault-rebuild` take `--test-mode`, and `vault-init` takes `--mnemonic-out`; a new key's `--chain` accepts the home's own custom chains; the `home-change` answer adds `fresh`.
- **Orders**: `terms-export` with no seat; each row of the order list and order details adds `lead`, and `state` adds the four overdue states.
- **Changed answers or usage** (scripts that read them need changing): `wallet-balance` no longer takes `--usd` (the flag never did anything); `settings-cli-path` answers `state` as a lowercase name (`on`, `off`, `taken`, `provided`, `unsupported`), the explanation in `stateSays`; `<seat>-update-*` and the drive gate's update block no longer have a `checking` phase and add a `checking` boolean instead; a direct send that every node refuses answers `E_SEND_REFUSED` (exit code 1, with each node's own words) instead of `E_UNREACHABLE`; `BOOK_NOT_WHOLE` and `CLI_QUEUE_ONLY` refused through the desktop each exit 1 with their own name; refusals through a node (`E_V_DOWN`) carry `contractError`.
- **Other**: the refusal names `contract` lists are complete (the lower layers' closed sets and the names the program gives itself); with a credential, `seller-receipt-paste` opens cases by the switch and `buyer-confirm` and `buyer-dispute` sign as with the passcode, and a wrong passcode or an expired credential is refused by name instead of only recording; eleven refusals that were in Chinese only now follow the language; MCP has tools for this release's new verbs.

### Upgrading from 0.1.4

- Install over it; your data is used as it is, with no step by hand. The settings file's format has not changed; on opening the old data, each preset chain gets its log index node, Base gets its starting block for records, and a test identity only on Sepolia gets OP Sepolia.
- **Base becomes a trade chain**: for an identity that added Base, Base turns from a wallet chain into a trade chain after the upgrade, and products can be published and orders placed on it.
- **Case messages need setting up**: after the upgrade, set them up under **Settings › Messages and notifications** to send and receive.
- **Once upgraded, do not open the same data with the old version**: 0.1.4 does not know the records of case messages and evidence waiting to be sent; it cannot tell what this version's gas-free swaps and OP withdrawals in transit are, shows them in transit forever, and cannot remove their chain; and 0.1.4 still treats Base as a wallet chain.
- **Windows**: install the 0.1.5 msi over the old one, choosing the same scope as for 0.1.4 (for the current user or for all users); data stays in `%LOCALAPPDATA%\ERAVON\`. The plain-text notification file `notify.log` that 0.1.4 left in the data folder is deleted at the first unlock, with nothing for you to do.
- **Command-line scripts**: drop `--usd` from `wallet-balance`; scripts reading `state` from `settings-cli-path` or `phase` from the update verbs, or telling a refused direct send by `E_UNREACHABLE`, need changing.
- **Android**: install over 0.1.4 (version code 10501, above 10401; it must be signed with the same key); your data is used as it is. Later versions can be downloaded and installed under **Settings › About**.

## 0.1.4

In this release the wallet swaps and bridges: new identities get Base as a wallet chain, and Arbitrum or a chain of your own can be added as one; USDC moves between mainnet, OP, Base and Arbitrum by Circle CCTP, and the network page deposits mainnet ETH to an L2. There is also an address book, a new order number, an update check on the desktop and on Android, and a Windows installer.

### Wallet

- **Wallet chains**: a chain is now a trade chain or a wallet chain. A wallet chain does wallet work only (balances, sending, swapping, bridging): no products are published and no orders placed on it, and a payment link opened on one is refused with "A wallet chain supports wallet features only; you cannot publish items or place orders on it". Base comes with USDC, USDT, DAI, EURC and WETH, Arbitrum with USDC, USDT0, DAI and WETH.
- **Swap**: the wallet page, buyer's and seller's, has "Swap", through Uniswap on mainnet, OP, Base and Arbitrum, quoted from your own nodes. "Max slippage" is 0.1% to 1.0%, 0.5% by default; "Deadline" 10, 20 or 30 minutes, 20 by default. The form lists "Minimum received", how the token is approved, the route and the fee, and marks a price impact of 1% or more. Only this amount is approved; a token that takes a signed permit has it sent with the swap. If at the press the price is below the form's minimum, or one more approval would be needed, nothing is sent and the new quote is written back to the form; a second swap waits while one on the same chain is unfinished. A mainnet swap goes only to MEV Blocker by default; when the node list lacks it the form says so and offers "Send with current nodes" or "Add MEV Blocker".
- **Wrap and unwrap**: on the same form ETH and WETH change through the WETH contract with no slippage; unwrapping pays its fee in ETH and is refused when there is too little.
- **Cross-chain**: the wallet page has "Cross-chain". USDC moves by Circle CCTP between any two of mainnet, OP, Base and Arbitrum that the home has, in about 15 to 19 minutes; USDT goes from mainnet to OP by OP's own bridge, and back to mainnet not yet (swap it to USDC first). After the burn the app waits for Circle's attestation, then "Collect" sends one transaction on the destination chain; the form says what gas collecting needs and, when the destination's gas is short or unread, offers "Transfer in ETH".
- **In transit**: unfinished swaps, bridges and deposits are listed one by one under "In transit" on the wallet page with "Continue swap", "Continue", "Continue deposit", "Revoke approval" or "Collect" as their state allows; where the approval landed and the next step did not, you may continue or revoke. "More › Recover by transaction hash" brings back a lost in-transit record from its source chain and hash; a transaction that is not a bridge or deposit, not yet on chain, or not sent by the current key is refused by name.
- **Sending**: the address field offers this device's seats and the address book, and takes a paste; a seller sending to an address-book entry or a seat of this device does not type it twice. "Max" sends the whole balance; for ETH this send's fee, L1 data fee included, is kept back first, and nothing left to send is refused.
- **A send that did not land**: a direct send that never reaches a block is marked "Not on chain" and can be sent again ("Send again", same nonce, current fee) or given up, or opened in a block explorer; a record that does not keep the original transaction cannot be sent again.
- **Transactions**: the wallet page lists the latest 20; "More transactions" opens them all, searchable by order number, hash or kind and filterable by date.

### Network

- **A new identity's chains**: a new identity stands on Ethereum mainnet and OP Mainnet as trade chains, with Base as a wallet chain; in test mode on Ethereum Sepolia alone. The wizard's network row reads "Ethereum mainnet / OP Mainnet".
- **Add wallet chain**: Settings › Network has "Add wallet chain", a preset (Base, Arbitrum) or "Custom" with name, chain id, nodes on at least two different hosts and token contracts. Before it is added the app checks that the nodes connect, the chain id matches, the nodes agree, EIP-1559 is supported and the tokens' decimals read; only a passing chain can be added. Adding a trade chain is checked first the same way.
- **Tags and publishing**: each chain is tagged "Home chain", "Publishes here", "Wallet chain" or "Test mode". The home chain is the first trade chain; with OP in the home, new products publish on OP by default.
- **Removing a chain**: mainnet can be removed too, as long as one trade chain stays. A chain whose local records do not read, with a move in transit or an unrevoked swap approval on it, stays; "Remove" is greyed with the reason on hover.
- **ETH to an L2**: beside mainnet's gas balance, "Bridge to OP" ("Bridge to L2" when the home has several) deposits by each chain's own bridge to OP, Base or Arbitrum: OP and Base usually within 3 minutes, Arbitrum usually 13 to 30 minutes and only to this address. The key is greyed, with the reason, when the destination is not added, its bridge does not read or the last deposit has not arrived. Each deposit is shown under its chain: sent, later than expected, the arrival failed, the funds still in the bridge, each with "Open in block explorer".

### Address book and orders

- **Address book**: the sidebar has "Address book", one per seat: names and addresses, with the order numbers that involve them; search by name, address or order number; add, rename, change the address, delete. A malformed address is refused, and one already saved says its name. In an order, the counterparty's row takes a name: saving it adds the address to the book, saving it empty removes it.
- **New order numbers**: an order's number comes from its chain and contract address, like "OP · 0x5e1e5000…00b7", with Ethereum, OP, Base, Arbitrum or Sepolia in front; copying it gives the full address, and the order tables search by contract address. Wallet transactions, the queue and the dossier and statement PDFs use the new form.
- **Open in block explorer**: an order has this key, opening Etherscan, Optimistic Etherscan, Basescan, Arbiscan or Sepolia Etherscan by chain.
- **Pasting a receipt opens the case**: when the seller pastes a receipt, the money is all there, the seller seat is unlocked and "Auto-open case on payment" is on, the case opens there and then; when it does not, the order says why (auto-open off, deposit short, the order limit reached). An order being opened reads "Opening" with its transaction.
- **Buyer orders**: the buyer's order table and home list the current identity's orders only; an order of another identity on this device is refused on import until you switch to it.
- **When the chain does not read**: the order table still lists the orders already on this device and says so on top.

### Desktop

- **Updates**: Settings › About has an "Updates" row. "Check for updates automatically" is on by default and looks at the release page once every 24 hours after unlocking; "Check for updates" looks now. "Download updates automatically" is off by default; turned on, a new version is downloaded and verified in the background, and you install it. A download is checked against `SHA256SUMS.txt`, then against the publisher's Zikaron record on Ethereum mainnet; if either fails the installer is deleted, not opened, and "Install" checks it once more. The package follows how the app was installed: dmg on macOS; AppImage when Linux runs one, else deb; msi when Windows installed one, else zip.
- **Other identities**: the home shows how many items other identities on this device have to handle, and the identity menu carries a count on each row; Settings › Notifications has "Notifications from other identities on this device", on by default.
- **Home**: a bridge ready to collect raises a reminder with "Go to Wallet"; such reminders clear when done and cannot be marked handled. The "backup behind" reminder is gone.
- **Identity card**: the gas cell in the middle is gone; each chain's gas balance is under Settings › Network.
- **Wording**: the words of both interfaces were rewritten throughout, plain and written rather than spoken, an error first saying what happened and then what to do.

### Windows

- **Installer**: a new `.msi` installs for the current user or for all users, with Start menu and desktop shortcuts and, optionally, the command line on `PATH`; the zip is still released. The Windows installer began as an outside pull request to the GALEED public repository (<https://github.com/kaptonia/galeed/pull/1>, by [@yihtseu](https://github.com/yihtseu)), with thanks.

### Android

- **Updates**: Settings › About has "Check for updates" and "Check for updates automatically" (on by default, only while About is open, at most once every 24 hours); a newer Android release is announced and its release page opens from there.
- **Address book**: Settings › Address book adds, renames, changes, deletes and searches addresses; an order's seller row takes a name directly.
- **Wallet**: the top bar has "Swap" and "Cross-chain", and "More" recovers a move by its hash; the latest 20 transactions are listed, and swaps, bridges and deposits in transit form their own group, to be continued.
- **Network**: Settings › Network adds networks and wallet chains; each chain has a gas balance row and can take ETH from mainnet; mainnet can be removed.
- **Also**: a new identity's network row reads "Ethereum mainnet / OP Mainnet"; Settings › Notifications has "Notifications from other identities on this device"; order numbers take the new form and open a sheet to copy the full address or open the explorer.

### Command line and AI apps

- **Wallet chains**: `chain-check` and `chain-add` take `--chain-kind trade|wallet` and `--coins`, with presets `base` and `arbitrum`; `chain-list` gives each chain `kind` and `can`. Links, orders, products and key rotation pointed at a wallet chain are refused `E_WALLET_CHAIN`. A home on mainnet can now `chain-remove` it.
- **Swaps and bridges**: new verbs `<seat>-wallet-quote`, `wallet-swap`, `wallet-wrap`, `wallet-unwrap`, `wallet-allowance-revoke`, `wallet-bridge`, `wallet-bridge-next`, `wallet-flows`; `wallet-flows --scan true` finds deposits still on their way, and `--tx` with `--from-chain` finds one by its transaction.
- **Address book**: new verbs `<seat>-book-list`, `book-add`, `book-rename`, `book-readdress`, `book-remove`. `seller-order-label` now takes `--instance` (no longer `--buyer`), writes the name into the address book and answers `address`, `label`.
- **Wallet balance and transactions**: `wallet-balance`, both seats, reads every chain of the home with prices in one answer, `chains`, `coins`, `formers`, `me`, `native`, `nativeText`, `worth`, and no longer takes `--endpoint` or `--table`; `wallet-tx` lists the wallet's transactions (`txs`). The old answer keys are gone; scripts that read them need changing.
- **Sending**: `seller-wallet-send` needs no `--to-again` when `--to` is in the address book or is the current key of a seat on this device.
- **A direct send that did not land**: new verb `<seat>-direct-resend`; `direct-check` answers `state` `lost`.
- **Updates**: new verbs `<seat>-update-check`, `update-fetch`, `update-cancel`, `update-install`, `settings-update-check`, `settings-update-fetch`, done only by the open desktop (`--desktop`); run directly they are refused `E_V_ON_DESKTOP`.
- **Other new verbs and flags**: `<seat>-vault-primary` makes an identity the primary; `<seat>-note-list` lists the home's reminders; the import and new-key verbs take `--test-mode on|off`; `seller-receipt-paste` with `--passcode` opens the case in the same run and answers `opens`, `state`, `number`. Order lists carry the new order number `number`.
- **Signing and sending through the desktop**: every signature or send done through the open desktop (`--desktop` and AI apps), wallet sends, swaps, bridges, resends and the case a pasted receipt opens included, follows "Putting on chain from the command line": set to "Queue only", it waits on the window's "Command line signature request" card until you choose "Approve and sign". MCP has tools for this release's new verbs (`vault-primary` excepted), and `direct-check`, `direct-give-up`, `seller-pending-bump` and `buyer-import` are tools now.
- **Withdrawn**: `erx order-no` (an order number is no longer a month and a sequence).

### Upgrading from 0.1.3

- Install over it; your data is used as it is, with no step by hand.
- **An existing identity keeps its chains**: OP and Base are not added by themselves; add them under Settings › Network with "Add network" or "Add wallet chain". Once OP is added, new products publish on OP by default.
- **Order numbers**: the old numbers (a month and a sequence) are no longer shown, and those printed on earlier statements and dossiers are not found by search; search by the new number or the contract address.
- **Once upgraded, do not open the same data with the old version**: 0.1.3 reads only the old form of address-book entries and does not see one this version wrote or changed; 0.1.3 does not know wallet chains either, reads Base and Arbitrum as trade chains, and erases a custom wallet chain's kind when it rewrites the chain list.
- **Windows**: data stays in `%LOCALAPPDATA%\ERAVON\`; installing the msi does not touch it and uninstalling it does not delete it. The msi and the unpacked folder can stand side by side, but with the msi installed for the current user, a folder already on `PATH` still answers `eravon-cli` in a terminal: first turn "Enable the eravon command" off in the old version, or delete the folder. An AI app's configuration holds the full path of `eravon-cli.exe`; after the switch, copy the configuration again under Settings › Command line and AI control. 0.1.3 has no update check: download this version by hand.
- **Scripts**: those reading the old `wallet-balance` or `wallet-tx` answers, passing `--buyer` to `seller-order-label` or calling `erx order-no` need changing.
- **Android**: install over 0.1.3 (version code 10401, above 10301; it must be signed with the same key); your data is used as it is.

## 0.1.3

This release follows the evidence law `courtevidence/2`: a judge's recipient key is now a post-quantum hybrid key, and a key of the old form is no longer taken. A seller can limit how many orders a product takes, and the timed refresh opens cases on payment too; exporting a dossier or a statement also writes a PDF transcript; the phone gains a background watch with notifications, and key rotation is back on the phone.

### Evidence and judges

- **The new recipient key**: evidence exported to a judge is encrypted only to a post-quantum hybrid recipient key starting `age1pq1` (ML-KEM-768 with X25519). Where the judge's current key is not of that form, its encapsulation key lies outside the modulus, or its X25519 half is a small-order point, nothing is exported and nothing goes in the clear, and the judge card says which.
- **Both manifests read**: an evidence manifest written by another tool as `courtevidence/2` reads and exports as one written here as `courtevidence/1` does; this app still writes `courtevidence/1`.

### Seller

- **Limit orders for this item**: under **Basics** in the product editor, "Limit orders for this item" brings a "Maximum orders" row, 1 by default. The product opens that many orders across all its chains and versions; any other paid order stays unopened, marked "This item has taken all its orders"; once that many have opened and none is still in flight, the app takes the product off sale on every chain. The product page shows "Orders left", changed in place with no new publish; at 0 it cannot be published. While it is on, "Let the buyer open, paying the gas" is off and cannot be switched.
- **The timed refresh opens too**: a product with "Open on payment" on has its orders read at the timed refresh as well, a paid one opened and a full product taken off sale; the seller seat must be unlocked.
- **Seller wallet**: the foot of the page gathers "Deposit and payout", with "Use the seller key as the deposit vault" and "Use the seller key as the payout address"; the top shows "Available total" and "Deposit in flight" by those switches, nothing when both are off; the send key is judged chain by chain.
- **A new identity's payout**: an identity added, or made new by a rotation that does not keep the old one, takes the seller key as its payout address by default.

### Buyer and paying

- **An unpaid order for the same link**: opening the link again, the payment page says "You already have an unpaid order for this link: …" with "Pay this order" and "Place a new order", and **Pay** stays grey until one is chosen. It counts only an order with the same terms, chain, seller and buyer, its opening deadline not passed, no case open on chain and less than the price at its address; paying it pays that same order.
- **Fees counted before signing**: before a new order is signed, the fees of the transfer, the deployment and the opening are counted together; short of ETH, it stops before signing and says how much is missing. The fee caps worked out are pinned and the sends that follow use them.
- **The receipt after paying**: when a paid order waits for the seller to open, the order detail opens the "Receipt QR code", saying "Send this receipt to the seller so the case can open". A payment another app called with a return address does not open it; the receipt goes back with the return.
- **Cancelling shows the fee**: the cancel confirmation shows the ETH it costs; short, it shows the gap and the confirm key is grey. An order whose contract is not deployed yet takes two sends, deployment and cancel, judged together. A balance not read does not block.
- **Withdraw, token by token**: "Withdraw" lists what can be withdrawn in each token, one key each; a token that does not read is named and can be read again; with truly nothing to take, the order shows no "Withdraw".
- **An unpaid order**: "Open in wallet" is now "Open in external wallet"; an order signed with this device's key also has "Pay with this device's buyer wallet".

### Export

- **Transcripts of dossiers and statements**: exporting a dossier also writes a PDF transcript and the originals' package (zip) beside it, each page's footer printing the SHA-256 of the package's `dossier.json`; exporting a statement also writes a PDF and a CSV. The PDFs embed their fonts, in the interface language at the time of export. The result card lists each file with "Show in folder"; a transcript not written leaves the originals exported.
- **Amounts on a statement's transaction rows**: in this order's settlement token only (withdrawals and the deposit an opening pulled in).

### Desktop

- **Each chain judged for writing**: a chain not read well blocks sends on that chain only; paying, publishing and sending on the other chains go on, and a block names its cause per chain.
- **Home**: the count to handle and the bell count only what is yours to do, not what waits on the other side or a judge; the activity shows the first 10 rows, with "More activity" past them, searchable by order number, product or event and by date; the buyer home's order table has lost its "Whose turn" column; the "Due" and "Status" columns of the order tables are centred.
- **Rotation**: not keeping the identity, the rotation card says "Makes a new identity and switches to it, nothing sent on chain".
- **Networks**: each chain under Settings › Networks shows this identity's gas balance on it; the identity card has three cells, the middle one the gas balance.
- **Delivery**: with no file dropped and no note written, it is refused before sending: "Nothing to deliver: drop in a file or write a note".

### Android

- **Background watch**: Settings › Notifications › "Background watch" reads the chain on a timer (about every 15 minutes, as the system schedules it) while the phone is locked or the app is closed, and posts a system notification when an order of the current identity moves; "Notify about" is "Only what needs me" or "All activity". Your own sends are not notified; the watch list is sealed in a folder kept out of backups and deleted when the watch is turned off.
- **Rotation back on the phone**: Settings › Identity key has rotation again. By default it does not keep the identity, making a new one and switching to it; keeping it rotates the buyer seat's key on chain, and a seller seat never used is rotated here directly, while one used or not read clearly is rotated on the desktop.
- **Paying and orders**: with an unpaid order for the same link, pay that one or place a new one; the payment page refreshes by pulling down and reads the balances again, and a check still running says "Verifying"; an unpaid order has a bar at its foot with "Pay with this device's buyer wallet" first; the receipt after paying, the cancel fee and withdrawing token by token are as on the desktop.
- **Home activity**: each row starts with the product name; "More activity" lists the last 7 days by default, searchable and filtered by date.
- **Saving and sharing evidence**: the sealed evidence exported under an order's "Dispute" tab now saves to a folder and shares every file; the export page lists each file with its own type.
- **Recovery words**: making an identity goes in two steps, seeing the words and checking them; showing and importing use a 12-cell word board.
- **Other**: a picture from the gallery with no code says "No QR code could be read from this picture"; Settings › Networks refreshes by pulling down; a step the phone does not take says "The phone does not take this step; nothing happened".

### Command line and AI apps

- **Order limits**: `seller-product-new`, `seller-product-edit`, `seller-product-save` and `seller-product-publish` take `--limit-orders` and `--max-orders`; the new verb `seller-product-left --orders-left` sets the orders left at once, with no edit draft; with the limit on, `seller-product-show` answers `ordersLeft`. MCP gains the same one tool.
- **`seller-watch`**: `--send true` opens a limit product's orders only up to the limit and takes a full product whose openings have landed off sale on every chain, version by version, answering `takenDown`. With no window open, a timer or an AI app can keep watch by calling `seller-watch --scan true --send true` every few minutes.
- **`<seat>-seal`**: the judge cell gains `usable` (`ok`, `recipient-form`, `modulus`, `small-order`); anything but `ok` is refused as `E_V_DOWN` (`downToken` `E_EVIDENCE_NO_RECIPIENT`), writing nothing. `--manifest-file` takes `courtevidence/1` and `courtevidence/2` manifests.
- **`buyer-cancel`**: where it must deploy before cancelling, the two sends' fees are checked together first; short, it refuses and sends neither. A fee refusal names the chain's native coin first.
- **`ERAVON_DATA`**: names the folder holding this machine's data, as a full path; anything else is refused as `E_ARGS` (exit 2) before any verb. A window started with it puts it into the AI app configuration that "Copy config" gives.
- **Shops take the receipt themselves**: a web shop taking payment through a call link with a return address (`eravon://launch?e=…&back=…`) gets `eravon_receipt` (the receipt text) on its return address once the money lands, and gives it as is to `seller-receipt-paste --receipt`; the buyer need not send the receipt.
- **`<seat>-vault-rotate --continue false`**: the new identity it makes takes the seller key as its payout address by default.
- **`eravon-app drive`**: four steps `pd-left`, `set-notify-all`, `home-acts`, `pl-fresh`; the write block adds `byChain`; the settings page answers `logAsks`; the buyer's open order carries `sheet`; a payment-page check answers `due` until read.

### Upgrading from 0.1.2

- Install over the old one; the data carries on, with no step by hand. Without `ERAVON_DATA` the data stays where it was.
- **Judges**: publish a new recipient key binding in the ledger, its key of the new form starting `age1pq1`; ciphertexts made before are not redone, and the old key still opens the old packages. Until a judge publishes the new key, evidence exported to that judge is refused and nothing goes in the clear. **Parties**: nothing to do; once the judge has published, export as usual.
- Once upgraded, do not open the same data with the old version again: 0.1.2 does not know a product's order limit, drops it when it saves that product, and would open orders past the limit.
- Android: install over 0.1.2 (2) (version code 10301, above 10202; the package must be signed with the same key); the data carries on. The background watch starts off; turn it on in Settings › Notifications.

## 0.1.2 (2) · Android

An Android package only; the desktop packages stay at 0.1.2. Install it straight over 0.1.2; your data stays as it is.

- **Selectable text**: values, hashes, addresses and body text in details can be selected and copied with a long press; recovery words cannot.
- **Scanning**: frames are taken at 1280×720 or more, only the part under the viewfinder is decoded, and each frame tries several readings in turn, one of them on the red channel alone, so the desktop's payment codes with blue finder corners read more easily; a photo from the gallery takes the same readings.
- **Opening the same link again**: after viewing an order and going back, scanning the same code again or calling up the same link again from another app goes straight to the payment page instead of stopping at the link input page.
- **Show recovery words**: the words show once the passcode is right.
- **Eye icon**: the eye at passcode cells and at recovery words follows plain or hidden text, slashed while hidden.
- **Settings result strip**: it says only what the setting just done came to; a success leaves by itself after a second or two, a refusal stays until the next setting or the lock; no empty green strip at the top after unlocking.
- **Token details**: the result of saving decimals or removing the token shows on the sheet itself, so a refusal's reason is no longer hidden behind it.
- **Icon**: the pale green plate fills the whole icon, the seal keeping its share of the plate as in the original.
- **Reminders**: "Backup behind" stays out of the home page's For you, the Notifications page and the bell's count; the manual backup stays in "Settings > Local data".
- **Notifications page**: no activity list there; activity stays at the foot of the home page.
- **Key rotation**: the phone's key rotation entry is withdrawn for now; rotate keys on the desktop.
- **Submitting evidence**: no ZIKARON line when it is not linked, as on the desktop.
- **Version**: the Android package carries its own build number: this one is version code 10202, version name "0.1.2 (2)"; "Settings > About" shows the installed package's version name.

## 0.1.2

From this release there is an Android app: a buyer can open a payment link and pay, follow orders and after-sale actions, keep the wallet, export and complain about a judge on an Android phone; another app can call Eravon to pay and the buyer comes back to it afterwards.

### Android

- **Buyer side**: home and alerts, payment links, orders and after-sale actions, wallet and pending transactions, export, judge complaints, settings (identity key, security, network, tokens, notifications, local data, language and time, appearance, about). Seller work stays on the desktop.
- **Install**: an APK only (Android 11 and later, arm64). Data lives in the app's private storage and stays out of the system's cloud backup and out of device-to-device transfer; whole-machine backups move both ways between the desktop and the phone.
- **Fingerprint unlock**: can be turned on in "Settings > Security"; every passcode gate inside the app still takes the passcode typed by hand.
- **Scanning**: the payment link page reads a payment QR code with the camera or from a photo, decoded on the phone without Google Play services; the camera permission is asked for only the first time.
- **Interface**: native Material 3, four tabs at the foot (Home, Orders, Wallet, Settings); pulling down on Home, Orders, an order's detail or Wallet reads the chain again; a running action spins on its key, and paying shows its four steps in turn (sign the order, check before opening, pay, open the case); states, to-dos and errors are put in short phrases.
- **Recovery words**: covered everywhere until tapped; a screen showing them cannot be captured and shows no picture among recent apps.
- **Avatar**: the Identity key page takes an avatar from the photo library or removes it; it stays on this phone only and goes with the identity when it is deleted or a backup is restored.
- **Order detail**: reads itself every 15 seconds while open; ruled and settled orders get an outcome row; accepting a settlement takes one key.

### Call and return

- Another app or a web page can call Eravon to pay with `eravon://launch?e=…&back=…`; once the money lands, the buyer returns to the caller once, carrying the receipt and what the chain says (manual 5.13). The payment result card always has a Return key.

### Paying

- **One order per payment page**: pressing Pay again before the money lands carries on with the same order (paying what is missing and opening the case), so the order list keeps one row; opening the link again starts a new order. No second transfer goes out while the first is on its way; past the opening window it does not carry on; where the budget address already has a case, it counts as opened and pays nothing.
- **After paying**: once the money lands on the order, the app goes to that order's detail with "Payment made"; where the money arrived but the opening was not sent, it says "Paid, case not opened yet". A payment called from another app, and one whose money did not land, stays on the payment page's result.
- **Pay on an order awaiting payment**: an order signed with this device's key can be paid from its detail page; it pays that same order without signing a new one.
- **The seller pays the judge fee**: the judge fee row on the buyer's order Fees tab, the payment confirmation and the confirm-receipt card reads "… · paid by the seller", before the case opens from the chosen candidate's quote; it reads 0 once a judge who accepted lets the ruling window pass and loses the fee, and after the case ends it shows the judge's share of the split.
- **Refund address, two cases**: with Pay grey, an empty refund address reads "Enter a refund address" ("No refund address" on the phone), a wrong one "The refund address is not valid".
- **Network fees in dollars**: network fees are given in dollars at the chain's ETH price feed, as an estimate, "< $0.01" under a cent; on a chain with no feed they stay in ETH. The ETH figure is in the hover, under Details, or on the field's second line on the phone.

### Desktop

- **Product editing, judges step**: one part per publishing chain, each listing the candidate judges and guilds with three estimates per row (judge fee, litigation fee, deposit) and a switch per network; the estimates follow the price and coin on the first page as you type, with no save first.
- **Product editing, confirm step**: one card per chain listing the judges and guilds picked with their three estimates.
- **Judge and guild details**: a "Networks" row in the basics.
- **Publish sheet, gas top-up**: the label no longer runs over the address, and "Copy address" and "Read balance" sit on the same row as "Cancel" and "Publish".
- **One product per editing**: while a save or publish has not landed, neither can start again, and a leave waits for it to land; a draft once published leaves no draft beside it.
- **Buyer's candidate row**: the fees read "litigation fee … paid up front if you dispute" and "seller has prepaid a deposit of …".
- **Pending**: an order transaction row names its kind (deploy, open case, refund unopened order) instead of the inner word.
- **Export**: on the buyer seat, the order picker's search hint names the seller.
- **Status line**: the sync mark at the bottom left turns while a chain is read; an action you started reads "In progress: …" throughout, a write named by its key (Paying, Opening the case, Publishing the product) and a read by what it reads (Reading the payment link, Reading orders).
- **Keys spin while they run**: Pay, Open the case myself, Refund unopened order, Cancel order, the main keys of the order and product pages, and the confirm key of each sheet spin once pressed and take no second press.
- **Opening settings live on the product**: the "Opening settings" section leaves Settings for a card under the publish chains in the product editor's Basics: Open on payment (saved at once, for every order of the product); Let the buyer open, paying the gas, and the Opening window (signed into the next version). A product that sets none takes what the command line's `seller-payways-set` wrote.
- **Publish goes all the way to the board**: once signed, Publish shows one confirmation sheet (each chain's gas, balance and deposit) and posts in one go, saying "Product published" only once it is posted; a post that fails is named, that chain reads Not published, and the product page's main key still reads Publish and only posts. A published product shows its chains and payment links at the top of the product page. The "Publish only" key is gone (the command line and AI apps keep it).
- **Grey keys say what is missing**: Publish can be pressed with cells missing, saving a draft and turning to the first missing cell, marked; pressing Pay on the payment page while it is grey for want of a candidate turns to the candidate judges; the red marks and the draft banner in the product editor follow what you fill in.
- **Reading is not empty**: the order lists, the home order lists, judges and guilds, and pending transactions draw placeholders while reading and say "None" only once read empty; opening a payment link and landing on an order after paying draw placeholders until read.
- **Order details read themselves**: an open order detail not yet final reads that order every 15 seconds while the window is in front, without waiting for input, updating the whole page (state, judge, main key) and saying what the state became; on a seller's order not yet opened, that read opens the case by the product's Open on payment switch; a seller's sync no longer flashes "Deployed".
- **Header and outcome**: the header line stays only while the state it speaks of holds; a ruled or settled order's overview card has an outcome row (the share back to the buyer, what the buyer and the seller get).
- **Orders whose receipt the seller lacks**: the product name is matched in the local products, and reads "Waiting for the buyer's receipt" only when none matches.
- **Copy receipt while waiting to open**: in "Paid, waiting to open" where the buyer may not open the case, Copy receipt is the card's main key.
- **Wording**: the evidence sheet draws no ZIKARON line when it is not linked; a buyer accepts a settlement with one key, Accept settlement (on chain, in effect at once), the signed form staying on the command line and AI apps; a judge reads by its note name on every page, the address only where there is none; the task names in the quit and busy notices are nouns (such as "Identity switch").
- **Adjust allowance**: with the built-in vault the vault is read again once the change lands, so the row shows the new allowance without a manual refresh.
- **Transaction hashes in notices**: shortened and kept in the sentence, the full hash under Details.
- **Export not done**: the next step reads "Check the details and try again".
- **Home**: entries of one second in the activity come in chain order (block, place in the block), and at the row limit the oldest on chain is cut (on the phone too); the In progress and Done cards count what the Orders tabs list, and pressing one before the orders are read lands on that tab.
- **Web addresses**: a judge's or product's address without http or https opens as https; a host name without a dot, or one with @, is still refused.

### Command line and AI apps

- `eravon contract` lists the 34 lower-layer names among its reasons (given as the `downToken` of `E_V_DOWN`).
- `buyer-pay` carrying on with an order, and a company order's export: where the budget address already has a case or the case has ended, refused `E_V_STATE`, nothing paid twice.
- Changing a product on several chains (`seller-product-save`, `seller-product-publish --id`): each chain keeps its own candidates instead of taking the first chain's.
- Where the seller lacks the receipt, an order row's product name is matched in the local products.
- A single-source reading's `left` names the nodes not waited for.
- `eravon-app drive`: the current route at the top of the answer is now `routeNow`.

### Upgrading from 0.1.1

- Install over the old one; the data carries on, with no step by hand. A 0.1.1 product has no opening settings of its own and keeps taking the home's (`seller-payways-set`); the "Opening settings" section has left the desktop's Settings, so the home's settings change on the command line only.
- Once upgraded, do not open the same data with the old version again: 0.1.1 does not know a product's own opening settings, drops them when it saves that product, and signs the home's into what it publishes.
- Android is new: install the APK. A release-signed app and one signed otherwise cannot be installed over each other; uninstall first, which deletes the data on the phone, so export a whole-machine backup before.

## 0.1.1

From this release a home can use several chains at once: beside Ethereum mainnet, the preset OP Mainnet or any custom chain can be added, every chain read side by side through its own nodes, and one product can be on sale on several chains. Judge ledgers are read on a fast path, so pages and payments no longer wait for a whole ledger. The wallet gives amounts in dollars, and the command line gains verbs for chains and networks.

### Networks

- **Several chains in one home**: "Settings > Network" lists each chain added and how many are online; "Add network" offers the preset OP Mainnet, or a custom chain by name, chain ID, start block, nodes and settlement token. Before a chain is added, the nine contracts it needs are checked one by one; if one does not pass, the app names it and adds nothing. Each chain has its own nodes and REST rows, and a chain that cannot be read touches only its own orders and actions.
- **Removing a chain**: Ethereum mainnet and a home's only chain cannot be removed, nor a chain that still has an unfinished order, a product on sale, money not claimed back or an unfinished key rotation, or that cannot be read; its group says why.
- **Test mode**: the first-run wizard's network step offers "Ethereum mainnet" or "Custom", with a "Test mode" switch under them. A home in test mode stays on Sepolia and adds no chain; filling in a custom chain in the wizard makes the home on that chain.
- **Factory nodes**: each preset chain has three, PublicNode now among them.

### Fast path

Judge ledgers are read on a fast path: as a rule only the entries that decide the verdict are proved, and the whole ledger is audited when you press for it.

- **Only the deciding entries**: the candidate judges' list and details, a buyer's payment and the Dispute tab read a judge's ledger by proving only the anchors that decide the verdict (the covenant entry its document offers, the first entry and every entry handing on authority), not the whole ledger each time, so pages and payments do not wait for it. The verdict says **Verified**, **Not verified** or **Undecided**.
- **Not proved is not passed**: when one deciding entry cannot be proved the verdict is **Undecided**; the candidate's row is not offered as choosable, and a buyer's payment stops at this step with its name.
- **The whole audit on request**: **Audit** on the **Ledger** row of a candidate judge's details reads the whole ledger in the background without holding up anything else; while it runs it shows the block reached, and when done the label and the counts of entries, discarded and unchecked; the result stays on this machine, and Audit can be pressed again. On the Dispute tab, exporting the sealed package first audits the whole ledger and then picks the recipient key; when the verdict entry for the case is not found it says **Undecided** and offers **Audit**.
- **First chain not read**: a chain the judge declared that this home has not added is listed under **First chain not read**, each with a key that adds it in Settings.
- **Command line**: each releasing verb proves only the entries that decide it; the whole audit is `erx ledger`.

### Seller

- **One product, several chains**: the editor has a "Chains" section, with "Add a chain" and "List on every chain". A change is made on every chain at once, signed and sent chain by chain, each landing or not on its own: a chain not sent keeps its earlier version, whose link still takes orders until it lapses, and its row on the product page says why with "Send again"; a chain added after the switch was turned on shows "To publish", and you publish after seeing its fees.
- **Publishing**: a complete form can be published from any of the five tabs, with no save first; going to several chains, the key reads "Publish to N chain(s)". Where the vault's deposit allowance or balance falls short of the least deposit, "Deposit short" comes first, to cancel or "Confirm and publish". Before the post, each chain's "Gas estimate" and the seller key's gas balance are listed, with an address and QR code to top up a chain short of gas, and the reason where no estimate can be made.
- **Order numbers**: on chains other than mainnet, an order number starts with the chain's short name (`SEP-` for Sepolia, `OP-` for OP Mainnet).
- **Payout address**: "Use the seller key as the payout address", in the wizard and the seller wallet, pays to the seller key in office.
- **Complaints**: the guild taking a judge is looked for among the guilds already known, and the app says so when there is none.
- **Stages are now called installments**; the rules are the same.

### Buyer

- **A payment link on another chain**: where the link's chain is not added to the home, the link is refused by name with "Add this chain"; a home in test mode takes only its own chain.
- **Read chain by chain**: the home page and orders are read on each chain, and a chain that cannot be read is named.

### Wallet

- **Dollars**: each chain's tokens, the deposits available and the deposits in flight are given in dollars, priced by on-chain price feeds; a token with no feed says "Not priced".
- **The vault table** lists only the tokens held, largest worth first, and chains go by their vault balance. A transfer goes from the row pressed, and "All" leaves ETH its own fee.

### Identity, keys and security

- **Key rotation chain by chain**: a rotation walks every chain the home has added, each chain landing or stopping on its own, the step it stopped at said, and going on does only what is left; money on former keys is listed one row per key and chain.

### Command line and AI apps

- **Chain and network verbs**: each seat gains `chain-list`, `chain-check`, `chain-add` (`--preset op-mainnet` among them) and `chain-remove`, and the per-chain `settings-rest-add`, `settings-rest-remove`, `settings-rest-mode` and `settings-log-asks`. A `--chain` the home has not added answers `E_CHAIN_NOT_ADDED`, naming `chain-add`; once a home has more than one chain, some verbs need `--chain` to say which (`E_CHAIN_PICK`).
- **New verbs**: `face-consent` (signs, with the seat's key in office, a consent to join a Zikaron identity), `home-measure`, `home-change` and `self-check`.
- **Payout address**: `seller-payout-set --own true` makes the seller key in office the payout address.
- **On Windows the command line program is `eravon-cli.exe`**; with "Enable the eravon command" on, type `eravon-cli` in a terminal.

### Interface

- The product name is written Eravon.
- One deadline gives one system notification.
- A listing or revocation sent and not read back keeps its transaction hash, and "Send again" asks about that one first instead of sending a second.

### Upgrading from 0.1.0

- Install over the old version; the data is kept and there is no step to take by hand. A 0.1.0 home becomes a home with its one chain, its nodes and REST rows kept; a home 0.1.0 made on Sepolia is an ordinary home, not in test mode, and can add chains too. A 0.1.0 product reads as a group on one chain, and its orders as on the product's chain.
- The first time a home is opened writable, its settings are written once in the new form; a read-only opening leaves them as they are. 0.1.0 does not read the new form right: **once upgraded, do not open the same data with the old version**.
- Command line: `<seat>-settings-network` is gone and answers misuse naming `<seat>-chain-add`; on Windows `eravon.exe` is now `eravon-cli.exe`, so scripts change with it.

### Known limits

- The desktop app has no judge seat.
- A home in test mode is on Sepolia only and adds no chain.
- Company mode is not yet listed in the desktop's settings; the command line's `seller-settings-company` and `buyer-settings-company` turn it on and off.
- The app carries no file for anyone: delivered content, original evidence, sealed packages and complaint files all go through the parties' own channels.
- An installment series takes one candidate only, and later stages cannot be opened by the buyer; later stages posted after a key change can take no payment, so post the whole series before changing keys.
- Cases on a past contract lack settlement by call, cancelling, the refund at expiry, the draw and opening, and a past contract's listings take no payment for a new case.
- The command line does not change the four settings only the window needs (auto-lock, refresh period, language and appearance), nor the switches and program keys in "Settings > Command line and AI control".

## 0.1.0

The first public release of ERAVON. A seller publishes products and gives out payment links from the desktop app; a buyer opens a link in the same app, checks it step by step and pays. Every order's payment is held by its own instance of the ERAVON standard contract until the order ends, and the judge or guild named in the terms rules a dispute. The contract has no owner, and no server or account sits between the parties. This release supports Ethereum mainnet and the Sepolia testnet, with packages for macOS, Linux and Windows.

### Seller

- **Products and payment links**: the editor has five tabs, "Basics", "Delivery", "Refund", "Judges" and "Confirm". The goods description and the delivery notes are written in a Markdown editor, and the product page and the images' SHA-256 are written at the end of the text and frozen with it; the delivery and confirmation windows are given in days, hours and minutes; refund tiers run from 0% to 100%, up to 16 of them. "Publish" writes the terms document, signs an offer for each chosen candidate with the signing key and posts this version on the on-chain board in one transaction, which brings the `eravon://` payment link and its QR code; "Publish only" makes the link first and leaves the board post for when you choose.
- **New versions and taking off sale**: a change to the terms publishes a new version with a new link, and older links take orders until they expire. After "Take off sale on chain", payments cannot open a case and the buyer can take the money back, while orders already opened go on as before. The app re-signs on its own when a link is about to expire, a candidate changes or the payout address changes.
- **Stages**: a sale delivered in stages is one product per stage, in one series, published in order; a later stage's opening window and expiry follow from the stage before.
- **Judges and guilds**: add a judge by address and a guild by pointer (`galeed:guild:1:0x…`), each with a label; every time one is opened its judge document or roster is read from the chain again. The details give the overview, the covenant, the quote (judge fee, litigation fee, acceptance window, ruling window, resignation terms, per-order cap) and the records or members; every row states its status, and only a "Selectable" candidate can be chosen for a product.
- **Opening settings**: "Open on payment", "Opening window" and "Let the buyer open, paying the gas", each applying to versions published after the change.
- **Orders**: the orders table combines the orders recorded on this machine with those found on chain, in "In progress" and "Done", searchable by order number, buyer, item and date. Pasting the buyer's receipt finds the order; "Sync" also scans the chain for orders not yet recorded and payments that arrived. The order page has the Overview, Delivery, Dispute, Records and Fees tabs, and "Papers frozen with the case" gives the full terms, the goods description, the delivery notes and every digest.
- **Delivery**: drop files or a folder and the app computes their manifest (`courtevidence/1`); only the manifest goes on chain, and a physical delivery can carry just a note with the carrier and tracking number. Once the confirmation window has passed, either side can release the payment with "Settle at deadline". When an order ends released or ruled with a share for you, the Delivery tab lists the three values for registering the licence in ZIKARON Desk.
- **Disputes, settlements and refunds**: submit evidence (a ZIKARON disclosure kit may go with it), with only the evidence list's hash on chain; settle in two steps, the offer posted on the board in one transaction and the buyer's signature pasted back; "Issue a refund" shows what each side gets before sending; the judge's ruling and resignation entries are shown in full.
- **Evidence delivery**: every file the manifest lists, and the manifest itself, is sealed into an `.age` file for the recipient key the judge published in its own ledger, for you to hand to the judge by your own channel; when no single recipient key can be picked, the app says why and never sends in the clear.
- **Complaining about a judge**: the seat's current key signs an `eravon.complaint/1` file, its destination read from the order itself; the page shows the guild's card, and you send the file.
- **Seller wallet**: the built-in vault (the trade key is the vault, with no registration) or an outside vault. One deposit card per settlement token gives the deposit it stands now, the balance, the allowance to the contract and the registration, and counts how many waiting orders it covers; "Adjust allowance" sends from the trade key, or, with an outside vault, lists the transactions the vault must sign with their QR codes. Each case's judge fee and deposit are pulled from the vault when it opens.
- **Export**: the case dossier (terms, signatures, transactions and ruling, every transaction checked against the chain and the format self-checked before writing) and the statement (read from the chain, with a compliance page when the terms carry a compliance block).
- **Home and notifications**: four overview cards, the open orders and the activity feed; notifications list only what needs handling, and a system notification comes once per deadline as it approaches.
- **Company mode**: turned on from the command line, every action that would send a transaction exports a proposal for the company to execute instead.

### Buyer

- **Opening a payment link**: a link clicked, pasted or scanned opens straight onto "Pay". The app reads the version the link names from the board and checks it step by step: link content, terms, terms match, succession book, posted by the seller, not revoked, judge details, quotes, standard, price source, seller registration and offer key current, with the balance when it cannot be read. "Whole history" gives the seller key's whole record on chain.
- **Checking the texts**: when the terms carry only the goods description's hash, drop in the text the seller handed over to check it, and a match is kept with the order; a goods description you hold takes a dropped image to check against its digest.
- **Choosing a judge and paying**: every candidate shows its ruling window, judge fee, litigation fee and seller deposit, and a guild seat its covenant. "Pay" on the confirmation card signs the order, keeps its receipt and order file, and pays from the current key; where the terms let the buyer open, the case opens right after. With a short balance the order is already signed and can be paid from another wallet by its QR code on the order page.
- **Before the case opens**: the overview card follows the budget address: while payment is due it gives the QR code and what has arrived against what is due; where the terms allow, "Open the case myself"; before opening, cancelling returns whatever arrived in full; an order not opened in time, or a version taken off sale, offers "Refund unopened order".
- **After the case opens**: "Confirm receipt" releases the payment to the seller; "Hand out confirmation" only signs, spending no gas, for the seller or anyone to submit; "Request refund", within the confirmation window, advances the litigation fee and the judge rules over every tier of the terms; in a dispute, submit evidence and read the seller's settlement offer from the board, then sign it or accept by call; "Settle at deadline" once a deadline has passed; "Withdraw" recovers overpaid or stray tokens after the order ends.
- **Import**: drop an order file and the order is rebuilt from the chain on this machine.
- **Wallet**: the current key's settlement tokens and ETH, a receiving QR code, sending ("All" sets aside the transfer's fee for ETH) and the transaction list; after a key change, money paid to a former key is listed under "On former keys", and "Move to current key" brings it over.

### Identity, keys and security

- **First-run wizard**: set the passcode, create an identity (generate twelve recovery words, import existing words or restore a whole-machine backup), choose the network, choose Seller or Buyer, give the payout address and export a whole-machine backup. A payment link that arrives before any identity exists waits, and the app goes back to it when the wizard ends.
- **Two seats**: the seller and the buyer each have their own keys, switched at the top of the sidebar; a seat can hold several keys and switch between them.
- **Passcode and locking**: the passcode is eight letters or digits, and one too easy to guess is refused with the rule it breaks; the app locks after 15 idle minutes by default; after five wrong passcodes in a row only recovery remains. A forgotten passcode is recovered with the primary identity's recovery words, its key file or a whole-machine backup.
- **Key rotation**: with "Keep identity" on, the app first lists the transactions to send, the cases moving to the new key and the orders and products to register; confirmed, the old key declares and the new key accedes, and the identity and its data stay where they are; the new key's twelve words are shown once.
- **Backups**: a whole-machine backup is encrypted with a backup password and can be exported, viewed and restored; a key file brings back the primary identity only. When the key store cannot be read, this machine's data can be moved aside to start over, with nothing deleted.

### Networks

- **Ethereum mainnet and Sepolia**: each home chooses its network when it is made and can switch later in Settings > Network; the app reads, scans and lists the orders of the network you are on only, and refuses by name an endpoint table that answers another chain.
- **Nodes**: the factory endpoints of every network are filled in on first start; RPC nodes are added and removed one at a time; "REST API mode" adds services such as Etherscan or Blockscout; chain readings are compared across the nodes, the card saying "Agreed" or "Single node"; "Most questions per node" bounds the questions each node is asked per read.
- **Proxy**: follow the system (its automatic configuration script included), off, or a custom proxy (HTTP, HTTPS, SOCKS5 or SOCKS4, with a user name and password if needed); no password is written in the clear.
- **Past contracts**: after the contract changes generation, "Show past contracts" in Settings > Network lists the cases on the past contract, read and written under their own contract.

### Command line and AI apps

- **The `eravon` command line**: every seller and buyer action is a verb named with its seat, every verb prints exactly one JSON answer, and the exit codes 0 to 4 each have their meaning; `eravon contract` gives every verb, flag and refusal. The full reference is `CLI-SCHEMA.md`.
- **Through the desktop**: with `--desktop <data folder>` the running desktop app does the verb with its own unlocked key; a request that signs or sends first raises "The command line asks you to sign" in the window, for you to approve or decline.
- **With a credential**: once "With a credential" is turned on with a validity in Settings > Command line and AI control, the command line and AI apps write this machine's data without the passcode while the desktop does not have that home open; each program brings a program key of its own (the environment variable `ERAVON_CLI_PASS`), and each key can be taken back alone.
- **AI apps**: `eravon mcp` offers these verbs through the Model Context Protocol (MCP), and "Connect an AI app" copies the configuration; a passcode, a private key or a recovery phrase is never a parameter.
- **Enable the eravon command**: one switch puts the command line that ships with the app on the terminal's command path.

### Interface

- Chinese and English, switched at any time; the time zone is UTC or follows the system; the theme is light, dark or follows the system.
- Reminders arrive as system notifications; with the app already open, an `eravon://` link clicked again goes to the open one.
- With ZIKARON linked, its disclosure kits are listed in the evidence sheets of both seats, to submit as evidence.

### Platforms

- macOS 11 or later on Apple silicon: `.dmg` and `.pkg`.
- Linux x86_64 with glibc 2.31 or later: `.deb` and AppImage.
- Windows 10 and 11 on x86_64: a zip to unpack and run.
- Every package carries the third-party licences. The macOS app is self-signed and not notarized by Apple, and the Linux and Windows packages are not signed; the README's "Install" section says what to do.

### Known limits

- Ethereum mainnet and Sepolia only; no L2.
- The desktop app has no judge seat.
- Company mode is not listed in the desktop settings for now; `seller-settings-company` and `buyer-settings-company` on the command line turn it on and off.
- The app carries no file for you: delivered texts, evidence originals, sealed packages and complaint files are handed over by each party through its own channel.
- A series of stages takes one candidate, and the buyer cannot open a later stage; a later stage posted after a key rotation can be paid by nobody, so publish every stage of a series before rotating the key.
- A case on a past contract lacks settling by call, cancelling, the expiry refund, the draw and opening, and a past contract's listing opens no new case.
- The command line does not change the four settings only the window needs: auto-lock, the refresh period, the language and the appearance.
- In the AppImage the command line is not exposed, and neither "Enable the eravon command" nor "Connect an AI app" is available; run straight from the dmg, both wait until the app is in Applications.
