use super::*;

pub(super) fn fresh_id(s: &eravon_vault::store::Store, data: &str, me: &str, now: u64) -> Result<String, Fault> {
    let cells = eravon_vault::store::archive_of(data, me)?;
    let base = format!("p{now}");
    let mut id = base.clone();
    let mut n = 1;
    while cells.iter().any(|o| s.get(o, Box_::Products, &id).is_ok()) {
        n += 1;
        id = format!("{base}-{n}");
    }
    Ok(id)
}

pub fn save(c: &Ctx<'_>, id: Option<&str>, d: &Draft) -> Result<Saved, Fault> {
    save_with(c, id, d, &[], false, false, None)
}

pub fn publish(c: &Ctx<'_>, id: Option<&str>, d: &Draft) -> Result<Saved, Fault> {
    save_with(c, id, d, &[], false, true, None)
}

pub fn publish_seen(c: &Ctx<'_>, id: Option<&str>, d: &Draft, seen: &[crate::resolve::Fee]) -> Result<Saved, Fault> {
    save_with(c, id, d, &[], false, true, Some(seen))
}

pub fn publish_recorded(c: &Ctx<'_>, id: Option<&str>, d: &Draft) -> Result<Saved, Fault> {
    let unseen = || Fault::Unseen("这一件还没有存过、示过费用:先保存,看过费用再发布".into());
    let i = id.ok_or_else(unseen)?;
    let seen = match prev_of(c, i)? {
        Ok(r) => r.field(field::FEES_SHOWN).and_then(crate::resolve::fees_of_text).unwrap_or_default(),
        Err(eravon_store::fault::Fault::Missing(_)) => return Err(unseen()),
        Err(e) => return Err(e.into()),
    };
    save_with(c, id, d, &[], false, true, Some(&seen))
}

pub fn confirm_fees(c: &Ctx<'_>, id: &str) -> Result<Saved, Fault> {
    let _turn = super::turn::Turn::wait(c.data, id);
    let rec = prev_of(c, id)??;
    let seen = rec
        .field(field::FEES_NEW)
        .and_then(crate::resolve::fees_of_text)
        .filter(|f| !f.is_empty())
        .ok_or_else(|| Fault::Nothing(format!("{id} 没有待确认的新费用")))?;
    let why: Vec<String> = rec.field(field::PENDING).unwrap_or_default().split(',').filter(|w| !w.is_empty() && *w != super::FEES_DUE && *w != POST).map(str::to_string).collect();
    let d = load(c.data, c.me, id)?;
    save_with(c, Some(id), &d, &why, true, true, Some(&seen))
}

fn seen_check(now: &[crate::resolve::Fee], seen: &[crate::resolve::Fee]) -> Result<(), Fault> {
    if now.len() != seen.len() || now.iter().zip(seen).any(|(a, b)| !a.same_terms(b)) {
        return Err(Fault::Unseen("要签的费用与确认页所示不同(候选、报价或价格变了):先保存,看过费用再发布".into()));
    }
    Ok(())
}


fn resign_seen(now: &[crate::resolve::Fee], base: Option<&[crate::resolve::Fee]>) -> bool {
    base.is_some_and(|b| crate::resolve::same_fees(now, b))
}


fn prev_of(c: &Ctx<'_>, id: &str) -> Result<Result<eravon_store::record::Record, eravon_store::fault::Fault>, Fault> {
    let s = eravon_vault::store::open_read(c.data)?;
    let owner = super::view::owner_in(&s, c.data, c.me, id)?;
    Ok(s.get(&owner, Box_::Products, id))
}

fn chain_for(c: &Ctx<'_>, id: Option<&str>) -> Result<u64, Fault> {
    if let Some(i) = id {
        let s = eravon_vault::store::open_read(c.data)?;
        let owner = super::view::owner_in(&s, c.data, c.me, i)?;
        if let Some(ch) = s.get(&owner, Box_::Products, i).ok().and_then(|r| super::view::chain_of(&s, &owner, &r)) {
            return Ok(ch);
        }
    }
    Ok(c.chain)
}

fn stamp(fields: &mut Vec<(String, String)>, c: &Ctx<'_>, old: Option<&eravon_store::record::Record>) {
    fields.retain(|(k, _)| k != field::GROUP && k != field::EVERY && k != field::TOKEN_SET);
    super::origin::stamp(fields, c.mark.as_ref().and_then(|m| m.from.as_ref()), old);
    let set = c.mark.as_ref().and_then(|m| m.token.clone()).or_else(|| old.and_then(|o| o.field(field::TOKEN_SET)).map(str::to_string));
    if let Some(t) = set.filter(|t| !t.is_empty()) {
        fields.push((field::TOKEN_SET.to_string(), t));
    }
    let (group, every) = match (&c.mark, old) {
        (Some(m), _) => (Some(m.group.clone()), m.every),
        (None, Some(o)) => (o.field(field::GROUP).map(str::to_string), o.field(field::EVERY) == Some("true")),
        (None, None) => (None, false),
    };
    if let Some(g) = group.filter(|g| !g.is_empty()) {
        fields.push((field::GROUP.to_string(), g));
    }
    if every {
        fields.push((field::EVERY.to_string(), "true".into()));
    }
}

fn nothing_new(signed: Option<&[u8]>, made: &[u8], why: &[String]) -> bool {
    use crate::resign::Reason;
    let why: Vec<&String> = why.iter().filter(|w| *w != super::FEES_DUE).collect();
    let moved = !why.is_empty() && why.iter().all(|w| Reason::of(w).is_some_and(|r| r != Reason::Expiry));
    let (Some(old), Ok(new)) = (signed.and_then(|b| eravon_terms::doc::terms(b).ok()), eravon_terms::doc::terms(made)) else { return false };
    moved && crate::next::same_but_for_time(&old, &new)
}

pub(super) fn save_with(c: &Ctx<'_>, id: Option<&str>, d: &Draft, why: &[String], auto: bool, publish: bool, seen: Option<&[crate::resolve::Fee]>) -> Result<Saved, Fault> {
    crate::mark::mark(crate::mark::FEATURE);
    let asked_at = id.filter(|_| publish).map(|i| Ok::<_, Fault>(prev_of(c, i)?.ok().map_or(0, |r| super::relist::version_in(&r)))).transpose()?;
    let _turn = id.filter(|_| publish).map(|i| super::turn::Turn::wait(c.data, i));
    let (prev, listed, signed_prev) = match id {
        Some(i) => match prev_of(c, i)? {
            Ok(r) => (
                r.field(field::VERSION).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0),
                r.field(field::LISTED).map(str::to_string),
                r.field(field::FEES_SIGNED).and_then(crate::resolve::fees_of_text),
            ),
            Err(eravon_store::fault::Fault::Missing(_)) => (0, None, None),
            Err(e) => return Err(e.into()),
        },
        None => (0, None, None),
    };
    let chain = chain_for(c, id)?;
    let co = crate::company::of(c.data, c.me, &c.route, c.registries, c.now);
    let (verdict, resolved, made, decimals) = judge_with(c, d, id, prev + 1, &co, chain);
    gate(&verdict)?;
    if let (true, Some(seen), Some(_)) = (publish, seen, made.as_ref()) {
        seen_check(&resolved.fees, seen)?;
    }
    if auto && made.is_some() {
        let base = seen.map(<[_]>::to_vec).or(signed_prev);
        if !resign_seen(&resolved.fees, base.as_deref()) {
            let id = id.map(str::to_string).ok_or_else(|| Fault::Missing(String::new()))?;
            let mut owed = why.to_vec();
            if !owed.iter().any(|w| w == super::FEES_DUE) {
                owed.push(super::FEES_DUE.into());
            }
            keep_pending_with(c, &id, &owed, super::E_GOODS_FEES_CHANGED, &[(field::FEES_NEW.to_string(), crate::resolve::fees_text(&resolved.fees))])?;
            return Ok(Saved {
                id,
                chain,
                draft: false,
                version: prev,
                terms_hash: None,
                verdict,
                resolved,
                link: None,
                link_state: Some((super::E_GOODS_FEES_CHANGED.into(), "费用变了:新费用待卖家确认,确认之后才重签".into())),
                company_refused: None,
                pending: owed,
            });
        }
    }
    if let (true, Some(m), Some(i)) = (auto && publish && seen.is_none(), made.as_ref(), id)
        && nothing_new(super::terms_of(c.data, c.me, i)?.as_deref(), &m.bytes, why)
    {
        return Ok(Saved { id: i.to_string(), chain, draft: false, version: prev, terms_hash: None, verdict, resolved, link: None, link_state: None, company_refused: None, pending: Vec::new() });
    }
    if let (true, Some(m), Some(i)) = (publish && !auto, made.as_ref(), id)
        && let Some((h, rec)) = standing(c, i, prev, &m.bytes, asked_at.is_some_and(|v| v < prev))?
    {
        let pending: Vec<String> = rec.field(field::PENDING).unwrap_or_default().split(',').filter(|w| !w.is_empty()).map(str::to_string).collect();
        let link = rec.field(field::LINK).filter(|_| !pending.iter().any(|p| p == POST)).map(str::to_string);
        let link_state = link.is_none().then(|| (crate::link::E_GOODS_LINK_UNPOSTED.to_string(), "这一版已签好,不另签".to_string()));
        return Ok(Saved { id: i.to_string(), chain, draft: false, version: prev, terms_hash: Some(h), verdict, resolved, link, link_state, company_refused: None, pending });
    }
    let made = made.filter(|_| publish);
    let bytes = made.as_ref().map(|m| m.bytes.clone());
    let company = co.ok().flatten();
    if auto && bytes.is_none() {
        let id = id.map(str::to_string).ok_or_else(|| Fault::Missing(String::new()))?;
        let first = verdict.missing.first().map(|m| m.name.clone()).unwrap_or_else(|| "E_GOODS_NO_LINK".into());
        keep_pending(c, &id, why, &first)?;
        return Ok(Saved {
            id,
            chain,
            draft: false,
            version: prev,
            terms_hash: None,
            verdict,
            resolved,
            link: None,
            link_state: Some((first, "自动重签未完成,已保留原样".into())),
            company_refused: None,
            pending: why.to_vec(),
        });
    }
    let mut link = None;
    let mut link_state = None;
    let mut company_refused: Option<(String, String)> = None;
    let mut pending: Vec<String> = Vec::new();
    let mut signed: Vec<String> = Vec::new();
    let mut exported: Option<crate::company::Exported> = None;
    if let Some(b) = &bytes {
        match sigs_of(c, company.as_ref(), b) {
            Err(w) => presign_retry(&mut pending, &mut link_state, w),
            Ok(sigs) => {
                signed = sigs.clone();
                match crate::link::make(b, &sigs, &resolved) {
                    Ok(m) => {
                        if let Some(co) = &company {
                            match crate::company::export(co, &c.route, b, &m.listing, c.now, &quotes_of(&resolved)) {
                                Ok(x) => exported = Some(x),
                                Err(w) => company_refused = Some(w),
                            }
                        }
                        link = Some(m)
                    }
                    Err(w) => presign_retry(&mut pending, &mut link_state, w),
                }
            }
        }
    }
    if !c.signer.live() {
        let (name, detail) = crate::sign::stale();
        return Err(Fault::Store { name: "E_GOODS_STALE", detail: format!("{name}:{detail}") });
    }
    let s = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let id = match id {
        Some(i) => i.to_string(),
        None => fresh_id(&s, c.data, c.me, c.now)?,
    };
    let owner = super::view::owner_in(&s, c.data, c.me, &id)?;
    let formal = bytes.is_some();
    let version = if formal { prev + 1 } else { prev };
    let old = s.get(&owner, Box_::Products, &id).ok();
    if let Some(old) = old.as_ref().filter(|o| !formal && stays_live(Some(o))) {
        let mut fields: Vec<(String, String)> = old.fields.iter().filter(|(k, _)| k != field::EDITING && k != field::CHAIN && (resolved.fees.is_empty() || k != field::FEES_SHOWN)).cloned().collect();
        fields.push((field::EDITING.to_string(), "draft".into()));
        fields.push((field::CHAIN.to_string(), chain.to_string()));
        if !resolved.fees.is_empty() {
            fields.push((field::FEES_SHOWN.to_string(), crate::resolve::fees_text(&resolved.fees)));
        }
        stamp(&mut fields, c, Some(old));
        s.put(&owner, Kind::Product, &id, &fields, &[(edit_part().to_string(), d.seal())], c.now)?;
        return Ok(Saved { id, chain, draft: true, version: prev, terms_hash: None, verdict, resolved, link: None, link_state, company_refused, pending });
    }
    let mut fields = vec![
        (field::TITLE.to_string(), d.name.clone()),
        (field::DRAFT.to_string(), (!formal).to_string()),
        (field::VERSION.to_string(), version.to_string()),
        (field::LISTED.to_string(), listed_after(formal && !auto, old.as_ref(), listed)),
        (field::CHAIN.to_string(), chain.to_string()),
    ];
    stamp(&mut fields, c, old.as_ref());
    let resign = why.iter().any(|w| crate::resign::Reason::of(w).is_some());
    if let Some(o) = old.as_ref() {
        for k in super::relist::CARRIED.into_iter().filter(|k| resign || !super::relist::RELIST_ONLY.contains(k)) {
            if let Some(v) = o.field(k) {
                fields.push((k.to_string(), v.to_string()));
            }
        }
    }
    let mut terms_hash = None;
    if let Some(b) = &bytes {
        let h = eravon_galeed::hash::hex_encode(&eravon_terms::doc::terms_hash(b));
        let tid = format!("terms-{id}-v{version}");
        let mut tparts = vec![(PART_TERMS.to_string(), b.clone())];
        if let Some(m) = &made {
            for (name, text) in [(PART_GOODS_TEXT, &m.goods_text), (PART_DELIVERY_TEXT, &m.delivery_text)] {
                if let Some(t) = text {
                    tparts.push((name.to_string(), t.as_bytes().to_vec()));
                }
            }
        }
        s.put(&owner, Kind::TermsDocument, &tid, &[(field::TERMS_HASH.into(), h.clone())], &tparts, c.now)?;
        fields.push((field::TERMS_HASH.to_string(), h.clone()));
        fields.push((field::TERMS_ID.to_string(), tid));
        terms_hash = Some(h);
    }
    if !signed.is_empty() && company.is_none() {
        let rows: Vec<(String, String)> = signed.iter().enumerate().map(|(i, sig)| (format!("c{i}"), sig.clone())).collect();
        s.put(&owner, Kind::OfferSignature, &format!("sig-{id}-v{version}"), &rows, &[], c.now)?;
    }
    if let Some(m) = &link {
        put_listing(&s, c, &owner, &id, version, m, decimals, exported.as_ref())?;
        if !pending.iter().any(|p| p == POST) {
            pending.push(POST.into());
        }
        if link_state.is_none() {
            link_state = Some((crate::link::E_GOODS_LINK_UNPOSTED.into(), "清单尚未发上公告板,发布后才有付款链接".into()));
        }
        if let Some(co) = &company {
            company_marks(&mut fields, exported.as_ref(), co);
            if let Some((n, d)) = &company_refused {
                fields.push((field::COMPANY_REFUSED.to_string(), format!("{n}|{d}")));
            }
        }
    } else if formal {
        if let Some(old) = &old {
            for k in kept_fields() {
                if let Some(v) = old.field(k) {
                    fields.push((k.to_string(), v.to_string()));
                }
            }
        }
    }
    let shown_now = !resolved.fees.is_empty() && (!auto || seen.is_some());
    if shown_now {
        fields.push((field::FEES_SHOWN.to_string(), crate::resolve::fees_text(&resolved.fees)));
    } else if let Some(v) = old.as_ref().and_then(|o| o.field(field::FEES_SHOWN)) {
        fields.push((field::FEES_SHOWN.to_string(), v.to_string()));
    }
    if formal && !resolved.fees.is_empty() {
        fields.push((field::FEES_SIGNED.to_string(), crate::resolve::fees_text(&resolved.fees)));
    }
    if auto && old.as_ref().is_some_and(|o| o.field(field::EDITING).is_some()) {
        fields.push((field::EDITING.to_string(), "draft".into()));
    }
    if let Some((n, _)) = &link_state {
        fields.push((field::LINK_STATE.to_string(), n.clone()));
    }
    if !pending.is_empty() {
        fields.push((field::PENDING.to_string(), pending.join(",")));
    }
    if !formal {
        if let Some(o) = old.as_ref() {
            for k in [field::FAULT, field::SENT] {
                if let Some(v) = o.field(k) {
                    fields.push((k.to_string(), v.to_string()));
                }
            }
        }
    }
    s.put(&owner, Kind::Product, &id, &fields, &[(PART_DRAFT.into(), d.seal())], c.now)?;
    drop(s);
    Ok(Saved { id, chain, draft: !formal, version, terms_hash, verdict, resolved, link: None, link_state, company_refused, pending })
}

fn sent_unread(rec: &eravon_store::record::Record) -> bool {
    rec.field(field::DRAFT) == Some("false")
        && rec.field(field::REVOKED).is_none()
        && rec.field(field::PENDING).unwrap_or_default().split(',').any(|w| w == POST)
        && rec.field(field::SENT).is_some_and(|t| !t.is_empty())
        && super::view::SendFault::of(rec).is_some_and(|f| f.kind == super::view::Sent::Post)
}

fn standing(c: &Ctx<'_>, id: &str, version: u64, made: &[u8], just_signed: bool) -> Result<Option<(String, eravon_store::record::Record)>, Fault> {
    let Ok(rec) = prev_of(c, id)? else { return Ok(None) };
    if !just_signed && !sent_unread(&rec) {
        return Ok(None);
    }
    let signed = super::terms_of(c.data, c.me, id)?;
    let (Some(old), Ok(new)) = (signed.as_deref().and_then(|b| eravon_terms::doc::terms(b).ok()), eravon_terms::doc::terms(made)) else { return Ok(None) };
    if !crate::next::same_but_for_time(&old, &new) || old.expiry <= c.now {
        return Ok(None);
    }
    if rec.field(field::EDITING).is_some() {
        let s = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
        let owner = super::view::owner_in(&s, c.data, c.me, id)?;
        let rec = s.get(&owner, Box_::Products, id)?;
        if super::relist::version_in(&rec) == version {
            let fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| k != field::EDITING).cloned().collect();
            s.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
        }
    }
    Ok(Some((eravon_galeed::hash::hex_encode(&old.terms_hash), rec)))
}

fn listed_after(by_hand: bool, old: Option<&eravon_store::record::Record>, before: Option<String>) -> String {
    if by_hand {
        return "true".into();
    }
    old.and_then(|o| o.field(field::LISTED)).map(str::to_string).or(before).unwrap_or_else(|| "true".into())
}

fn quotes_of(r: &Resolved) -> Vec<String> {
    r.judges.iter().map(|j| j.quote.clone()).chain(r.guilds.iter().map(|g| g.quote.clone())).collect()
}

pub const POST: &str = "post";

pub const PRESIGN: &str = "presign";

fn put_listing(s: &eravon_vault::store::Store, c: &Ctx<'_>, owner: &str, id: &str, version: u64, m: &crate::link::Made, decimals: Option<u64>, exported: Option<&crate::company::Exported>) -> Result<(), Fault> {
    let mut parts = vec![(PART_LISTING.to_string(), m.listing.clone())];
    if let Some(x) = exported {
        parts.push((PART_PROPOSAL.to_string(), x.proposal.clone()));
        for o in &x.docs {
            if !parts.iter().any(|(n, _)| *n == o.name) {
                parts.push((o.name.clone(), o.bytes.clone()));
            }
        }
    }
    s.put(
        owner,
        Kind::Payload,
        &listing_id(id, version),
        &[
            (field::DECIMALS.into(), decimals.map(|x| x.to_string()).unwrap_or_default()),
            (field::EXPIRY.into(), m.expiry.to_string()),
            (field::VERSION.into(), version.to_string()),
        ],
        &parts,
        c.now,
    )?;
    Ok(())
}

pub trait Sender {
    fn send(&mut self, call: &eravon_standard::call::Call) -> Result<String, (String, String)>;

    fn sent(&self) -> Option<String> {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posted {
    pub link: String,
    pub tx: String,
    pub hash: String,
    pub expiry: u64,
}

fn chain_fault((name, detail): (String, String)) -> Fault {
    Fault::Chain { name, detail }
}

fn unsent((name, detail): (String, String)) -> Fault {
    Fault::Unsent { name, detail }
}

pub const HELD: &str = "E_V_NOT_SENT";


pub(super) fn fault_kept(c: &Ctx<'_>, id: &str, kind: super::view::Sent, e: &Fault, tx: Option<&str>) -> Result<(), Fault> {
    let (name, detail) = e.said();
    if name == HELD {
        return Ok(());
    }
    let s = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let owner = super::view::owner_in(&s, c.data, c.me, id)?;
    let rec = s.get(&owner, Box_::Products, id)?;
    let mut fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| k != field::FAULT && (tx.is_none() || k != field::SENT)).cloned().collect();
    fields.push((field::FAULT.to_string(), super::view::SendFault { kind, name, detail }.text()));
    if let Some(t) = tx {
        fields.push((field::SENT.to_string(), t.to_string()));
    }
    s.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    Ok(())
}

pub fn post(c: &Ctx<'_>, id: &str, sender: &mut dyn Sender) -> Result<Posted, Fault> {
    crate::mark::mark(crate::mark::FEATURE);
    let _turn = super::turn::Turn::wait(c.data, id);
    let r = eravon_vault::store::open_read(c.data)?;
    let owner = super::view::owner_in(&r, c.data, c.me, id)?;
    let rec = r.get(&owner, Box_::Products, id)?;
    if rec.field(field::REVOKED).is_some() {
        return Err(Fault::Revoked(id.to_string()));
    }
    if rec.field(field::DRAFT) != Some("false") {
        return Err(Fault::Nothing(format!("{id} 还是草稿:先发布(product-publish)再上板")));
    }
    let version: u64 = rec.field(field::VERSION).and_then(|x| x.parse().ok()).unwrap_or(0);
    let lid = listing_id(id, version);
    let lrec = match r.get(&owner, Box_::Products, &lid) {
        Ok(x) => x,
        Err(eravon_store::fault::Fault::Missing(_)) => return Err(Fault::Nothing(format!("{id} 第 {version} 版的清单没建成({}):先补签", rec.field(field::LINK_STATE).unwrap_or(PRESIGN)))),
        Err(e) => return Err(e.into()),
    };
    let listing = r.part(&owner, Box_::Products, &lid, PART_LISTING)?;
    let expiry: u64 = lrec.field(field::EXPIRY).and_then(|x| x.parse().ok()).unwrap_or(0);
    if let (Some(tx), Some(link)) = (lrec.field(field::POSTED_TX), lrec.field(field::LINK)) {
        return Ok(Posted { link: link.to_string(), tx: tx.to_string(), hash: lrec.field(field::POSTED_HASH).unwrap_or_default().to_string(), expiry });
    }
    let tid = rec.field(field::TERMS_ID).ok_or_else(|| Fault::Nothing(format!("{id} 没有条款")))?.to_string();
    if r.get(&owner, Box_::Products, &tid)?.field(field::REVOKED).is_some() {
        return Err(Fault::Revoked(id.to_string()));
    }
    let terms = r.part(&owner, Box_::Products, &tid, PART_TERMS)?;
    let sent_before = rec.field(field::SENT).filter(|x| !x.is_empty()).map(str::to_string);
    drop(r);
    let hash = eravon_galeed::hash::sha256(&listing);
    let mut tx_out: Option<String> = None;
    let got = (|| -> Result<(String, String), Fault> {
        posted_seen(&rec, id, version)?;
        let terms_hash = eravon_terms::doc::terms_hash(&terms);
        let t = eravon_terms::doc::terms(&terms).map_err(|f| Fault::Form(format!("{id}:{}", f.token.name())))?;
        let chain = t.chain_id;
        handed_on(&eravon_vault::store::keys_of(c.data, c.me)?, c.me, id, &t.seller_key, || stands_on(c, &t.seller_key))?;
        company_proposes(&[c.me.to_string()], id, &t.seller_key)?;
        let (rt, table) = c.route.clone().map_err(chain_fault)?;
        if let Some(tx) = &sent_before {
            if read_back(tx, super::relist::landed_of(&rt, &table, &terms_hash, tx, &hash))? {
                let link = crate::link::link_of(chain, tx, &listing).map_err(chain_fault)?;
                return Ok((tx.clone(), link));
            }
        }
        key_stands(c, true).map_err(|(name, detail)| if name == E_GOODS_KEY_HANDED_ON { Fault::HandedOn(detail) } else { Fault::Chain { name, detail } })?;
        let call = crate::link::post_call(&terms_hash, &listing).map_err(chain_fault)?;
        let tx = match sender.send(&call) {
            Ok(tx) => tx,
            Err(e) => {
                tx_out = sender.sent();
                return Err(unsent(e));
            }
        };
        tx_out = Some(tx.clone());
        if !read_back(&tx, super::relist::landed_of(&rt, &table, &terms_hash, &tx, &hash))? {
            return Err(Fault::Chain { name: E_GOODS_POST_UNSEEN.into(), detail: format!("交易 {tx} 的回执里读不到这份清单(公告板地址、hash 与 key 三样)") });
        }
        let link = crate::link::link_of(chain, &tx, &listing).map_err(chain_fault)?;
        Ok((tx, link))
    })();
    let (tx, link) = match got {
        Ok(x) => x,
        Err(e @ Fault::Proposes(_)) => return Err(e),
        Err(e) => {
            fault_kept(c, id, super::view::Sent::Post, &e, tx_out.as_deref().or(sent_before.as_deref()))?;
            return Err(e);
        }
    };
    let hash = eravon_galeed::hash::hex_encode(&hash);
    let s = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let lrec = s.get(&owner, Box_::Products, &lid)?;
    let mut lf: Vec<(String, String)> = lrec.fields.iter().filter(|(k, _)| ![field::POSTED_TX, field::POSTED_HASH, field::LINK].contains(&k.as_str())).cloned().collect();
    lf.push((field::POSTED_TX.to_string(), tx.clone()));
    lf.push((field::POSTED_HASH.to_string(), hash.clone()));
    lf.push((field::LINK.to_string(), link.clone()));
    s.put(&owner, Kind::Payload, &lid, &lf, &[], c.now)?;
    let rec = s.get(&owner, Box_::Products, id)?;
    let mut fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| ![field::LINK, field::LINK_EXPIRY, field::LINK_STATE, field::PENDING, field::FAULT, field::SENT, super::relist::RELIST_FAULT].contains(&k.as_str())).cloned().collect();
    fields.push((field::LINK.to_string(), link.clone()));
    fields.push((field::LINK_EXPIRY.to_string(), expiry.to_string()));
    let left: Vec<&str> = rec.field(field::PENDING).unwrap_or_default().split(',').filter(|x| !x.is_empty() && *x != POST).collect();
    if !left.is_empty() {
        fields.push((field::PENDING.to_string(), left.join(",")));
    }
    if let Some((_, owed)) = super::relist::owes_next(c, id, &rec, &eravon_vault::store::keys_of(c.data, c.me)?)? {
        fields.retain(|(k, _)| k != super::relist::NEXT_OWED);
        fields.push((super::relist::NEXT_OWED.to_string(), owed));
    }
    s.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    Ok(Posted { link, tx, hash, expiry })
}

fn read_back(tx: &str, seen: Result<super::relist::Landed, Fault>) -> Result<bool, Fault> {
    use super::relist::Landed;
    let unread = |why: String| Fault::Unsent { name: E_SENT_UNREAD.into(), detail: format!("交易 {tx} 已发出,还没有读回:{why};再发布会先读它,不另发") };
    match seen {
        Ok(Landed::Seen) => Ok(true),
        Ok(Landed::Void) => Ok(false),
        Ok(Landed::Waiting) => Err(unread("还没有进块".into())),
        Err(e) => Err(unread(e.detail())),
    }
}

pub const E_SENT_UNREAD: &str = "E_V_UNCONFIRMED";

fn handed_on(archive: &[String], me: &str, id: &str, seller: &str, stands: impl FnOnce() -> Result<bool, (String, String)>) -> Result<(), Fault> {
    if seller.eq_ignore_ascii_case(me) || !archive.iter().any(|k| seller.eq_ignore_ascii_case(k)) {
        return Ok(());
    }
    match stands() {
        Ok(true) => Ok(()),
        Ok(false) => Err(Fault::HandedOn(format!("{id} 这一版签的是换钥前的钥 {seller}:换钥之后登的清单谁也付不进;改一改再发布一版"))),
        Err((name, detail)) => Err(Fault::Chain { name, detail }),
    }
}

fn stands_on(c: &Ctx<'_>, key: &str) -> Result<bool, (String, String)> {
    let (t, table) = c.route.clone()?;
    eravon_standard::chain::current(&t, &table, key).map(|r| r.value.eq_ignore_ascii_case(key)).map_err(|e| (e.name(), e.detail()))
}

fn company_proposes(keys: &[String], id: &str, seller: &str) -> Result<(), Fault> {
    if keys.iter().any(|k| seller.eq_ignore_ascii_case(k)) {
        return Ok(());
    }
    Err(Fault::Proposes(format!("{id} 是公司 {seller} 的商品:上板与撤单由公司执行提案,本席钥不发")))
}


pub const E_GOODS_COMPANY_PROPOSES: &str = "E_GOODS_COMPANY_PROPOSES";

fn posted_seen(rec: &eravon_store::record::Record, id: &str, version: u64) -> Result<(), Fault> {
    let read = |k: &str| rec.field(k).and_then(crate::resolve::fees_of_text).filter(|f| !f.is_empty());
    let (signed, shown) = (read(field::FEES_SIGNED), read(field::FEES_SHOWN));
    let unseen = || Fault::Unseen(format!("{id} 第 {version} 版签进去的费用({})与示过的费用({})对不上:先保存,看过费用再发布,再上板", fees_said(signed.as_deref()), fees_said(shown.as_deref())));
    let (Some(s), Some(w)) = (signed.as_deref(), shown.as_deref()) else { return Err(unseen()) };
    if crate::resolve::same_fees(s, w) { Ok(()) } else { Err(unseen()) }
}

fn fees_said(f: Option<&[crate::resolve::Fee]>) -> String {
    let Some(f) = f else { return "没有记下".into() };
    f.iter()
        .map(|x| match &x.priced {
            Ok(q) => format!("{} 金额 {} · 判官费 {} · 诉讼费 {} · 押金 {}", x.candidate, x.amount.to_dec(), q.premium.to_dec(), q.lf.to_dec(), q.deposit.to_dec()),
            Err((n, _)) => format!("{} 金额 {} · 费用没定出({n})", x.candidate, x.amount.to_dec()),
        })
        .collect::<Vec<_>>()
        .join(";")
}

pub const E_GOODS_POST_UNSEEN: &str = "E_GOODS_POST_UNSEEN";
pub const E_GOODS_KEY_HANDED_ON: &str = "E_GOODS_KEY_HANDED_ON";
pub const E_GOODS_REVOKE_UNSEEN: &str = "E_GOODS_REVOKE_UNSEEN";

pub fn revoke(c: &Ctx<'_>, id: &str, sender: &mut dyn Sender) -> Result<String, Fault> {
    crate::mark::mark(crate::mark::FEATURE);
    let r = eravon_vault::store::open_read(c.data)?;
    let owner = super::view::owner_in(&r, c.data, c.me, id)?;
    let rec = r.get(&owner, Box_::Products, id)?;
    let fault = super::view::SendFault::of(&rec);
    if let Some(tx) = rec.field(field::REVOKED).map(str::to_string) {
        drop(r);
        if let Err(e) = older_down(c, id, "", sender) {
            fault_kept(c, id, super::view::Sent::Revoke, &e, None)?;
            return Err(e);
        }
        if fault.is_some() {
            revoked_recorded(c.data, c.me, c.writer, c.now, id, &tx)?;
        }
        return Ok(tx);
    }
    let tid = rec.field(field::TERMS_ID).ok_or_else(|| Fault::Nothing(format!("{id} 没有上过架的条款,无可下架")))?.to_string();
    let terms = r.part(&owner, Box_::Products, &tid, PART_TERMS)?;
    let t = eravon_terms::doc::terms(&terms).map_err(|f| Fault::Form(format!("{id}:{}", f.token.name())))?;
    let noted = r.get(&owner, Box_::Products, &tid)?.field(field::REVOKED).map(str::to_string);
    let tried = fault.is_some_and(|f| f.kind == super::view::Sent::Revoke);
    let sent_before = rec.field(field::SENT).filter(|x| !x.is_empty() && tried).map(str::to_string);
    drop(r);
    company_proposes(&eravon_vault::store::keys_of(c.data, c.me)?, id, &t.seller_key)?;
    let older = older_down(c, id, &tid, sender);
    if let Err(e) = &older
        && e.said().0 == HELD
    {
        return Err(e.clone());
    }
    let (got, tx_out) = match noted {
        Some(tx) => (Ok(Some(tx)), None),
        None => revoke_sent(c, &t, tried, sender),
    };
    let tx = match got {
        Ok(Some(tx)) => tx,
        Ok(None) => sent_before.clone().unwrap_or_else(|| "chain".into()),
        Err(e) => {
            fault_kept(c, id, super::view::Sent::Revoke, &e, tx_out.as_deref().or(sent_before.as_deref()))?;
            return Err(e);
        }
    };
    if let Err(e) = older {
        version_revoked(c.data, c.me, c.writer, c.now, &tid, &tx)?;
        fault_kept(c, id, super::view::Sent::Revoke, &e, None)?;
        return Err(e);
    }
    revoked_recorded(c.data, c.me, c.writer, c.now, id, &tx)?;
    Ok(tx)
}

fn older_down(c: &Ctx<'_>, id: &str, but: &str, sender: &mut dyn Sender) -> Result<(), Fault> {
    let mut first = Ok(());
    for v in still_out(c.data, c.me, id, but, c.now)? {
        match revoke_version(c, id, &v.tid, sender) {
            Ok(_) => {}
            Err(e) if e.said().0 == HELD => return Err(e),
            Err(e) => first = first.and(Err(e)),
        }
    }
    first
}

fn still_out(data: &str, me: &str, id: &str, but: &str, now: u64) -> Result<Vec<super::relist::Version>, Fault> {
    Ok(super::relist::payable(data, me, id, now)?.into_iter().filter(|v| v.tid != but && v.posted.is_some() && super::relist::signed_with(&v.terms, me)).collect())
}

pub fn revoke_calls(data: &str, me: &str, id: &str, now: u64) -> Result<Vec<eravon_standard::call::Call>, Fault> {
    if let Some(product) = product_of_terms(id) {
        return calls_for(super::relist::versions(data, me, product)?.into_iter().filter(|v| v.tid == id && !v.revoked).map(|v| (v.tid, v.terms)).collect());
    }
    let rec = super::view::record(data, me, id)?;
    let head = rec.field(field::TERMS_ID).filter(|_| rec.field(field::REVOKED).is_none()).map(str::to_string);
    let mut docs: Vec<(String, Vec<u8>)> = still_out(data, me, id, head.as_deref().unwrap_or_default(), now)?.into_iter().map(|v| (v.tid, v.terms)).collect();
    if let Some(tid) = head {
        let r = eravon_vault::store::open_read(data)?;
        let owner = super::view::owner_in(&r, data, me, id)?;
        if r.get(&owner, Box_::Products, &tid)?.field(field::REVOKED).is_none() {
            let terms = r.part(&owner, Box_::Products, &tid, PART_TERMS)?;
            docs.push((tid, terms));
        }
    }
    calls_for(docs)
}

fn calls_for(docs: Vec<(String, Vec<u8>)>) -> Result<Vec<eravon_standard::call::Call>, Fault> {
    docs.into_iter()
        .map(|(tid, terms)| {
            let t = eravon_terms::doc::terms(&terms).map_err(|f| Fault::Form(format!("{tid}:{}", f.token.name())))?;
            eravon_standard::call::revoke(&t.logic, &t.seller_key, &t.terms_hash).map_err(|f| Fault::Chain { name: f.name(), detail: f.detail() })
        })
        .collect()
}

fn revoke_sent(c: &Ctx<'_>, t: &eravon_terms::doc::Terms, ask_first: bool, sender: &mut dyn Sender) -> (Result<Option<String>, Fault>, Option<String>) {
    let mut tx_out: Option<String> = None;
    let got = (|| -> Result<Option<String>, Fault> {
        let read = || revoked_said(c, t);
        if ask_first && read()?.value {
            return Ok(None);
        }
        let call = eravon_standard::call::revoke(&t.logic, &t.seller_key, &t.terms_hash).map_err(|f| Fault::Chain { name: f.name(), detail: f.detail() })?;
        let tx = match sender.send(&call) {
            Ok(tx) => tx,
            Err(e) => {
                tx_out = sender.sent();
                return Err(unsent(e));
            }
        };
        tx_out = Some(tx.clone());
        if !read()?.value {
            return Err(Fault::Chain { name: E_GOODS_REVOKE_UNSEEN.into(), detail: format!("交易 {tx} 已上链,逻辑合约读 revoked 仍为否") });
        }
        Ok(Some(tx))
    })();
    (got, tx_out)
}

pub fn product_of_terms(tid: &str) -> Option<&str> {
    tid.strip_prefix("terms-")?.rsplit_once("-v").map(|(id, _)| id)
}

pub fn revoke_version(c: &Ctx<'_>, id: &str, tid: &str, sender: &mut dyn Sender) -> Result<Option<String>, Fault> {
    crate::mark::mark(crate::mark::FEATURE);
    let r = eravon_vault::store::open_read(c.data)?;
    let owner = super::view::owner_in(&r, c.data, c.me, id)?;
    if r.get(&owner, Box_::Products, tid)?.field(field::REVOKED).is_some() {
        return Ok(None);
    }
    let terms = r.part(&owner, Box_::Products, tid, PART_TERMS)?;
    let t = eravon_terms::doc::terms(&terms).map_err(|f| Fault::Form(format!("{tid}:{}", f.token.name())))?;
    drop(r);
    company_proposes(&eravon_vault::store::keys_of(c.data, c.me)?, id, &t.seller_key)?;
    let tx = revoke_sent(c, &t, true, sender).0?;
    version_revoked(c.data, c.me, c.writer, c.now, tid, tx.as_deref().unwrap_or("chain"))?;
    Ok(tx)
}

pub fn revoke_posted(c: &Ctx<'_>, t: &eravon_terms::doc::Terms, sender: &mut dyn Sender) -> Result<Option<String>, Fault> {
    crate::mark::mark(crate::mark::FEATURE);
    if !eravon_vault::store::keys_of(c.data, c.me)?.iter().any(|k| t.seller_key.eq_ignore_ascii_case(k)) {
        return Err(Fault::Nothing(format!("这条链接的商品由 {} 签出,不是 {} 的,没有撤", t.seller_key, c.me)));
    }
    let tx = revoke_sent(c, t, true, sender).0?;
    let hash = eravon_galeed::hash::hex_encode(&t.terms_hash);
    let here: Vec<String> = super::view::records(c.data, c.me)?.into_iter().filter(|(_, r)| r.kind == Kind::TermsDocument && r.field(field::TERMS_HASH).is_some_and(|h| super::limit::bare(h) == super::limit::bare(&hash))).filter_map(|(_, r)| product_of_terms(&r.id).map(str::to_string)).collect();
    for id in here {
        version_taken_down(c.data, c.me, c.writer, c.now, &id, &hash, tx.as_deref().unwrap_or("chain"))?;
    }
    Ok(tx)
}

pub(super) fn version_revoked(data: &str, me: &str, writer: &str, now: u64, tid: &str, tx: &str) -> Result<(), Fault> {
    let s = eravon_vault::store::open_write(data, writer, now)?;
    let owner = super::view::owner_in(&s, data, me, tid)?;
    let rec = s.get(&owner, Box_::Products, tid)?;
    if rec.field(field::REVOKED).is_some() {
        return Ok(());
    }
    let mut fields = rec.fields.clone();
    fields.push((field::REVOKED.to_string(), tx.to_string()));
    s.put(&owner, Kind::TermsDocument, tid, &fields, &[], now)?;
    Ok(())
}

pub fn revoked_recorded(data: &str, me: &str, writer: &str, now: u64, id: &str, tx: &str) -> Result<(), Fault> {
    if let Some(tid) = product_revoked(data, me, writer, now, id, tx)? {
        version_revoked(data, me, writer, now, &tid, tx)?;
    }
    Ok(())
}

fn product_revoked(data: &str, me: &str, writer: &str, now: u64, id: &str, tx: &str) -> Result<Option<String>, Fault> {
    let s = eravon_vault::store::open_write(data, writer, now)?;
    let owner = super::view::owner_in(&s, data, me, id)?;
    let rec = s.get(&owner, Box_::Products, id)?;
    let mut fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| ![field::LISTED, field::REVOKED, field::FAULT, field::SENT].contains(&k.as_str())).cloned().collect();
    fields.push((field::LISTED.to_string(), "false".into()));
    fields.push((field::REVOKED.to_string(), tx.to_string()));
    s.put(&owner, Kind::Product, id, &fields, &[], now)?;
    Ok(rec.field(field::TERMS_ID).map(str::to_string))
}

pub fn version_taken_down(data: &str, me: &str, writer: &str, now: u64, id: &str, terms_hash: &str, tx: &str) -> Result<(), Fault> {
    let bare = |h: &str| h.trim_start_matches("0x").to_ascii_lowercase();
    for v in super::relist::versions(data, me, id)?.iter().filter(|v| bare(&v.terms_hash) == bare(terms_hash)) {
        version_revoked(data, me, writer, now, &v.tid, tx)?;
    }
    let before = eravon_vault::store::keys_of(data, me)?.split_off(1);
    if super::relist::payable(data, me, id, now)?.iter().all(|v| before.iter().any(|k| super::relist::signed_with(&v.terms, k))) {
        product_revoked(data, me, writer, now, id, tx)?;
    }
    Ok(())
}

pub fn revoke_proposal(c: &Ctx<'_>, id: &str, dir: &str) -> Result<String, Fault> {
    crate::mark::mark(crate::mark::FEATURE);
    let s = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let owner = super::view::owner_in(&s, c.data, c.me, id)?;
    let rec = s.get(&owner, Box_::Products, id)?;
    if rec.field(field::REVOKED).is_some() {
        return Err(Fault::Revoked(id.to_string()));
    }
    let tid = rec.field(field::TERMS_ID).ok_or_else(|| Fault::Nothing(format!("{id} 没有上过架的条款,无可下架")))?.to_string();
    let terms = s.part(&owner, Box_::Products, &tid, PART_TERMS)?;
    let t = eravon_terms::doc::terms(&terms).map_err(|f| Fault::Form(format!("{id}:{}", f.token.name())))?;
    if eravon_vault::store::keys_of(c.data, c.me)?.iter().any(|k| t.seller_key.eq_ignore_ascii_case(k)) {
        return Err(Fault::Nothing(format!("{id} 是本席钥的商品:直接链上下架")));
    }
    let (proposal, docs) = crate::company::revoke_export(&c.route, t.chain_id, &t.logic, &t.seller_key, &t.terms_hash).map_err(|(n, d)| Fault::Company(format!("{n}:{d}")))?;
    let version: u64 = rec.field(field::VERSION).and_then(|x| x.parse().ok()).unwrap_or(0);
    let out = super::view::revoke_dir(dir, id, version);
    let path = super::view::write_proposal(&out, &proposal, &docs)?;
    let mut fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| k != field::REVOKING).cloned().collect();
    fields.push((field::REVOKING.to_string(), path.clone()));
    s.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    Ok(path)
}

pub(super) fn company_marks(fields: &mut Vec<(String, String)>, exported: Option<&crate::company::Exported>, co: &crate::company::Company) {
    fields.push((field::COMPANY.to_string(), "awaiting".into()));
    fields.push((field::COMPANY_DIGESTS.to_string(), exported.map(|x| x.digests.join(",")).unwrap_or_default()));
    fields.push((field::COMPANY_ADDRESS.to_string(), co.address.clone()));
    if let Some(x) = exported.filter(|x| !x.time.enough) {
        fields.push((field::COMPANY_TIME.to_string(), format!("{}|{}", x.time.bound, x.time.say_short())));
    }
}

pub(super) fn stays_live(old: Option<&eravon_store::record::Record>) -> bool {
    old.is_some_and(|r| r.field(field::DRAFT) == Some("false"))
}


pub(super) fn kept_fields() -> &'static [&'static str] {
    &[field::LINK, field::LINK_EXPIRY, field::COMPANY, field::COMPANY_DIGESTS, field::COMPANY_ADDRESS, field::COMPANY_TIME, field::COMPANY_REFUSED]
}

pub(super) fn version_company(c: &Ctx<'_>, bytes: &[u8], co: Result<Option<crate::company::Company>, (String, String)>) -> Result<Option<crate::company::Company>, (String, String)> {
    let t = eravon_terms::doc::terms(bytes).map_err(|f| (f.token.name().to_string(), "无法读取条款".to_string()))?;
    if t.seller_key.eq_ignore_ascii_case(c.me) {
        return Ok(None);
    }
    match co? {
        Some(x) if x.address.eq_ignore_ascii_case(&t.seller_key) => Ok(Some(x)),
        _ => Err(("E_GOODS_SELLER_KEY".into(), format!("这一版条款的卖家是 {},当前身份不是它、公司模式也没开着那一家:补签不成", t.seller_key))),
    }
}

pub(super) fn sigs_of(c: &Ctx<'_>, company: Option<&crate::company::Company>, bytes: &[u8]) -> Result<Vec<String>, (String, String)> {
    match company {
        Some(_) => crate::company::unsigned(c.signer, bytes),
        None => {
            key_stands(c, false)?;
            crate::sign::sign_all(c.signer, bytes)
        }
    }
}

pub(super) fn key_stands(c: &Ctx<'_>, strict: bool) -> Result<(), (String, String)> {
    let read = c.route.clone().and_then(|(t, table)| eravon_standard::chain::current(&t, &table, c.me).map_err(|e| (e.name(), e.detail())));
    match read {
        Ok(r) if r.value.eq_ignore_ascii_case(c.me) => Ok(()),
        Ok(r) => Err((E_GOODS_KEY_HANDED_ON.into(), format!("这把钥已把记录交给 {}:交出之后签的要约、登的清单谁也付不进", r.value))),
        Err(e) if strict => Err(e),
        Err(_) => Ok(()),
    }
}

pub(super) fn presign_retry(pending: &mut Vec<String>, state: &mut Option<(String, String)>, w: (String, String)) {
    if !pending.iter().any(|p| p == PRESIGN) {
        pending.push(PRESIGN.into());
    }
    *state = Some(w);
}

pub(super) fn keep_pending(c: &Ctx<'_>, id: &str, why: &[String], state: &str) -> Result<(), Fault> {
    keep_pending_with(c, id, why, state, &[])
}

pub(super) fn keep_pending_with(c: &Ctx<'_>, id: &str, why: &[String], state: &str, extra: &[(String, String)]) -> Result<(), Fault> {
    let s = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let owner = super::view::owner_in(&s, c.data, c.me, id)?;
    let rec = s.get(&owner, Box_::Products, id)?;
    let mut fields: Vec<(String, String)> = rec
        .fields
        .iter()
        .filter(|(k, _)| k != field::PENDING && k != field::LINK_STATE && !extra.iter().any(|(e, _)| e == k))
        .cloned()
        .collect();
    fields.push((field::PENDING.to_string(), why.join(",")));
    fields.push((field::LINK_STATE.to_string(), state.to_string()));
    fields.extend(extra.iter().cloned());
    if same_fields(&rec.fields, &fields) {
        return Ok(());
    }
    s.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    Ok(())
}

fn same_fields(a: &[(String, String)], b: &[(String, String)]) -> bool {
    let sorted = |x: &[(String, String)]| {
        let mut v = x.to_vec();
        v.sort();
        v
    };
    a.len() == b.len() && sorted(a) == sorted(b)
}

pub fn sweep(c: &Ctx<'_>) -> Result<Vec<(String, Vec<String>, bool)>, Fault> {
    sweep_told(c).map(|(rows, _)| rows)
}

pub fn sweep_by_hand(c: &Ctx<'_>, ids: &[&str]) -> Result<Vec<Swept>, Fault> {
    crate::round::one(|| sweep_each(c, sweep_read(c)?.0.as_ref(), ids))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swept {
    pub id: String,
    pub why: Vec<String>,
    pub got: Result<(), (String, String)>,
}

impl Saved {
    pub fn unsigned(&self) -> Option<(String, String)> {
        if !self.draft && self.pending.iter().all(|p| p == POST) {
            return None;
        }
        let (name, detail) = self.link_state.clone().unwrap_or_else(|| (PRESIGN.into(), String::new()));
        let mut why: Vec<String> = self.verdict.missing.iter().filter(|m| m.name == name).map(|m| m.detail.clone()).collect();
        if name == super::judge::E_GOODS_NO_CANDIDATE {
            why.extend(self.resolved.excluded.iter().map(crate::resolve::Excluded::text));
        }
        Some((name, if why.is_empty() { detail } else { why.join("; ") }))
    }
}

pub fn sweep_told(c: &Ctx<'_>) -> Result<(Vec<(String, Vec<String>, bool)>, Option<Fault>), Fault> {
    crate::round::one(|| {
        let (read, unread) = sweep_read(c)?;
        Ok((sweep_with(c, read.as_ref())?, unread))
    })
}

fn pieces_on_ctx(c: &Ctx<'_>) -> Result<Vec<Row>, Fault> {
    Ok(list(c.data, c.me, "")?.into_iter().filter(|r| super::view::row_on_sale(r) && r.chain == c.chain).collect())
}

fn reason_words(bytes: &[u8], triggers: &[crate::resign::Reason], read: Option<&crate::resign::Read>) -> Vec<String> {
    let mut out = Vec::new();
    for t in triggers {
        match t {
            crate::resign::Reason::Candidate => out.extend(crate::resign::moved_cands(bytes, read).into_iter().map(|a| format!("{}:{a}", t.word()))),
            other => out.push(other.word().to_string()),
        }
    }
    out
}

pub fn sweep_read(c: &Ctx<'_>) -> Result<(Option<crate::resign::Read>, Option<Fault>), Fault> {
    let rows = pieces_on_ctx(c)?;
    let table = eravon_cands::table::list(c.data, c.me);
    let mut asked: Vec<String> = table.as_ref().map(|t| t.iter().map(|r| r.address.clone()).collect()).unwrap_or_default();
    let mut docs: Vec<Vec<u8>> = Vec::new();
    let mut stood: Vec<Vec<u8>> = Vec::new();
    let mut heads: Vec<(String, String)> = Vec::new();
    for r in &rows {
        let s = eravon_vault::store::open_read(c.data)?;
        let owner = super::view::owner_in(&s, c.data, c.me, &r.id)?;
        let Ok(rec) = s.get(&owner, Box_::Products, &r.id) else { continue };
        let Some(tid) = rec.field(field::TERMS_ID).map(str::to_string) else { continue };
        if let Ok(bytes) = s.part(&owner, Box_::Products, &tid, PART_TERMS) {
            asked.extend(crate::resign::named(&bytes));
            let up = last_up(&s, &owner, &rec)?.unwrap_or_else(|| Up { tid, terms: bytes.clone() });
            docs.push(bytes);
            heads.push((r.id.clone(), up.tid));
            stood.push(up.terms);
        }
    }
    if rows.is_empty() {
        return Ok((None, None));
    }
    let down = taken_down(c, &stood).into_iter().zip(heads).filter(|(gone, _)| *gone).map(|(_, head)| head).collect::<Vec<_>>();
    let only = |down| Some(crate::resign::Read::default().seen_down(down));
    let chain = match table {
        Ok(_) => eravon_cands::wire::Wire::on(&c.route, c.registries, c.now).and_then(|w| crate::round::logs_of(&w, &asked).map(|l| (w, l))),
        Err(_) => return Ok((only(down), None)),
    };
    Ok(match chain {
        Ok((w, l)) => (Some(crate::resign::Read::of(&w, &l, &docs.iter().map(Vec::as_slice).collect::<Vec<_>>()).seen_down(down)), None),
        Err(a) => (only(down), Some(Fault::Chain { name: a.name().to_string(), detail: a.detail() })),
    })
}

fn taken_down(c: &Ctx<'_>, docs: &[Vec<u8>]) -> Vec<bool> {
    let ask = |bytes: &Vec<u8>| -> Option<eravon_standard::multi::Ask> {
        let t = eravon_terms::doc::terms(bytes).ok()?;
        let seller = eravon_standard::order::addr_of("卖家钥", &t.seller_key).ok()?;
        Some(eravon_standard::multi::Ask { data: eravon_standard::call::revoked(&seller, &t.terms_hash).ok()?, to: t.logic })
    };
    let asks: Option<Vec<_>> = docs.iter().map(ask).collect();
    let (Some(asks), Ok((t, table))) = (asks, c.route.clone()) else { return vec![false; docs.len()] };
    match eravon_standard::multi::read(&t, &table, &asks, eravon_chain::seam::TAG_LATEST) {
        Ok(Some(r)) => r.value.iter().map(|b| b.as_deref().and_then(eravon_standard::multi::word).is_some_and(|w| w != [0; 32])).collect(),
        Ok(None) => docs.iter().map(|b| eravon_terms::doc::terms(b).is_ok_and(|t| revoked_said(c, &t).is_ok_and(|r| r.value))).collect(),
        Err(_) => vec![false; docs.len()],
    }
}

fn revoked_said(c: &Ctx<'_>, t: &eravon_terms::doc::Terms) -> Result<eravon_standard::chain::Read<bool>, Fault> {
    let (tr, table) = c.route.clone().map_err(chain_fault)?;
    eravon_standard::chain::revoked(&tr, &table, &t.logic, &t.seller_key, &t.terms_hash).map_err(|f| Fault::Chain { name: f.name(), detail: f.detail() })
}

fn stands_on_chain(c: &Ctx<'_>, id: &str, bytes: &[u8]) -> Result<bool, Fault> {
    let t = eravon_terms::doc::terms(bytes).map_err(|f| Fault::Form(format!("{id}:{}", f.token.name())))?;
    let r = revoked_said(c, &t)?;
    if r.value {
        return Ok(false);
    }
    let (_, table) = c.route.clone().map_err(chain_fault)?;
    r.to_act_on(&table, &format!("{id} 没有下架")).map_err(|f| Fault::Chain { name: f.name(), detail: f.detail() })?;
    Ok(true)
}

struct Up {
    tid: String,
    terms: Vec<u8>,
}

fn last_up(s: &eravon_vault::store::Store, owner: &str, rec: &eravon_store::record::Record) -> Result<Option<Up>, Fault> {
    for v in (1..=super::relist::version_in(rec)).rev() {
        let Some(listing) = there(s.get(owner, Box_::Products, &super::listing_id(&rec.id, v)))? else { continue };
        if listing.field(field::POSTED_TX).is_none() || listing.field(field::POSTED_HASH).is_none() {
            continue;
        }
        let tid = format!("terms-{}-v{v}", rec.id);
        let Some(row) = there(s.get(owner, Box_::Products, &tid))? else { continue };
        if row.field(field::REVOKED).is_some() {
            return Ok(None);
        }
        let Some(terms) = there(s.part(owner, Box_::Products, &tid, PART_TERMS))? else { continue };
        return Ok(Some(Up { tid, terms }));
    }
    Ok(None)
}

fn there<T>(r: Result<T, eravon_store::fault::Fault>) -> Result<Option<T>, Fault> {
    match r {
        Ok(x) => Ok(Some(x)),
        Err(eravon_store::fault::Fault::Missing(_)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn found_down(c: &Ctx<'_>, id: &str, tid: &str) -> Result<(), Fault> {
    version_revoked(c.data, c.me, c.writer, c.now, tid, "chain")?;
    for v in super::relist::payable(c.data, c.me, id, c.now)?.into_iter().filter(|v| v.tid != tid && v.posted.is_some()) {
        if eravon_terms::doc::terms(&v.terms).is_ok_and(|t| revoked_said(c, &t).is_ok_and(|r| r.value)) {
            version_revoked(c.data, c.me, c.writer, c.now, &v.tid, "chain")?;
        }
    }
    revoked_recorded(c.data, c.me, c.writer, c.now, id, "chain")
}

pub fn noted_down(c: &Ctx<'_>, id: &str) -> Result<bool, Fault> {
    let s = eravon_vault::store::open_read(c.data)?;
    let owner = super::view::owner_in(&s, c.data, c.me, id)?;
    let rec = s.get(&owner, Box_::Products, id)?;
    let up = last_up(&s, &owner, &rec)?;
    drop(s);
    let Some(up) = up else { return Ok(false) };
    if stands_on_chain(c, id, &up.terms)? {
        return Ok(false);
    }
    found_down(c, id, &up.tid)?;
    Ok(true)
}

pub fn sweep_with(c: &Ctx<'_>, read: Option<&crate::resign::Read>) -> Result<Vec<(String, Vec<String>, bool)>, Fault> {
    crate::round::one(|| sweep_each(c, read, &[])).map(|rows| rows.into_iter().map(|r| (r.id, r.why, r.got.is_ok())).collect())
}

fn sweep_each(c: &Ctx<'_>, read: Option<&crate::resign::Read>, by_hand: &[&str]) -> Result<Vec<Swept>, Fault> {
    let rows = pieces_on_ctx(c)?;
    let mut out = Vec::new();
    for r in &rows {
        let Some(_turn) = super::turn::Turn::free(c.data, &r.id) else { continue };
        let s = eravon_vault::store::open_read(c.data)?;
        let owner = super::view::owner_in(&s, c.data, c.me, &r.id)?;
        let rec = s.get(&owner, Box_::Products, &r.id)?;
        if super::relist::version_in(&rec) != r.version {
            continue;
        }
        let Some(tid) = rec.field(field::TERMS_ID).map(str::to_string) else { continue };
        let bytes = match s.part(&owner, Box_::Products, &tid, PART_TERMS) {
            Ok(b) => b,
            Err(e) => {
                out.push(Swept { id: r.id.clone(), why: r.pending.clone(), got: Err(Fault::from(e).said()) });
                continue;
            }
        };
        let up = last_up(&s, &owner, &rec)?.unwrap_or_else(|| Up { tid, terms: bytes.clone() });
        if read.is_some_and(|x| x.is_down(&r.id, &up.tid)) {
            drop(s);
            found_down(c, &r.id, &up.tid)?;
            continue;
        }
        let due = crate::resign::due_with(c.data, c.me, &bytes, c.now, read);
        let triggers: Vec<String> = due.iter().map(|x| x.word().to_string()).collect();
        let words = reason_words(&bytes, &due, read);
        let mut why: Vec<String> = rec.field(field::PENDING).unwrap_or_default().split(',').filter(|p| !p.is_empty() && *p != POST).map(str::to_string).collect();
        for t in &triggers {
            if !why.contains(t) {
                why.push(t.clone());
            }
        }
        if why.is_empty() {
            if read.is_some_and(|x| x.knows(&bytes)) {
                super::relist::keep_fault(c, &r.id, None)?;
            }
            continue;
        }
        if !words.is_empty() {
            super::relist::keep_reasons(c, &r.id, &words)?;
        }
        let held = match super::view::SendFault::of(&rec).filter(|_| r.take_down_failed() && !by_hand.contains(&r.id.as_str())) {
            Some(f) => Some((f.name, f.detail)),
            None if why.iter().all(|w| w == super::FEES_DUE) => Some((super::E_GOODS_FEES_CHANGED.to_string(), String::new())),
            None => (!c.signer.is_open()).then(crate::sign::locked),
        };
        if let Some(w) = held {
            out.push(Swept { id: r.id.clone(), why, got: Err(w) });
            continue;
        }
        let on_sale = stands_on_chain(c, &r.id, &up.terms);
        if on_sale == Ok(false) {
            drop(s);
            found_down(c, &r.id, &up.tid)?;
            continue;
        }
        let one = (|| -> Result<Option<(String, String)>, Fault> {
            on_sale?;
            let mut d = load(c.data, c.me, &r.id)?;
            if let Ok(t) = eravon_terms::doc::terms(&bytes) {
                d.open_window = Some(t.open_window);
                d.buyer_may_open = Some(t.buyer_may_open);
            }
            if why.iter().any(|w| crate::resign::Reason::of(w).is_some()) {
                Ok(save_with(c, Some(&r.id), &d, &why, true, true, None)?.unsigned())
            } else {
                presign_now(c, &r.id, r.version, &d, &bytes, &rec)
            }
        })();
        let got = match one {
            Ok(unsigned) => {
                if unsigned.as_ref().is_none_or(|(name, _)| name == super::E_GOODS_FEES_CHANGED) {
                    super::relist::keep_fault(c, &r.id, None)?;
                }
                unsigned.map_or(Ok(()), Err)
            }
            Err(e) => {
                super::relist::keep_fault(c, &r.id, Some(&e.said()))?;
                Err(e.said())
            }
        };
        out.push(Swept { id: r.id.clone(), why, got });
    }
    Ok(out)
}

pub fn note_payout(data: &str, writer: &str, me: &str, now: u64) -> Result<usize, Fault> {
    note_due(data, writer, me, now, crate::resign::Reason::Payout)
}

pub fn note_fund(data: &str, writer: &str, me: &str, now: u64) -> Result<usize, Fault> {
    note_due(data, writer, me, now, crate::resign::Reason::Fund)
}

fn note_due(data: &str, writer: &str, me: &str, now: u64, reason: crate::resign::Reason) -> Result<usize, Fault> {
    let mut n = 0;
    for r in list(data, me, "")?.into_iter().filter(super::view::row_on_sale) {
        let s = eravon_vault::store::open_read(data)?;
        let owner = super::view::owner_in(&s, data, me, &r.id)?;
        let rec = s.get(&owner, Box_::Products, &r.id)?;
        let Some(tid) = rec.field(field::TERMS_ID) else { continue };
        let Ok(bytes) = s.part(&owner, Box_::Products, tid, PART_TERMS) else { continue };
        if !crate::resign::due(data, me, &bytes, now, None).contains(&reason) {
            continue;
        }
        n += 1;
        if r.pending.iter().any(|p| p == reason.word()) {
            continue;
        }
        let mut why = r.pending.clone();
        why.push(reason.word().into());
        let w = eravon_vault::store::open_write(data, writer, now)?;
        let mut fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| k != field::PENDING).cloned().collect();
        fields.push((field::PENDING.to_string(), why.join(",")));
        w.put(&owner, Kind::Product, &r.id, &fields, &[], now)?;
    }
    Ok(n)
}

pub(super) fn presign_now(c: &Ctx<'_>, id: &str, version: u64, d: &Draft, bytes: &[u8], rec: &eravon_store::record::Record) -> Result<Option<(String, String)>, Fault> {
    let co = crate::company::of(c.data, c.me, &c.route, c.registries, c.now);
    let (_, resolved, _, decimals) = judge_with(c, d, Some(id), version, &co, chain_for(c, Some(id))?);
    let company = version_company(c, bytes, co);
    let made = company.clone().and_then(|company| {
        let sigs = sigs_of(c, company.as_ref(), bytes)?;
        let m = crate::link::make(bytes, &sigs, &resolved)?;
        let x = company.as_ref().map(|co| crate::company::export(co, &c.route, bytes, &m.listing, c.now, &quotes_of(&resolved)));
        Ok((sigs, m, company, x))
    });
    let s = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let owner = super::view::owner_in(&s, c.data, c.me, id)?;
    let mut fields: Vec<(String, String)> =
        rec.fields.iter().filter(|(k, _)| ![field::PENDING, field::LINK_STATE, field::LINK, field::LINK_EXPIRY].contains(&k.as_str())).cloned().collect();
    let unsigned = match made {
        Ok((sigs, m, company, x)) => {
            if company.is_none() {
                let rows: Vec<(String, String)> = sigs.iter().enumerate().map(|(i, sig)| (format!("c{i}"), sig.clone())).collect();
                s.put(&owner, Kind::OfferSignature, &format!("sig-{id}-v{version}"), &rows, &[], c.now)?;
            }
            let mut refused = None;
            let exported = match x {
                Some(Ok(x)) => Some(x),
                Some(Err((n, d))) => {
                    refused = Some(format!("{n}|{d}"));
                    None
                }
                None => None,
            };
            put_listing(&s, c, &owner, id, version, &m, decimals, exported.as_ref())?;
            if !fields.iter().any(|(k, _)| k == field::LINK_STATE) {
                fields.push((field::LINK_STATE.to_string(), crate::link::E_GOODS_LINK_UNPOSTED.into()));
            }
            fields.push((field::PENDING.to_string(), POST.into()));
            if let Some(co) = &company {
                fields.retain(|(k, _)| ![field::COMPANY, field::COMPANY_DIGESTS, field::COMPANY_ADDRESS, field::COMPANY_TIME, field::COMPANY_REFUSED].contains(&k.as_str()));
                company_marks(&mut fields, exported.as_ref(), co);
                if let Some(r) = refused {
                    fields.push((field::COMPANY_REFUSED.to_string(), r));
                }
            }
            None
        }
        Err((n, detail)) => {
            for k in [field::LINK, field::LINK_EXPIRY] {
                if let Some(v) = rec.field(k) {
                    fields.push((k.to_string(), v.to_string()));
                }
            }
            fields.push((field::LINK_STATE.to_string(), n.clone()));
            fields.push((field::PENDING.to_string(), PRESIGN.into()));
            Some((n, detail))
        }
    };
    s.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    Ok(unsigned)
}

pub fn set_listed(c: &Ctx<'_>, id: &str, on: bool) -> Result<(), Fault> {
    let s = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let owner = super::view::owner_in(&s, c.data, c.me, id)?;
    let r = s.get(&owner, Box_::Products, id)?;
    if on && r.field(field::REVOKED).is_some() {
        return Err(Fault::Revoked(id.to_string()));
    }
    let mut fields: Vec<(String, String)> = r.fields.iter().filter(|(k, _)| k != field::LISTED).cloned().collect();
    fields.push((field::LISTED.to_string(), listed_word(on).to_string()));
    s.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    Ok(())
}

pub(super) fn listed_word(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}


pub fn delete(c: &Ctx<'_>, id: &str) -> Result<(), Fault> {
    let s = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let owner = super::view::owner_in(&s, c.data, c.me, id)?;
    let r = s.get(&owner, Box_::Products, id)?;
    if r.field(field::DRAFT) == Some("false") {
        return Err(Fault::NotDraft(id.to_string()));
    }
    s.delete(&owner, Kind::Product, id)?;
    Ok(())
}


#[cfg(test)]
mod post_gate_tests {
    use super::*;
    use crate::resolve::{fees_text, Fee};
    use eravon_terms::u256::U256;

    fn fee(quote: &str, amount: u64) -> Fee {
        Fee { candidate: format!("0x{}", "a1".repeat(20)), quote: quote.into(), token: format!("0x{}", "c2".repeat(20)), decimals: Some(18), amount: U256::from_u64(amount), priced: Err(("E_A1_PRECHECK".into(), String::new())) }
    }

    fn rec(signed: Option<&[Fee]>, shown: Option<&[Fee]>) -> eravon_store::record::Record {
        let mut fields = Vec::new();
        if let Some(s) = shown {
            fields.push((field::FEES_SHOWN.to_string(), fees_text(s)));
        }
        if let Some(s) = signed {
            fields.push((field::FEES_SIGNED.to_string(), fees_text(s)));
        }
        eravon_store::record::Record { id: "p1".into(), kind: Kind::Product, created: 1, updated: 1, writer: "t".into(), fields, parts: Vec::new() }
    }

    #[test]
    fn a_version_is_sent_only_by_the_key_its_terms_name() {
        let former = "0x1111111111111111111111111111111111111111";
        let company = "0x2222222222222222222222222222222222222222";
        let keys = ["0x3333333333333333333333333333333333333333".to_string(), former.to_string()];
        assert_eq!(company_proposes(&keys, "p1", &former.to_ascii_uppercase().replacen("0X", "0x", 1)), Ok(()));
        assert_eq!(company_proposes(&keys, "p1", &keys[0]), Ok(()));
        let e = company_proposes(&keys, "p1", company).expect_err("公司版");
        assert_eq!(e.name(), E_GOODS_COMPANY_PROPOSES);
    }

    #[test]
    fn a_take_down_is_recorded_where_the_item_is_kept() {
        const NOW: u64 = 1_790_000_000;
        let data = eravon_vault::testing::fresh();
        let mut v = eravon_vault::vault::create("48261537", eravon_store::vault::Seat::Seller, "主钥", Some("test test test test test test test test test test test junk"), NOW).expect("建得出库");
        v.write(&data).expect("落得下盘");
        let mut session = eravon_vault::session::Session::locked(&data);
        session.unlock("48261537").expect("开得了");
        let me = eravon_vault::accounts::who(&data, eravon_store::vault::Seat::Seller).expect("首枚钥").to_ascii_lowercase();
        let s = eravon_vault::store::open_write(&data, "goods-test", NOW).expect("可写");
        s.init(&eravon_store::settings::Global::default()).expect("铺得下");
        s.init_identity(&me, NOW).expect("登记身份");
        s.put(&me, Kind::Product, "p1", &[(field::LISTED.to_string(), "true".into()), (field::DRAFT.to_string(), "false".into())], &[], NOW).expect("落档");
        drop(s);
        revoked_recorded(&data, &me, "goods-test", NOW + 1, "p1", "0xabc").expect("记下");
        let r = eravon_vault::store::open_read(&data).expect("可读").get(&me, Box_::Products, "p1").expect("那一件");
        assert_eq!((r.field(field::LISTED), r.field(field::REVOKED)), (Some("false"), Some("0xabc")));
    }

    #[test]
    fn an_item_is_read_on_its_own_chain_and_a_record_from_before_reads_three_ways() {
        const NOW: u64 = 1_790_000_000;
        let data = eravon_vault::testing::fresh();
        let mut v = eravon_vault::vault::create("48261537", eravon_store::vault::Seat::Seller, "主钥", Some("test test test test test test test test test test test junk"), NOW).expect("建得出库");
        v.write(&data).expect("落得下盘");
        let mut session = eravon_vault::session::Session::locked(&data);
        session.unlock("48261537").expect("开得了");
        let me = eravon_vault::accounts::who(&data, eravon_store::vault::Seat::Seller).expect("首枚钥").to_ascii_lowercase();
        let s = eravon_vault::store::open_write(&data, "goods-test", NOW).expect("可写");
        s.init(&eravon_store::settings::Global::default()).expect("铺得下");
        s.init_identity(&me, NOW).expect("登记身份");
        let blank = Draft::default().seal();
        let draft = |id: &str, f: &[(&str, &str)]| s.put(&me, Kind::Product, id, &f.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>(), &[(PART_DRAFT.to_string(), blank.clone())], NOW).expect("落档");
        draft("p-sepolia", &[(field::DRAFT, "false"), (field::VERSION, "1"), (field::CHAIN, "11155111")]);
        draft("p-listed", &[(field::DRAFT, "false"), (field::VERSION, "1")]);
        s.put(&me, Kind::Payload, &listing_id("p-listed", 1), &[], &[(PART_LISTING.to_string(), br#"{"chainId":1,"v":"eravon.listing/1"}"#.to_vec())], NOW).expect("清单");
        draft("p-old", &[(field::DRAFT, "true")]);
        drop(s);
        let r = eravon_vault::store::open_read(&data).expect("可读");
        let of = |id: &str| super::super::view::chain_of(&r, &me, &r.get(&me, Box_::Products, id).expect("那一件"));
        assert_eq!((of("p-sepolia"), of("p-listed"), of("p-old")), (Some(11_155_111), Some(1), None), "有格、无格已发布、无格草稿");
        drop(r);
        let rows = list(&data, &me, "").expect("列得出");
        let chain_of_row = |id: &str| rows.iter().find(|r| r.id == id).map(|r| (r.chain, r.group.clone()));
        assert_eq!(chain_of_row("p-sepolia"), Some((11_155_111, "p-sepolia".to_string())), "every chain is listed and an item without a group cell is its own group");
        assert_eq!(chain_of_row("p-old"), Some((1, "p-old".to_string())), "a draft that never named its chain reads as the home's first chain");
        let k = crate::sign::Signer::locked();
        let c = Ctx { data: &data, writer: "goods-test", now: NOW + 1, me: &me, registries: &[], signer: &k, route: Err(("E_TEST".into(), "no route".into())), chain: 11_155_111, mark: None };
        set_listed(&c, "p-sepolia", false).expect("an item on another chain than the home's first is still the seller's to take off");
        assert!(super::super::view::view(&data, &me, "p-sepolia", NOW).is_ok());
        let mut d = Draft::default();
        d.name = "旧草稿".into();
        save(&c, Some("p-old"), &d).expect("存得下");
        let r = eravon_vault::store::open_read(&data).expect("可读");
        assert_eq!(super::super::view::chain_of(&r, &me, &r.get(&me, Box_::Products, "p-old").expect("那一件")), Some(11_155_111), "the chain the caller stood the action on is written");
    }

    #[test]
    fn a_post_of_a_former_keys_version_is_refused_as_handed_on() {
        let (me, former, company) = ("0x3333333333333333333333333333333333333333", "0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222");
        let archive = [me.to_string(), former.to_string()];
        let unread = || -> Result<bool, (String, String)> { panic!("no chain read for a version this key signed") };
        let e = handed_on(&archive, me, "p1", &former.to_ascii_uppercase().replacen("0X", "0x", 1), || Ok(false)).expect_err("前任钥签的版本,那条链上已交出");
        assert_eq!(e.name(), E_GOODS_KEY_HANDED_ON);
        assert!(!e.detail().starts_with("E_GOODS"), "第一层话不带拒名:{}", e.detail());
        assert_eq!(handed_on(&archive, me, "p1", former, || Ok(true)), Ok(()), "on a chain where the rotation has not reached yet, the former key still stands there and its version posts");
        assert!(matches!(handed_on(&archive, me, "p1", former, || Err(("E_V_DOWN".into(), "读不到".into()))), Err(Fault::Chain { .. })), "unread is said, not taken as handed on");
        assert_eq!(handed_on(&archive, me, "p1", me, unread), Ok(()));
        assert_eq!(handed_on(&archive, me, "p1", company, unread), Ok(()), "公司版交给 company_proposes");
    }

    #[test]
    fn what_a_seller_publishes_again_after_taking_it_down_is_on_sale_and_what_is_signed_behind_them_is_not() {
        let down = eravon_store::record::Record { fields: vec![(field::LISTED.to_string(), "false".into())], ..rec(None, None) };
        assert_eq!(listed_after(true, Some(&down), None), "true", "victim: a seller whose product sells on the chain while this machine says it is taken down, and never updates it again");
        assert_eq!(listed_after(false, Some(&down), None), "false", "taken off here, a version signed behind the seller does not put it back");
        assert_eq!((listed_after(false, None, Some("false".into())), listed_after(false, None, None)), ("false".into(), "true".into()));
    }

    fn quoted(auto_accept: bool, ruling_window: u64, fee_bps: u64) -> String {
        let (zero, n) = (format!("{:064x}", 0), |n: u64| format!("{n:064x}"));
        let words = [format!("{:0>64}", "c2".repeat(20)), n(100), zero.clone(), zero.clone(), zero.clone(), n(0), n(5), n(fee_bps), n(0), n(0), n(0), n(ruling_window), n(86_400), n(0), n(u64::from(auto_accept))];
        format!("0x{}", words.concat())
    }

    #[test]
    fn a_judge_who_changes_only_how_orders_are_taken_stops_no_product_and_one_who_changes_a_fee_does() {
        let shown = [fee(&quoted(false, 1_209_600, 500), 1200)];
        for (what, auto, ruling) in [("takes orders by itself", true, 1_209_600), ("has longer to rule", false, 2_419_200)] {
            let now = [fee(&quoted(auto, ruling, 500), 1200)];
            assert!(resign_seen(&now, Some(&shown)), "victim: a seller whose products all stop for new fees that are the old ones, because the judge now {what}");
            assert_eq!(posted_seen(&rec(Some(&now), Some(&shown)), "p1", 2), Ok(()), "signed again, it goes on the board too");
            assert!(seen_check(&now, &shown).is_err(), "a person publishing by hand is still shown the whole quote first");
        }
        let dearer = [fee(&quoted(false, 1_209_600, 600), 1200)];
        assert!(!resign_seen(&dearer, Some(&shown)) && posted_seen(&rec(Some(&dearer), Some(&shown)), "p1", 2).is_err(), "victim: a seller signing a fee never seen");
    }

    #[test]
    fn a_version_posts_only_with_the_fees_it_showed() {
        let shown = [fee("0xq1", 1200)];
        assert_eq!(posted_seen(&rec(Some(&shown), Some(&shown)), "p1", 2), Ok(()));
        for (signed, seen) in [
            (Some(vec![fee("0xq2", 1200)]), Some(shown.to_vec())),
            (Some(vec![fee("0xq1", 1300)]), Some(shown.to_vec())),
            (None, Some(shown.to_vec())),
            (Some(shown.to_vec()), None),
            (Some(Vec::new()), Some(Vec::new())),
        ] {
            let e = posted_seen(&rec(signed.as_deref(), seen.as_deref()), "p1", 2).expect_err("该拒");
            assert_eq!(e.name(), E_GOODS_FEES_UNSEEN);
            assert!(e.detail().contains("金额") || signed.as_ref().is_none_or(|v| v.is_empty()), "拒时说出签进去的费用:{}", e.detail());
        }
    }
}

#[cfg(test)]
mod cell_tests {
    #[test]
    fn no_single_item_read_or_write_names_the_current_keys_cell() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for f in ["src/goods/save.rs", "src/goods/view.rs", "src/series.rs"] {
            let text = std::fs::read_to_string(root.join(f)).expect("读得到源");
            let code = text.split("\n#[cfg(test)]").next().unwrap_or(&text);
            for pat in ["get(c.me,", "put(c.me,", "part(c.me,", "delete(c.me,", "list(c.me,"] {
                assert!(!code.contains(pat), "{f} 直问现行钥那一格:{pat}");
            }
        }
    }
}

#[cfg(test)]
mod again_tests {
    use super::super::relist::Landed;
    use super::*;

    #[test]
    fn a_product_that_went_out_and_was_not_read_back_says_so_with_its_transaction() {
        let split = Fault::Chain { name: "E_CHAIN_DISAGREE".into(), detail: "eth_getTransactionReceipt".into() };
        for seen in [Err(split), Ok(Landed::Waiting)] {
            let (name, detail) = read_back("0xabc", seen).expect_err("not read back").said();
            assert_eq!(name, "E_V_UNCONFIRMED", "victim: a seller told the product was not posted, who posts it again and pays twice");
            assert!(detail.contains("0xabc"), "{detail}");
        }
        assert_eq!((read_back("0xabc", Ok(Landed::Seen)), read_back("0xabc", Ok(Landed::Void))), (Ok(true), Ok(false)));
    }

    fn sold(expiry: u64, more: &[(&str, &str)]) -> (String, String, eravon_vault::session::Session) {
        const NOW: u64 = 1_790_000_000;
        let data = eravon_vault::testing::fresh();
        let mut v = eravon_vault::vault::create("48261537", eravon_store::vault::Seat::Seller, "k", Some("test test test test test test test test test test test junk"), NOW).expect("a vault");
        v.write(&data).expect("on disk");
        let mut session = eravon_vault::session::Session::locked(&data);
        session.unlock("48261537").expect("opened");
        let me = eravon_vault::accounts::who(&data, eravon_store::vault::Seat::Seller).expect("a key").to_ascii_lowercase();
        let s = eravon_vault::store::open_write(&data, "goods-test", NOW).expect("writable");
        s.init(&eravon_store::settings::Global::default()).expect("laid out");
        s.init_identity(&me, NOW).expect("an identity");
        let terms = crate::next::tests::sample().replace("\"expiry\":1800000000", &format!("\"expiry\":{expiry}"));
        s.put(&me, Kind::TermsDocument, "terms-p1-v7", &[(field::TERMS_HASH.into(), "0x01".into())], &[(PART_TERMS.to_string(), terms.into_bytes())], NOW).expect("terms");
        let mut fields: Vec<(String, String)> = [(field::DRAFT, "false"), (field::VERSION, "7"), (field::TERMS_ID, "terms-p1-v7"), (field::PENDING, POST), (field::EDITING, "draft")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        fields.extend(more.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        s.put(&me, Kind::Product, "p1", &fields, &[(PART_DRAFT.to_string(), Draft::default().seal())], NOW).expect("a product");
        (data, me, session)
    }

    #[test]
    fn a_version_that_already_went_out_is_read_back_and_not_signed_again() {
        const NOW: u64 = 1_790_000_100;
        let fault = super::super::view::SendFault { kind: super::super::view::Sent::Post, name: "E_V_UNCONFIRMED".into(), detail: "0xabc".into() }.text();
        let went: &[(&str, &str)] = &[(field::SENT, "0xabc"), (field::FAULT, fault.as_str())];
        let k = crate::sign::Signer::locked();
        let look = |data: &str, me: &str, made: &str, just: bool| {
            let c = Ctx { data, writer: "goods-test", now: NOW, me, registries: &[], signer: &k, route: Err(("E_TEST".into(), "no route".into())), chain: 1, mark: None };
            standing(&c, "p1", 7, made.as_bytes(), just).expect("read")
        };
        let asked = |data: &str, me: &str, made: &str| look(data, me, made, false);
        let next = crate::next::tests::sample().replace("\"nonce\":7", "\"nonce\":8").replace("\"expiry\":1800000000", "\"expiry\":1800086400");
        let (data, me, _open) = sold(1_800_000_000, went);
        assert!(asked(&data, &me, &next).is_some(), "victim: a seller whose product went out, who publishes again and pays for a second one");
        let r = eravon_vault::store::open_read(&data).expect("readable").get(&me, Box_::Products, "p1").expect("the product");
        assert_eq!((r.field(field::EDITING), r.field(field::SENT), r.field(field::PENDING)), (None, Some("0xabc"), Some(POST)));
        let edited = next.replace("One illustration", "Two illustration");
        assert!(edited != next && asked(&data, &me, &edited).is_none(), "a changed product is a new version");
        let (data, me, _open) = sold(1_800_000_000, &[]);
        assert!(asked(&data, &me, &next).is_none(), "signed and never sent");
        assert!(look(&data, &me, &next, true).is_some(), "signed by another hand while this one waited its turn: that one stands");
        let (data, me, _open) = sold(1_790_000_050, went);
        assert!(asked(&data, &me, &next.replace("1800086400", "1800000000")).is_none(), "a version past its time is signed anew");
    }

    #[test]
    fn a_product_judged_due_on_an_old_reading_is_not_signed_again_when_the_fresh_one_says_the_same() {
        let signed = crate::next::tests::sample();
        let again = signed.replace("\"nonce\":7", "\"nonce\":8").replace("\"expiry\":1800000000", "\"expiry\":1800086400");
        let due = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        let same = |made: &str, why: &[&str]| super::nothing_new(Some(signed.as_bytes()), made.as_bytes(), &due(why));
        assert!(same(&again, &["candidate"]) && same(&again, &["candidate", "fund"]), "victim: a seller whose open window signed the same product over again every round, and whose key change then named a version never posted");
        assert!(same(&again, &["candidate", crate::goods::FEES_DUE]), "victim: a seller whose window signed the same product once more right after its new fees were confirmed by a command, two versions on sale");
        assert!(!same(&again, &["expiry"]) && !same(&again, &["candidate", "expiry"]), "a link about to lapse is signed for its new time");
        assert!(!same(&again, &["candidate", super::PRESIGN]) && !same(&again, &[]), "an offer not signed yet is still owed");
        let moved = again.replace("0xcd447e35b8b6d8fe442e3d437204e52db2221a58008a05a6c4647159c324c985", "0x1d447e35b8b6d8fe442e3d437204e52db2221a58008a05a6c4647159c324c985");
        assert!(moved != again && !same(&moved, &["candidate"]), "a covenant that did move is signed");
        assert!(!super::nothing_new(None, again.as_bytes(), &due(&["candidate"])));
    }
}
