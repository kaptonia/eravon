use eravon_link as k3;
use eravon_standard_abi as a1;
use eravon_terms as k2;

use crate::fault::Fault;
use crate::papers;
use a1::order::Order;

type R<T> = Result<T, Fault>;

pub fn order_of(terms_bytes: &[u8], candidate: u64, buyer_key: &str, buyer_payout: &str, open_by: u64, prev: &str) -> R<Order> {
    let t = k2::doc::terms(terms_bytes)?;
    let offer = k2::derive::offer(&t, candidate)?;
    Ok(Order {
        offer,
        buyer_key: a1::order::addr_norm("买家签名钥", buyer_key)?,
        buyer_payout: a1::order::addr_norm("买家退款地址", buyer_payout)?,
        open_by,
        prev: a1::order::addr_norm("前段实例", prev)?,
    })
}

pub fn open_by_at(expiry: u64, open_window: u64, now: u64) -> R<u64> {
    let open_by = expiry.min(now.saturating_add(open_window));
    if open_by <= now {
        return Err(Fault::State(format!("要约已过期({expiry}),这一单的 openBy 落在签名之前,不签")));
    }
    Ok(open_by)
}

fn no_key() -> Fault {
    Fault::State("这三十二字节不是一枚 secp256k1 私钥".into())
}

pub fn sign(key: &[u8; 32], digest: &[u8; 32]) -> R<String> {
    k2::sig::sign_secp256k1(key, digest).map(|(sig, _addr)| sig).ok_or_else(no_key)
}

pub fn address_of(key: &[u8; 32]) -> R<String> {
    k2::sig::sign_secp256k1(key, &[0u8; 32]).map(|(_sig, addr)| addr).ok_or_else(no_key)
}

pub struct Ask<'a> {
    pub key: &'a [u8; 32],
    pub buyer: &'a str,
    pub payout: &'a str,
    pub link: &'a [u8],
    pub listing: &'a [u8],
    pub p: &'a k3::listing::Listing,
    pub candidate: u64,
    pub seq: Option<u64>,
    pub open_by: u64,
    pub prev: &'a str,
    pub attachments: &'a [String],
}

#[derive(Clone, Debug)]
pub struct Signed {
    pub instance: String,
    pub case_id: String,
    pub order_digest: String,
    pub sig: String,
    pub receipt: Vec<u8>,
    pub pack: Vec<u8>,
}

pub fn sealed_order(i: &Ask<'_>) -> R<Signed> {
    let p = i.p;
    let hex = a1::order::hex_of;
    let o = order_of(p.terms_text.as_bytes(), i.candidate, i.buyer, i.payout, i.open_by, i.prev)?;
    let d = o.derive(p.chain_id, &p.logic)?;
    let sig = sign(i.key, &d.order_digest)?;
    let receipt = papers::receipt(&p.terms_hash, i.candidate, i.buyer, i.payout, i.open_by, i.prev, &sig, i.seq)?;
    let case_id = hex(&d.salt);
    let pack = papers::pack(p.chain_id, &d.instance, &case_id, i.link, i.listing, &receipt, i.attachments)?;
    Ok(Signed { instance: d.instance.clone(), case_id, order_digest: hex(&d.order_digest), sig, receipt, pack })
}
