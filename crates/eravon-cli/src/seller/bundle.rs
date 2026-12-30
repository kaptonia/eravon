use eravon_literals::json::Out;

use crate::answer::ok;
use crate::deskops::bundle::{self as db, No};
use crate::deskops::restock;
use crate::fault::{Fault, R};
use crate::home::{self, Ctx};
use crate::shared::{self, Flags};

fn down(n: No) -> Fault {
    let (token, why) = n.said();
    Fault::Down { layer: "S1", token, why }
}

fn strs(v: &[String]) -> Out {
    Out::A(v.iter().map(|x| Out::S(x.clone())).collect())
}

fn nums(v: &[u64]) -> Out {
    Out::A(v.iter().map(|x| Out::N(*x)).collect())
}

fn fate_cells(p: &db::Plan, i: usize) -> Vec<(&'static str, Out)> {
    if !p.board.named {
        return Vec::new();
    }
    let held = p.board.held(i);
    let words = |v: &[&'static str]| Out::A(v.iter().map(|x| Out::S(x.to_string())).collect());
    vec![
        ("act", Out::S(p.board.fate(i).word().into())),
        ("candidatesKept", strs(held.map_or(&[], |x| &x.own))),
        ("changed", words(held.map_or(&[], |x| &x.changed))),
        ("expiry", held.and_then(|x| x.ends).map_or(Out::Null, Out::N)),
        ("offSale", Out::B(held.is_some_and(|x| x.off))),
    ]
}

fn gone_out(g: &restock::Gone) -> Out {
    let pieces = g.pieces.iter().map(|(c, id)| Out::O(vec![("chainId", Out::N(*c)), ("id", Out::S(id.clone()))])).collect();
    Out::O(vec![("act", Out::S(restock::REMOVE.into())), ("keep", Out::B(g.keep)), ("name", Out::S(g.name.clone())), ("pieces", Out::A(pieces))])
}

fn sorted(mut m: Vec<(&'static str, Out)>) -> Out {
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

pub fn preview_rows(p: &db::Plan) -> Vec<(&'static str, Out)> {
    let b = &p.bundle;
    let cands: Vec<Out> = b
        .candidates
        .iter()
        .enumerate()
        .map(|(i, c)| Out::O(vec![("added", Out::B(p.adding.contains(&i))), ("address", Out::S(c.address.clone())), ("kind", Out::S(c.kind.clone())), ("label", Out::S(c.label.clone()))]))
        .collect();
    let products: Vec<Out> = db::order(b)
        .into_iter()
        .map(|i| {
            let d = &b.drafts[i];
            let s = |k: &str| Out::S(d.get(k).and_then(eravon_galeed::Value::as_str).unwrap_or_default().to_string());
            let mut m = vec![("draft", Out::N(i as u64)), ("name", s("name")), ("price", s("price")), ("stage", s("stage")), ("stages", s("stages")), ("t1", s("t1")), ("t2", s("t2"))];
            m.extend(fate_cells(p, i));
            sorted(m)
        })
        .chain(p.board.gone.iter().map(gone_out))
        .collect();
    let files: Vec<Out> = b.files.iter().map(|f| Out::O(vec![("bytes", Out::N(f.bytes)), ("path", Out::S(f.path.clone())), ("sha256", Out::S(f.sha256.clone()))])).collect();
    vec![
        ("candidates", Out::A(cands)),
        ("chains", nums(&p.chains)),
        ("files", Out::A(files)),
        ("fingerprint", Out::S(b.fingerprint.clone())),
        ("from", Out::O(vec![("name", Out::S(b.from.name.clone())), ("url", Out::S(b.from.url.clone()))])),
        ("imported", strs(&p.imported)),
        ("products", Out::A(products)),
        ("skipped", nums(&p.skipped)),
        ("token", Out::S(b.token.clone())),
        ("tokenMissing", nums(&p.token_missing)),
    ]
}

pub(super) fn product_import(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let path = f.need("--file").map_err(|m| Fault::Arg(format!("{m:?}")))?;
    let dry = match f.one("--dry-run") {
        None | Some("false") => false,
        Some("true") => true,
        Some(v) => return Err(Fault::Arg(format!("--dry-run 只收 true 或 false,给的是 {v:?}"))),
    };
    if std::fs::metadata(&path).is_ok_and(|m| !eravon_goods::bundle::fits(m.len())) {
        return Err(Fault::Down { layer: "S1", token: eravon_goods::bundle::E_BUNDLE_TOO_LARGE.into(), why: format!("{path} is over {} bytes", eravon_goods::bundle::BUNDLE_MAX) });
    }
    let bytes = home::read_bounded(&path)?;
    let b = db::read(&bytes).map_err(down)?;
    let mut p = db::plan(&c.data, &who, b, c.now).map_err(down)?;
    p.board.keep(&f.many("--keep")).map_err(|id| Fault::Arg(format!("--keep {id}: not a product this bundle takes down")))?;
    p.board.relist(&f.many("--relist")).map_err(|id| Fault::Arg(format!("--relist {id}: not a product taken down by hand that this bundle leaves as it is")))?;
    let reimport = match f.one("--reimport") {
        None | Some("false") => false,
        Some("true") => true,
        Some(v) => return Err(Fault::Arg(format!("--reimport 只收 true 或 false,给的是 {v:?}"))),
    };
    let mut rows = preview_rows(&p);
    if !dry {
        db::again_gate(&p, reimport).map_err(down)?;
    }
    if dry {
        rows.push(("dryRun", Out::B(true)));
        rows.sort_by(|a, b| a.0.cmp(b.0));
        return Ok(ok(rows));
    }
    let session = c.session(f.one("--passcode"))?;
    let signer = eravon_goods::sign::Signer::of(Some(&session), &who);
    let registries = f.many("--registry");
    let make = |chain: u64| super::goods::goods_ctx_on(c, f, &who, &signer, &registries, chain);
    let route = shared::route_on(f, c, Some(&who), p.chains[0]);
    let got = db::import(&p, &make, &route, &registries, &|| true).map_err(down)?;
    let undone: Vec<(String, String, String)> = got.pieces.iter().flat_map(|(_, done)| done.iter()).filter_map(|d| d.got.as_ref().err().map(|e| (format!("{}@{}", d.id.clone().unwrap_or_default(), d.chain), e.said().0, e.said().1))).collect();
    let products: Vec<Out> = got
        .pieces
        .iter()
        .map(|(i, done)| {
            let each: Vec<Out> = done
                .iter()
                .map(|d| match &d.got {
                    Ok(sv) => Out::O(vec![("chainId", Out::N(d.chain)), ("draft", Out::B(sv.draft)), ("fees", Out::A(sv.resolved.fees.iter().map(super::goods::fee_out).collect())), ("id", Out::S(sv.id.clone())), ("missing", sv.verdict.rows())]),
                    Err(e) => {
                        let (n, w) = e.said();
                        Out::O(vec![("chainId", Out::N(d.chain)), ("id", Out::S(d.id.clone().unwrap_or_default())), ("why", Out::O(vec![("detail", Out::S(w)), ("token", Out::S(n))]))])
                    }
                })
                .collect();
            let mut m = vec![("draft", Out::N(*i as u64)), ("pieces", Out::A(each))];
            m.extend(fate_cells(&p, *i));
            sorted(m)
        })
        .chain(p.board.gone.iter().map(gone_out))
        .collect();
    rows.retain(|(k, _)| *k != "products");
    rows.push(("candidatesAdded", strs(&got.added)));
    rows.push(("products", Out::A(products)));
    rows.push(("seriesId", got.series.map_or(Out::Null, Out::S)));
    if !undone.is_empty() {
        return Ok(crate::answer::undone("S1", &undone, rows));
    }
    rows.sort_by(|a, b| a.0.cmp(b.0));
    Ok(ok(rows))
}

const PRODUCT_CELLS: [&str; 22] = [
    "--auto-open", "--auto-relist", "--chain-token", "--draft-file", "--every-chain", "--id", "--limit-orders", "--max-count", "--max-orders", "--note", "--price", "--publish-chain", "--series-id", "--stage", "--stages", "--t1", "--t1h", "--t1m",
    "--t2", "--t2h", "--t2m", "--title",
];

fn bundle_alone(f: &Flags) -> R<()> {
    let given: Vec<&str> = PRODUCT_CELLS.into_iter().filter(|k| f.opt(k).is_some()).collect();
    if given.is_empty() {
        return Ok(());
    }
    let list = given.join(" ");
    Err(Fault::Arg(if crate::out::lang() == crate::out::Lang::Zh {
        format!("--bundle 照包里写的发布,不收 {list}:在包里那件商品的格子里改(每单件数是 drafts[].maxCount)再导入一次,或发布之后用 seller-product-save --id 逐件改")
    } else {
        format!("--bundle publishes what the bundle says and takes no {list}: change that product's own cell in the bundle (the quantity per order is drafts[].maxCount) and import it again, or publish first and change each product with seller-product-save --id")
    }))
}

pub(super) fn bundle_publish(c: &Ctx, f: &Flags, fingerprint: &str) -> R<Out> {
    bundle_alone(f)?;
    let who = c.who(f.one("--address"))?;
    let session = c.session(f.one("--passcode"))?;
    let signer = eravon_goods::sign::Signer::of(Some(&session), &who);
    let registries = f.many("--registry");
    let make = |chain: u64| super::goods::goods_ctx_on(c, f, &who, &signer, &registries, chain);
    if restock::from_site(&c.data, &who, fingerprint) {
        return restock_publish(c, f, &who, fingerprint, &make);
    }
    let signed = db::sign(&c.data, &who, fingerprint, &make).map_err(down)?;
    let sending = crate::send::asked(f);
    let mut out: Vec<Out> = Vec::new();
    let mut stopped: Option<Fault> = None;
    for s in signed {
        let mut m = vec![("chainId", Out::N(s.chain)), ("draft", Out::N(s.draft as u64)), ("id", Out::S(s.id.clone())), ("stage", Out::N(s.stage))];
        match s.got {
            Err((token, why)) => {
                m.push(("sent", Out::B(false)));
                m.push(("why", Out::O(vec![("detail", Out::S(why.clone())), ("token", Out::S(token.clone()))])));
                stopped.get_or_insert(Fault::Down { layer: "S1", token, why });
            }
            Ok(mut sv) => {
                let mut posted = false;
                let mut gone = None;
                if sv.pending.iter().any(|p| p == eravon_goods::goods::POST) {
                    let w = shared::wire_on(f, c, Some(&who), s.chain)?;
                    let g = make(s.chain);
                    let mut k = super::goods::KeySend { c, f, w: &w, who: &who, rows: Vec::new(), held: None, last: None };
                    match eravon_goods::goods::post(&g, &sv.id, &mut k) {
                        Ok(p) => {
                            sv.link = Some(p.link);
                            posted = true;
                            m.push(("postedTx", Out::S(p.tx)));
                        }
                        Err(eravon_goods::goods::Fault::Unsent { name, .. }) if name == eravon_goods::goods::HELD => {}
                        Err(e) => {
                            gone = k.gone(&e, &sv.id);
                            m.extend(gone.clone().map(|tx| ("tx", Out::S(tx))));
                            let (token, why) = e.said();
                            m.push(("why", Out::O(vec![("detail", Out::S(why.clone())), ("token", Out::S(token.clone()))])));
                            stopped.get_or_insert(Fault::Down { layer: "S1", token, why });
                        }
                    }
                    m.push(("txs", Out::A(k.rows)));
                    m.extend(super::goods::vault_said(c, &w, &who));
                }
                if let Some(l) = &sv.link {
                    m.extend(super::goods::call_rows(Some(l), eravon_goods::goods::load(&c.data, &who, &s.id).ok().and_then(|d| d.max_count)));
                }
                m.push(("link", sv.link.clone().map_or(Out::Null, Out::S)));
                m.push(("sent", Out::B(posted || gone.is_some() || !sending && sv.link.is_some())));
            }
        }
        m.sort_by(|a, b| a.0.cmp(b.0));
        out.push(Out::O(m));
    }
    let rows = vec![("fingerprint", Out::S(fingerprint.to_string())), ("pieces", Out::A(out.clone()))];
    match stopped {
        Some(e) => Err(Fault::Group { stop: Box::new(e), chains: crate::fault::Rows(out) }),
        None => Ok(ok(rows)),
    }
}

fn restock_publish<'a>(c: &Ctx, f: &Flags, who: &str, fingerprint: &str, make: &dyn Fn(u64) -> eravon_goods::goods::Ctx<'a>) -> R<Out> {
    let why = |n: &str, d: &str| Out::O(vec![("detail", Out::S(d.to_string())), ("token", Out::S(n.to_string()))]);
    let signed = restock::sign(&c.data, who, fingerprint, make).map_err(down)?;
    let shut = restock::shut(&signed);
    let legs = restock::open_legs(restock::legs(&c.data, who, fingerprint, c.now).map_err(down)?, &shut);
    let refused = signed.iter().find_map(|s| s.got.as_ref().err().cloned());
    let mut rows: Vec<Out> = Vec::new();
    if refused.is_some() {
        rows = signed
            .iter()
            .filter(|s| shut.contains(&s.chain))
            .map(|s| {
                let mut m = vec![("chainId", Out::N(s.chain)), ("draft", Out::N(s.draft as u64)), ("id", Out::S(s.id.clone())), ("sent", Out::B(false)), ("stage", Out::N(s.stage))];
                m.extend(s.got.as_ref().err().map(|(n, d)| ("why", why(n, d))));
                sorted(m)
            })
            .collect();
    }
    let chains = super::relist::CliChains { c, f, who };
    let held = crate::deskops::relist::held_by_orders(&c.data, who);
    let went = if crate::send::asked(f) { restock::run(&restock::Run { data: &c.data, me: who, make, chains: &chains, held: &held }, &legs) } else { legs.iter().map(restock::Went::of).collect() };
    rows.extend(went.iter().map(went_out));
    if let Some((token, detail)) = refused {
        return Err(Fault::Group { stop: Box::new(Fault::Down { layer: "S1", token, why: detail }), chains: crate::fault::Rows(rows) });
    }
    if let Some((w, (at, token, detail))) = went.iter().find_map(|w| w.stopped.as_ref().map(|s| (w, s))) {
        let stop = Fault::Down { layer: "S1", token: token.clone(), why: format!("{} on chain {}, {}: {detail}", w.leg.name, w.leg.chain, at.word()) };
        return Err(Fault::Group { stop: Box::new(stop), chains: crate::fault::Rows(rows) });
    }
    Ok(ok(vec![("done", Out::B(went.iter().all(|w| w.done))), ("fingerprint", Out::S(fingerprint.to_string())), ("pieces", Out::A(rows))]))
}

pub fn went_out(w: &restock::Went) -> Out {
    let l = &w.leg;
    let mut m = vec![
        ("act", Out::S(if l.draft.is_some() { "publish" } else { restock::REMOVE }.into())),
        ("chainId", Out::N(l.chain)),
        ("done", Out::B(w.done)),
        ("held", strs(&w.held)),
        ("id", Out::S(l.id.clone())),
        ("name", Out::S(l.name.clone())),
        ("revokedTxs", strs(&w.revoked)),
        ("stage", Out::N(l.stage)),
    ];
    m.extend(l.draft.map(|i| ("draft", Out::N(i as u64))));
    m.extend(w.posted.clone().map(|tx| ("postedTx", Out::S(tx))));
    if let Some(link) = &w.link {
        m.extend(super::goods::call_rows(Some(link), w.max));
        m.push(("link", Out::S(link.clone())));
    }
    if let Some((at, n, d)) = &w.stopped {
        m.push(("why", Out::O(vec![("at", Out::S(at.word().into())), ("detail", Out::S(d.clone())), ("token", Out::S(n.clone()))])));
    }
    sorted(m)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_bundle_is_published_as_it_stands_and_a_products_own_cell_beside_it_is_refused_by_name() {
        for (cell, v) in [("max-count", "5"), ("price", "12.5"), ("title", "x"), ("id", "p1")] {
            let f = super::Flags::named(&[("bundle", "0xab"), (cell, v)]);
            let said = super::bundle_alone(&f).expect_err("refused").detail();
            assert!(said.contains(&format!("--{cell}")) && said.contains("maxCount"), "victim: a seller who limits an order to 5 and whose buyers are offered 10, not a word said: {said}");
        }
        assert!(super::bundle_alone(&super::Flags::named(&[("bundle", "0xab"), ("send", "true"), ("chain", "1")])).is_ok(), "nothing of the product beside it: as before");
    }
}
