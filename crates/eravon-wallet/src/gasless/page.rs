use super::*;
use crate::ahead::Ahead;

pub const FILLED: &str = ENDED_FILLED;
pub const EXPIRED: &str = ENDED_EXPIRED;

pub type Signs<'a> = &'a dyn Fn(&[u8; 32]) -> CR<String>;

pub struct Order<'a> {
    pub amount: U256,
    pub slippage: u32,
    pub held: U256,
    pub ahead: &'a Ahead,
    pub now: u64,
}

pub fn signed(w: &Wire, me: &str, a: &Order<'_>, signs: Signs<'_>) -> CR<Flow> {
    let (_, settlement, relayer, usdc) = at_of(w.chain_id)?;
    let have = U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, usdc, me)?.value);
    let avail = crate::send::spendable(&have, &a.held);
    if a.amount.cmp_u(&avail) == std::cmp::Ordering::Greater {
        return Err(p9(crate::swap::E_SWAP_OVER, format!("over what can be used: {} available, {} asked", avail.to_dec(), a.amount.to_dec())));
    }
    checked(w, me)?;
    let (token_domain, nonce) = a1::chain::permit_facts(&w.t, &w.table, usdc, me)?.ok_or_else(|| p9(E_GL_PERMIT, "the token gives no permit facts; nothing was signed"))?;
    let offer = a.ahead.stands(quote(w, me, &a.amount, a.slippage)?)?;
    let sign = |digest: &[u8; 32]| -> CR<Vec<u8>> { Ok(a1::order::bytes_of("签名", &signs(digest)?)?) };
    let permit = a1::call::permit_digest(&token_domain, me, relayer, &a.amount.to_be(), &nonce, offer.valid_to)?;
    let permitted = permit_call(usdc, me, relayer, &a.amount, offer.valid_to, sign(&permit)?)?;
    let app = hook(&permitted, eravon_cli::send::limit(w, me, &permitted, "0")?);
    let app_word: [u8; 32] = eravon_terms::derive::keccak(app.as_bytes());
    let valid_to = u32::try_from(offer.valid_to).map_err(|_| p9(E_GL_CHECK, "the expiry does not fit an order"))?;
    let order = a1::cow::Order { sell_token: usdc.to_string(), buy_token: k7::COW_BUY_ETH.to_string(), receiver: me.to_string(), sell_amount: a.amount.to_be(), buy_amount: offer.least.to_be(), valid_to, app_data: app_word };
    let digest = a1::cow::order_digest(&a1::cow::settlement_domain(w.chain_id, settlement)?, &order)?;
    let sig = sign(&digest)?;
    let uid = a1::order::hex_of(&a1::cow::uid(&digest, me, valid_to)?);
    let mut f = record(&uid, w.chain_id, me, usdc, &a.amount, &offer, &uid, &app, &a1::order::hex_of(&sig), a.now);
    f.put(KEEP_BLOCK, &eravon_chain::read::height(&w.t, &w.table)?.0.to_string());
    a.ahead.keep(&mut f);
    Ok(f)
}

pub fn placed(f: &Flow) -> CR<()> {
    let (at, ..) = at_of(f.from)?;
    let mine = f.kept(KEEP_UID).unwrap_or_default();
    let uid = match api::place(&k7::cow_host(&at), at.net, &placed_of(f)?) {
        Said::Refused(kind, _) if kind == DUPLICATED => mine.to_string(),
        s => said(s)?,
    };
    if !uid.eq_ignore_ascii_case(mine) {
        return Err(p9(E_GL_UID, format!("the service answered order {uid}, not the order signed here {mine}")));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum At {
    Filled { tx: String, bought: String },
    Expired,
    Unconfirmed,
    Waiting,
}

pub fn stands(w: &Wire, f: &Flow) -> Result<At, (String, String)> {
    let uid = a1::order::bytes_of("uid", f.kept(KEEP_UID).unwrap_or_default()).unwrap_or_default();
    let chain_now = a1::precheck::chain_now(&w.t, &w.table).map_err(|e| (e.name(), e.detail()))?;
    let (found, one_says_no) = match traded(w, f, &uid)? {
        Traded::Filled(x) => (Some(x), None),
        Traded::No => (None, None),
        Traded::OneSaysNo(why) => (None, Some(why)),
    };
    let placed = fl::step(f, STEP_ORDER).is_some_and(|s| s.state == fl::LANDED);
    let service = match k7::cow_at(f.from) {
        Some(at) if found.is_none() && placed => match api::status(&k7::cow_host(&at), at.net, f.kept(KEEP_UID).unwrap_or_default()) {
            Said::Got(s) => s.status,
            _ => String::new(),
        },
        _ => String::new(),
    };
    let valid_to: u64 = f.kept(KEEP_VALID_TO).and_then(|x| x.parse().ok()).unwrap_or(0);
    match (verdict(chain_says_filled(found.as_ref(), &service), chain_now, valid_to, &service, false), one_says_no) {
        (Verdict::Filled, _) => {
            let (tx, bought, _) = found.unwrap_or((String::new(), U256::ZERO, String::new()));
            Ok(At::Filled { tx, bought: bought.to_dec() })
        }
        (Verdict::Expired, Some(why)) => Err(why),
        (Verdict::Expired, None) => Ok(At::Expired),
        (Verdict::Unconfirmed, _) => Ok(At::Unconfirmed),
        (Verdict::CancelAsked | Verdict::Waiting, _) => Ok(At::Waiting),
    }
}

pub fn landed(f: &mut Flow) {
    fl::step_mut(f, STEP_ORDER).state = fl::LANDED.into();
}
