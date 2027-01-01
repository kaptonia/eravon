use eravon_literals::misuse::Misuse;
use super::*;

fn judge_word(c: &eravon_vault::chainx::Checked) -> &'static str {
    match c {
        eravon_vault::chainx::Checked::Pass(_) => "pass",
        eravon_vault::chainx::Checked::NoContract => "no-contract",
        eravon_vault::chainx::Checked::NotPinned => "not-pinned",
        eravon_vault::chainx::Checked::OtherChain(_) => "other-chain",
        eravon_vault::chainx::Checked::Down(_) => "down",
    }
}

fn lack_word(l: Option<a1::present::Lack>) -> &'static str {
    match l {
        None => "",
        Some(a1::present::Lack::NoCode) => "no-code",
        Some(a1::present::Lack::NotPinned) => "not-pinned",
        Some(a1::present::Lack::NotToken) => "not-token",
        Some(a1::present::Lack::NoDecimals) => "no-decimals",
        Some(a1::present::Lack::OtherChain) => "other-chain",
        Some(a1::present::Lack::Down) => "down",
    }
}

pub(super) fn present(f: &Flags) -> Result<Out, Misuse> {
    let t = table(f)?;
    let tokens: Vec<String> = f.many("--token").iter().map(|x| x.to_ascii_lowercase()).collect();
    ans((|| {
        let t = t.chained()?;
        let w = wire(f).chained()?;
        let p = a1::present::check(&w, &t, &tokens);
        let verdicts = p
            .verdicts
            .iter()
            .map(|v| Out::O(vec![("at", Out::S(v.at.clone())), ("contract", Out::S(v.contract.word().to_string())), ("judge", Out::S(judge_word(&v.checked).to_string())), ("lack", Out::S(lack_word(v.lack).to_string()))]))
            .collect();
        Ok(ok(vec![
            ("blockMs", p.block_ms.map_or(Out::Null, Out::N)),
            ("chainId", Out::N(t.on)),
            ("guildLane", p.guild_lane.map_or(Out::Null, Out::B)),
            ("passed", Out::B(p.passed())),
            ("verdicts", Out::A(verdicts)),
        ]))
    })())
}
