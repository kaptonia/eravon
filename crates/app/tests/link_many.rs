mod common;

use common::{Home, Ran, PIN};

const NOW: &str = "1758412800";

fn judge(n: u8) -> eravon_goods::resolve::JudgeEl {
    eravon_goods::resolve::JudgeEl { judge: format!("0x{:040x}", 0xb0 + u64::from(n)), amanah_hash: format!("0x{}", format!("{n:02x}").repeat(32)), quote: "0x0102".into(), source: None }
}

fn terms(h: &Home, guilds: usize) -> String {
    let ladder = vec![("驳回".to_string(), 0), ("全额退款".to_string(), 10_000)];
    let judges = vec![judge(1), judge(2)];
    let guilds: Vec<eravon_goods::resolve::GuildEl> = (0..guilds)
        .map(|i| eravon_goods::resolve::GuildEl { pointer: format!("galeed:guild:1:0x{:040x}", 0xd0 + i as u64), amanah_hash: format!("0x{}", "33".repeat(32)), quote: "0x0103".into(), seq: 0, panel_hash: format!("0x{}", "44".repeat(32)), text: "行会规则".into() })
        .collect();
    let g = eravon_goods::terms::generate(&eravon_goods::terms::Parts {
        chain_id: 1,
        name: "海报",
        description: "一张 A2 海报",
        delivery_note: "PNG 一份",
        goods_private: false,
        delivery_private: false,
        seller_key: &h.address,
        seller_payout: &h.address,
        seller_fund: &h.address,
        token: "0x00000000000000000000000000000000000000a4",
        amount: "1000",
        t1_secs: 86_400,
        t2_secs: 3_600,
        open_window: 7_200,
        buyer_may_open: false,
        ladder: &ladder,
        judges: &judges,
        guilds: &guilds,
        nonce: 1,
        expiry: 2_000_000_000,
        series: None,
    });
    let doc = String::from_utf8(g.bytes).expect("utf-8");
    let block = h.root.join(format!("block-{}.json", guilds.len()));
    std::fs::write(&block, doc.lines().nth(1).expect("the block line")).expect("a block file");
    let out = h.root.join(format!("terms-{}.md", guilds.len())).display().to_string();
    let t = h.run(&["seller-terms-build", "--data", h.data_s(), "--now", NOW, "--writer", "t", "--passcode", PIN, "--address", &h.address, "--block", &block.display().to_string(), "--out", &out], |_| {});
    assert_eq!(t.code, 0, "the terms are built: {}", t.text);
    out
}

fn link(h: &Home, terms: &str, more: &[&str]) -> Ran {
    let mut a = vec!["seller-product-link", "--data", h.data_s(), "--now", NOW, "--writer", "t", "--passcode", PIN, "--address", &h.address, "--terms", terms];
    a.extend_from_slice(more);
    h.run(&a, |_| {})
}

#[test]
fn a_listing_takes_one_signature_for_each_of_two_judges_and_one_panel_for_each_guild() {
    let h = Home::new("link-many");
    let two = terms(&h, 0);
    let l = link(&h, &two, &["--judge-sig", "", "--judge-sig", ""]);
    assert_eq!(l.code, 0, "two judges, two signatures, given twice: {}", l.text);
    let short = link(&h, &two, &["--judge-sig", ""]);
    assert_ne!(short.code, 0, "one signature short is refused: {}", short.text);
    assert!(short.text.contains("--judge-sig"), "{}", short.text);

    let with_guild = terms(&h, 1);
    let bare = link(&h, &with_guild, &["--judge-sig", "", "--judge-sig", "", "--guild-sig", ""]);
    assert_ne!(bare.code, 0, "a guild with no panel given is refused, not filled with nothing: {}", bare.text);
    assert!(bare.text.contains("--guild-panel"), "{}", bare.text);
    let panel = format!("0x{}", "44".repeat(32));
    let counted = link(&h, &with_guild, &["--judge-sig", "", "--judge-sig", "", "--guild-sig", "", "--guild-panel", &panel, "--guild-seq", "3"]);
    assert!(!counted.text.contains("--guild-panel") && !counted.text.contains("--guild-seq") && !counted.text.contains("--judge-sig"), "one panel and one seq for the one guild pass the count; the guild's roll is read from its chain next: {}", counted.text);
    let seqs = link(&h, &with_guild, &["--judge-sig", "", "--judge-sig", "", "--guild-sig", "", "--guild-panel", &panel, "--guild-seq", "3", "--guild-seq", "4"]);
    assert_ne!(seqs.code, 0, "two seqs for one guild: {}", seqs.text);

    let typed = eravon_cli::schema::args_at("seller", "product-link").expect("the verb's flags");
    for flag in ["--judge-sig", "--guild-sig", "--guild-panel", "--guild-seq"] {
        assert!(typed.iter().any(|(n, t)| *n == flag && *t == eravon_literals::schema::T_ARR), "{flag} is repeatable, an array to an AI app: {typed:?}");
        assert!(eravon_cli::schema::repeats(flag.trim_start_matches("--")), "{flag}");
    }
}
