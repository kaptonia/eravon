# shop-return

A minimal seller server for the call-and-return agreement (manual section 5.13): one product page whose key hands an existing payment link to Eravon, and one return page that checks what comes back before it takes the order as paid.

It uses only the Rust standard library and the `eravon` command line of the seller seat.

## What it does

1. `GET /` makes an order number and sends the browser to `/order?o=<n>`.
2. `/order?o=<n>` shows the key **Pay with Eravon**: the payment link in the call form `eravon://launch?e=…&back=<base64url of https://<your host>/paid?o=<n>>`. The page reloads every three seconds until the order is checked.
3. Eravon opens in front of the buyer, the buyer pays, and once the money reaches the order's budget address Eravon opens the return address in the default browser with `eravon_status`, `eravon_receipt`, `eravon_chain`, `eravon_order` and, when this payment opened the case, `eravon_open_tx` added to its query.
4. `/paid` checks, in this order:
   - the chain named is the shop's chain;
   - `eravon seller-receipt-paste --receipt <receipt>` takes the receipt (terms hash, candidate, signatures; it also records the order in the seller seat) and answers `instance`, which must equal `eravon_order`;
   - on chain: an opened order's contract answers a phase past opening and its opening transaction succeeded and carries the case id; an order waiting to open holds at least the price in the settlement token at its budget address.
5. The order page then says checked, or why not.

A return can be forged; only these checks make it count.

## Run it locally

```
cargo run --release -- \
  --listen 127.0.0.1:8080 \
  --public https://shop.localhost \
  --link 'eravon://open?e=…' \
  --token 0x… --price <price in the token's smallest units> --chain <chain id> \
  --rpc http://127.0.0.1:8545 \
  --eravon /path/to/eravon --data /path/to/seller/data --passcode-file /path/to/passcode
```

- Eravon only returns to `https://` addresses with a domain name, or to an app scheme with a dot such as `com.example.shop://paid`. To try the web return on your own machine, serve this program behind a local TLS proxy for a domain such as `shop.localhost`, with a certificate your system trusts (for example one made by a local certificate authority you install), and give that address as `--public`.
- `--rpc` is a plain `http://` node; the example does not speak TLS to the node.
- `--link` is the payment link of a product the seller seat in `--data` published.

## Tests

```
cargo test --release
```

The tests run the checks against stand-ins for the seller seat and the chain: a good return for an opened order and for one waiting to open, a receipt that derives another order, an order said opened that is not, a budget address holding less than the price, an opening transaction of another case, a forged receipt and another chain.
