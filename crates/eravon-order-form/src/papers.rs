use eravon_link as k3;
use eravon_literals::json::{Out, write as canon};
use eravon_literals::literals as lit;

type R<T> = Result<T, k3::token::Fault>;

fn checked<T>(bytes: Vec<u8>, read: impl FnOnce(&[u8]) -> R<T>) -> R<Vec<u8>> {
    read(&bytes)?;
    Ok(bytes)
}

#[allow(clippy::too_many_arguments)]
pub fn receipt(
    terms_hash: &str,
    candidate: u64,
    buyer_key: &str,
    buyer_payout: &str,
    open_by: u64,
    prev: &str,
    sig: &str,
    seq: Option<u64>,
) -> R<Vec<u8>> {
    let mut m: Vec<(&'static str, Out)> = vec![
        ("buyerKey", Out::S(buyer_key.to_string())),
        ("buyerPayout", Out::S(buyer_payout.to_string())),
        ("candidate", Out::N(candidate)),
        ("openBy", Out::N(open_by)),
        ("prev", Out::S(prev.to_string())),
        ("sig", Out::S(sig.to_string())),
        ("termsHash", Out::S(terms_hash.to_string())),
        ("v", Out::S(lit::DOC_RECEIPT.to_string())),
    ];
    if let Some(s) = seq {
        m.push(("seq", Out::N(s)));
    }
    checked(canon(&Out::O(m)), k3::receipt::receipt)
}

pub fn pack(
    chain_id: u64,
    instance: &str,
    case_id: &str,
    link_bytes: &[u8],
    listing_bytes: &[u8],
    receipt_bytes: &[u8],
    attachments: &[String],
) -> R<Vec<u8>> {
    let mut body = Vec::new();
    body.push(b'{');
    if !attachments.is_empty() {
        let list = Out::A(
            attachments
                .iter()
                .map(|t| {
                    let h = eravon_galeed::hash::hex_encode(&eravon_galeed::hash::sha256(t.as_bytes()));
                    Out::O(vec![("sha256", Out::S(h)), ("text_md", Out::S(t.clone()))])
                })
                .collect(),
        );
        body.extend_from_slice(b"\"attachments\":");
        body.extend_from_slice(&canon(&list));
        body.push(b',');
    }
    body.extend_from_slice(b"\"caseId\":");
    put_str(case_id, &mut body);
    body.extend_from_slice(format!(",\"chainId\":{chain_id},\"instance\":").as_bytes());
    put_str(instance, &mut body);
    body.extend_from_slice(b",\"link\":");
    body.extend_from_slice(link_bytes);
    body.extend_from_slice(b",\"listing\":");
    body.extend_from_slice(listing_bytes);
    body.extend_from_slice(b",\"receipt\":");
    body.extend_from_slice(receipt_bytes);
    body.extend_from_slice(b",\"v\":");
    put_str(lit::DOC_PACK, &mut body);
    body.push(b'}');
    checked(body, k3::pack::pack)
}

fn put_str(s: &str, out: &mut Vec<u8>) {
    out.push(b'"');
    for c in s.chars() {
        match c {
            '"' => out.extend_from_slice(b"\\\""),
            '\\' => out.extend_from_slice(b"\\\\"),
            '\n' => out.extend_from_slice(b"\\n"),
            '\r' => out.extend_from_slice(b"\\r"),
            '\t' => out.extend_from_slice(b"\\t"),
            c if (c as u32) < 0x20 => {
                out.extend_from_slice(format!("\\u{:04x}", c as u32).as_bytes());
            }
            c => {
                let mut b = [0u8; 4];
                out.extend_from_slice(c.encode_utf8(&mut b).as_bytes());
            }
        }
    }
    out.push(b'"');
}
