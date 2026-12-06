use eravon_terms::u256::U256;

use crate::house::i18n::Lang;

static PRICED: std::sync::Mutex<Vec<(u64, Vec<(U256, u8)>)>> = std::sync::Mutex::new(Vec::new());

pub fn read_on(w: &eravon_cli::shared::Wire, now: u64) {
    if eravon_literals::constants::native_feed(w.chain_id).is_none() {
        return;
    }
    let got = eravon_standard::worth::native_legs(&w.t, &w.table, now);
    keep(w.chain_id, got.ok());
}

pub fn keep(chain: u64, legs: Option<Vec<(U256, u8)>>) {
    if let Ok(mut g) = PRICED.lock() {
        g.retain(|(c, _)| *c != chain);
        if let Some(l) = legs {
            g.push((chain, l));
        }
    }
}

pub fn usd_of(chain: u64, wei: &str) -> Option<String> {
    let wei = U256::from_dec(wei.trim())?;
    let legs = PRICED.lock().ok()?.iter().find(|(c, _)| *c == chain).map(|(_, l)| l.clone())?;
    let cents = eravon_standard::worth::cents(&wei, eravon_literals::constants::NATIVE_DECIMALS, &legs).ok()?;
    Some(if wei.is_zero() {
        "$0.00".to_string()
    } else if cents.is_zero() {
        "< $0.01".to_string()
    } else {
        crate::house::coin::usd(&cents)
    })
}

pub fn raw_when_folded(chain: u64, lang: Lang, wei: &str) -> Option<String> {
    usd_of(chain, wei).map(|_| crate::house::coin::native_tip(chain, lang, wei).whole)
}

pub fn fee(chain: u64, lang: Lang, wei: &str) -> eravon_ui::layer::Amount {
    let raw = crate::house::coin::native_tip(chain, lang, wei);
    match usd_of(chain, wei) {
        Some(u) => eravon_ui::layer::Amount::new(u, raw.whole.clone()),
        None => raw,
    }
}

#[cfg(test)]
mod tests {
    use super::{fee, keep, usd_of};
    use eravon_terms::u256::U256;

    #[test]
    fn a_fee_is_said_in_dollars_where_the_native_coin_has_a_fresh_price_and_as_eth_where_it_has_none() {
        let lang = crate::house::i18n::Lang::Zh;
        keep(1, Some(vec![(U256::from_u64(300_000_000_000), 8)]));
        assert_eq!(usd_of(1, "10000000000000"), Some("\u{2248} $0.03".to_string()), "victim: a buyer reading a fee of 0.00001 ETH at $3,000");
        assert_eq!(usd_of(1, "1000000000000"), Some("< $0.01".to_string()), "under a cent");
        assert_eq!(usd_of(1, "3333333333334"), Some("\u{2248} $0.01".to_string()), "exactly a cent");
        assert_eq!(usd_of(1, "0"), Some("$0.00".to_string()), "nothing paid");
        assert_eq!(usd_of(31_337, "10000000000000"), None, "a chain without a price stays in ETH");
        assert!(fee(31_337, lang, "10000000000000").shown.contains("0.00001"), "{:?}", fee(31_337, lang, "10000000000000").shown);
        assert!(fee(1, lang, "10000000000000").whole.contains("0.00001"), "the ETH figure stays in the tip");
        keep(1, None);
        assert_eq!(usd_of(1, "10000000000000"), None, "a stale or unread price is dropped: back to ETH");
    }
}
