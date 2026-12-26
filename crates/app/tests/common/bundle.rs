use super::Ran;
use super::board::{ENDS, JUDGE, Shop, Signed};
use eravon_store::{record::Kind, seam::Box_};

pub fn crc32(b: &[u8]) -> u32 {
    !b.iter().fold(0xFFFF_FFFFu32, |c, x| (0..8).fold(c ^ u32::from(*x), |c, _| if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 }))
}

pub fn zip(body: &[u8]) -> Vec<u8> {
    let name = b"bundle.json";
    let head = |sig: u32, central: bool| {
        let mut h: Vec<u8> = sig.to_le_bytes().to_vec();
        h.extend(if central { vec![0x14, 0x03, 20, 0] } else { vec![20, 0] });
        h.extend([0u8; 8]);
        for n in [crc32(body), body.len() as u32, body.len() as u32] {
            h.extend(n.to_le_bytes());
        }
        h.extend((name.len() as u16).to_le_bytes());
        h.extend([0u8; 2]);
        if central {
            h.extend([0u8; 6]);
            h.extend((0o100_644u32 << 16).to_le_bytes());
            h.extend([0u8; 4]);
        }
        h.extend(name);
        h
    };
    let mut out = head(0x0403_4b50, false);
    out.extend(body);
    let (cd, central) = (out.len() as u32, head(0x0201_4b50, true));
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0, 0, 0, 0, 1, 0, 1, 0]);
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(cd.to_le_bytes());
    out.extend([0u8; 2]);
    out
}

pub struct Cup<'a> {
    pub key: &'a str,
    pub price: &'a str,
    pub more: &'a str,
}

pub fn cup<'a>(key: &'a str, price: &'a str) -> Cup<'a> {
    Cup { key, price, more: "" }
}

pub fn pack(s: &Shop, tag: &str, host: &str, whole: bool, cups: &[Cup<'_>]) -> String {
    let drafts: Vec<String> = cups
        .iter()
        .map(|c| format!(r#"{{"deliveryNote":"","description":"一只杯子","group":"cup-0001","key":"cup-0001.{}","ladder":[{{"name":"驳回","pct":"0"}},{{"name":"全额","pct":"100"}}]{},"name":"杯子 {}","price":"{}","t1":"7","t2":"3"}}"#, c.key, c.more, c.key, c.price))
        .collect();
    let json = format!(
        r#"{{"candidates":[{{"address":"{JUDGE}","kind":"judge","label":"甲"}}],"chains":[1],"drafts":[{}],"files":[],"from":{{"name":"圣山市场","url":"https://{host}/{tag}"}},"token":"USDC","v":"eravon.goods.bundle/2"{}}}"#,
        drafts.join(","),
        if whole { r#","whole":true"# } else { "" }
    );
    let at = s.h.root.join(format!("{tag}.zip"));
    let v = eravon_galeed::canon::read_open(json.as_bytes()).expect("the bundle is JSON");
    std::fs::write(&at, zip(&eravon_galeed::canon::canonical(&v).expect("canonical"))).expect("the bundle");
    at.display().to_string()
}

pub fn import(s: &Shop, file: &str, more: &[&str]) -> Ran {
    let mut a = vec!["--endpoint", s.url.as_str(), "--log-index", s.url.as_str(), "--file", file];
    a.extend_from_slice(more);
    s.run("seller-product-import", &a)
}

pub fn rows<'a>(r: &'a Ran, of: &str) -> Vec<&'a eravon::json::Value> {
    r.out.member(of).and_then(|p| p.as_arr()).map(|a| a.iter().collect()).unwrap_or_default()
}

pub fn said(v: &eravon::json::Value, k: &str) -> String {
    v.member(k).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

pub fn acts(r: &Ran) -> Vec<String> {
    rows(r, "products").iter().map(|p| said(p, "act")).collect()
}

pub fn ids(r: &Ran) -> Vec<String> {
    rows(r, "products").iter().filter_map(|p| p.member("pieces").and_then(|x| x.as_arr()).and_then(|a| a.first())).map(|p| said(p, "id")).collect()
}

pub fn sign_by_hand(s: &Shop, id: &str, version: u64, nonce: u64) -> Signed {
    let me = s.h.address.clone();
    let now = 1_758_412_900 + nonce;
    let (was, edit) = {
        let st = eravon_vault::store::open_read(s.h.data_s()).expect("readable");
        (st.get(&me, Box_::Products, id).expect("the product"), eravon_goods::goods::load_edit(s.h.data_s(), &me, id).expect("what waits to be published"))
    };
    let v = s.version(nonce, &me, ENDS, true);
    s.keep(id, version, &v, ENDS);
    let st = eravon_vault::store::open_write(s.h.data_s(), "t", now).expect("writable");
    let mut fields = st.get(&me, Box_::Products, id).expect("the product").fields;
    fields.retain(|(k, _)| k != eravon_goods::goods::relist::RELIST);
    fields.extend(was.fields.into_iter().filter(|(k, _)| k == "bundle" || k == "swap" || k == "reopen" || k == "group" || k == "digital" || k.starts_with("site")));
    st.put(&me, Kind::Product, id, &fields, &[(eravon_goods::goods::PART_DRAFT.into(), edit.seal())], now).expect("the signed version");
    drop(st);
    eravon_store::writer::let_go(s.h.data_s());
    v
}

pub fn publish(s: &Shop, fp: &str) -> Ran {
    s.on_chain("seller-product-publish", &["--bundle", fp])
}

pub fn changed(r: &Ran) -> Vec<String> {
    rows(r, "products")[0].member("changed").and_then(|c| c.as_arr()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

pub fn posts(s: &Shop) -> usize {
    s.board.lock().unwrap().posts.len()
}

pub fn up(s: &Shop, r: &Ran, version: u64, nonce: u64) -> String {
    let id = ids(r).remove(0);
    sign_by_hand(s, &id, version, nonce);
    let n = posts(s);
    let p = publish(s, &r.get("fingerprint"));
    assert!(p.code == 0 && posts(s) == n + 1, "{} {}", p.text, p.err);
    id
}

pub fn asks_to_be_signed(s: &Shop, r: &Ran, id: &str) {
    let n = posts(s);
    let p = publish(s, &r.get("fingerprint"));
    assert!(p.code != 0 && p.text.contains(id) && posts(s) == n, "victim: a seller who pressed Publish and was told it is done with nothing signed anew: {}", p.text);
}
