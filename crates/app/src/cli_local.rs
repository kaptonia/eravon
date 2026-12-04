use crate::action::{Action, Applied};
use crate::shell::Shell;
use eravon_cli::deskport::Asked;
use eravon_cli::fault::{Fault as Cf, R};
use eravon_literals::json::Out;

fn arg<'a>(a: &'a Asked, k: &str) -> Option<&'a str> {
    a.args.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).filter(|v| !v.trim().is_empty())
}

fn need<'a>(a: &'a Asked, k: &str) -> R<&'a str> {
    arg(a, k).ok_or_else(|| Cf::Arg(format!("要 --{k}")))
}

fn whole(a: &Asked, k: &str) -> R<Option<u64>> {
    arg(a, k).map(|v| v.trim().parse::<u64>().map_err(|_| Cf::Arg(format!("--{k} 要整数:{v}")))).transpose()
}

pub fn bare(verb: &str) -> &str {
    eravon_cli::verbwire::split(verb).map_or(verb, |(_, v)| v)
}

pub fn action_of(a: &Asked) -> R<Action> {
    Ok(match bare(&a.verb) {
        "chain-list" => Action::ListChains,
        v @ ("chain-check" | "chain-add") => {
            let nodes = eravon_cli::deskops::home::nodes_of(arg(a, "nodes").unwrap_or_default());
            let cells = eravon_cli::deskops::chain::cells_of(arg(a, "preset"), whole(a, "chain")?, arg(a, "label"), whole(a, "from-block")?, &nodes, arg(a, "token")).map_err(|n| n.fault())?;
            if v == "chain-add" { Action::AddChain { cells } } else { Action::CheckChain { cells } }
        }
        "chain-remove" => Action::RemoveChain { chain: need(a, "chain")?.to_string() },
        "settings-rest-add" => {
            let path = need(a, "rest-key-file")?;
            let key = std::fs::read_to_string(path).map_err(|e| Cf::Io(format!("{path}:{e}")))?;
            Action::AddRest { chain: need(a, "chain")?.to_string(), base: need(a, "base")?.to_string(), key: crate::secret::Secret::of(key.trim()) }
        }
        "settings-rest-remove" => Action::RemoveRest { chain: need(a, "chain")?.to_string(), base: need(a, "base")?.to_string() },
        "settings-rest-mode" => Action::SetRestMode { on: match need(a, "on")? {
            "true" => true,
            "false" => false,
            x => return Err(Cf::Arg(format!("--on 只收 true 或 false,给的是 {x:?}"))),
        } },
        "settings-log-asks" => Action::SetLogAsks { n: whole(a, "asks")?.ok_or_else(|| Cf::Arg("要 --asks".into()))? },
        "face-consent" => Action::FaceConsent { identity: need(a, "identity")?.to_string(), role: role_of(need(a, "role")?)?, pin: crate::secret::Secret::default() },
        "home-measure" => Action::Measure,
        "home-change" => Action::ChangeHome { root: need(a, "new-home")?.to_string() },
        "self-check" => Action::SelfCheck,
        other => return Err(Cf::Arg(format!("不是本机动词:{other}"))),
    })
}

pub fn pen(act: &Action) -> bool {
    !matches!(act, Action::ListChains | Action::CheckChain { .. } | Action::FaceConsent { .. } | Action::Measure | Action::SelfCheck)
}

fn role_of(given: &str) -> R<String> {
    let roles = eravon_vault::sign::CONSENT_ROLES;
    roles.iter().find(|r| **r == given.trim()).map(|r| r.to_string()).ok_or_else(|| Cf::Arg(format!("--role 只收 {}:给的是 {given:?}", roles.join("、"))))
}

pub fn joined(act: &Action, got: Applied) -> Applied {
    match (act, got) {
        (Action::Measure, Applied::Refused(crate::task::Kind::Archive)) => Applied::Started(crate::task::Kind::Archive),
        (_, got) => got,
    }
}

pub fn process_word(at_desk: bool) -> &'static str {
    if at_desk { "desktop" } else { "command-line" }
}

pub fn refused(f: &crate::fault::Fault) -> Cf {
    let token = f.which().map_or_else(|| format!("E_{}", f.class().as_str()), |k| format!("E_{}", k.as_str()));
    Cf::Down { layer: "desk", token, why: if f.tail().is_empty() { f.human().to_string() } else { f.tail().to_string() } }
}

fn checked_out(shell: &Shell, add: bool) -> R<Out> {
    let lost = || Cf::Down { layer: "desk", token: "E_OUTCOME_LOST".into(), why: "chain-check".into() };
    let (chain, p) = shell.desk.chain_last.clone().ok_or_else(lost)?;
    let passed = eravon_cli::deskops::chain::passed(&p);
    if add && !passed {
        let token = if eravon_cli::deskops::chain::unreached(&p) { "E_UNREACHABLE" } else { eravon_cli::deskops::chain::E_CONTRACT_CHECK };
        return Err(Cf::Down { layer: "desk", token: token.into(), why: eravon_cli::deskops::chain::failed_words(&p).join(" · ") });
    }
    if add {
        match &shell.desk.chain_saved {
            Some(Ok(_)) => {}
            Some(Err(s)) => return Err(Cf::Down { layer: "desk", token: s.name.clone(), why: s.detail.clone() }),
            None => return Err(lost()),
        }
    }
    Ok(Out::O(vec![
        ("added", Out::B(add)),
        ("blockMs", p.block_ms.map_or(Out::Null, Out::N)),
        ("chainId", Out::N(chain)),
        ("contracts", eravon_cli::deskops::chain::verdicts_out(&p)),
        ("guildLane", p.guild_lane.map_or(Out::Null, Out::B)),
        ("ok", Out::B(true)),
        ("passed", Out::B(passed)),
    ]))
}

fn measured(shell: &Shell) -> R<Out> {
    if let Some(f) = shell.failed.get(&crate::task::Kind::Archive) {
        return Err(refused(f));
    }
    let read = shell.archive.as_ref().ok_or_else(|| Cf::Down { layer: "desk", token: "E_OUTCOME_LOST".into(), why: "home-measure".into() })?;
    Ok(ok(vec![("bytes", Out::N(read.bytes)), ("items", shell.items_now.map_or(Out::Null, Out::N)), ("records", Out::N(read.records as u64))]))
}

fn checked(shell: &Shell, a: &Asked) -> R<Out> {
    if let Some(f) = shell.failed.get(&crate::task::Kind::SelfCheck) {
        return Err(refused(f));
    }
    let r = shell.last.as_ref().ok_or_else(|| Cf::Down { layer: "desk", token: "E_OUTCOME_LOST".into(), why: "self-check".into() })?;
    let faces = r.faces.iter().map(|f| Out::O(vec![("bytes", Out::N(f.bytes)), ("file", Out::S(f.file.to_string())), ("place", Out::S(f.place.to_string())), ("role", Out::S(f.role.to_string()))])).collect();
    Ok(ok(vec![
        ("faces", Out::A(faces)),
        ("marks", Out::N(r.marks as u64)),
        ("missing", Out::A(r.missing.iter().map(|m| Out::S(m.to_string())).collect())),
        ("pid", Out::N(u64::from(std::process::id()))),
        ("process", Out::S(process_word(a.at_desk).to_string())),
        ("sink", Out::S(r.sink.clone())),
        ("traceLines", r.trace_lines.map_or(Out::Null, |n| Out::N(n as u64))),
    ]))
}

fn ok(mut m: Vec<(&'static str, Out)>) -> Out {
    m.push(("ok", Out::B(true)));
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

pub fn answer(shell: &Shell, a: &Asked, got: &Applied) -> R<Out> {
    let chain = || arg(a, "chain").and_then(|c| c.trim().parse::<u64>().ok()).unwrap_or_default();
    match got {
        Applied::Trouble(f) => Err(refused(f)),
        Applied::Refused(k) => Err(Cf::Down { layer: "desk", token: "E_IN_FLIGHT".into(), why: k.as_str().to_string() }),
        Applied::ChainsListed(_) => Ok(ok(match eravon_cli::deskops::chain::list_out(&shell.settings, |c| shell.desk.sh.left_on(c)) {
            Out::O(m) => m,
            other => vec![("chains", other)],
        })),
        Applied::Started(crate::task::Kind::ChainCheck) => checked_out(shell, bare(&a.verb) == "chain-add"),
        Applied::ChainRemoved { chain } => Ok(ok(vec![("chainId", Out::N(*chain)), ("removed", Out::B(true))])),
        Applied::RestAdded { base } | Applied::RestKeyed { base } => Ok(ok(vec![("base", Out::S(base.clone())), ("chainId", Out::N(chain())), ("added", Out::B(true))])),
        Applied::RestRemoved { left } => Ok(ok(vec![("chainId", Out::N(chain())), ("base", Out::S(arg(a, "base").unwrap_or_default().to_string())), ("left", Out::N(*left as u64))])),
        Applied::RestMode(on) => Ok(ok(vec![("on", Out::B(*on))])),
        Applied::LogAsks(n) => Ok(ok(vec![("asks", Out::N(*n))])),
        Applied::Consented { text } => Ok(ok(vec![("consent", Out::S(text.clone())), ("identity", Out::S(arg(a, "identity").unwrap_or_default().trim().to_string())), ("role", Out::S(arg(a, "role").unwrap_or_default().trim().to_string()))])),
        Applied::Homed { root, mode } => Ok(ok(vec![("home", Out::S(root.clone())), ("mode", Out::S(mode.as_str().to_string()))])),
        Applied::Started(crate::task::Kind::Archive) => measured(shell),
        Applied::Started(crate::task::Kind::SelfCheck) => checked(shell, a),
        other => Err(Cf::Down { layer: "desk", token: "E_OUTCOME_LOST".into(), why: format!("{other:?}") }),
    }
}

pub fn settle(shell: &mut Shell, got: Applied) -> Applied {
    let Applied::Started(kind) = got else { return got };
    let until = std::time::Instant::now() + std::time::Duration::from_secs(600);
    while shell.tasks.in_flight(kind) && std::time::Instant::now() < until {
        let _ = shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = shell.drain();
    Applied::Started(kind)
}
