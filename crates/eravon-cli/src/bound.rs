use crate::fault::{Fault, R};
use crate::home::{down, Ctx};
use crate::shared::Flags;
use eravon_vault::bound::{self, Bound, E_BOUND_CHAIN, E_BOUND_VERB};

pub const CLOSED: [&str; 10] = ["address-prove", "backup-export", "backup-restore", "chain-add", "chain-remove", "login-sign", "payout-set", "settings-company", "vault-backup", "vault-rotate"];

const COMPANY: [&str; 2] = ["--company", "--export-proposal"];

fn no(token: &str, why: String) -> Fault {
    Fault::Down { layer: "H2", token: token.to_string(), why }
}

pub fn of(c: &Ctx, f: &Flags) -> R<Option<(String, Bound)>> {
    let Ok(who) = c.who(f.one("--address")) else { return Ok(None) };
    Ok(bound::of(&c.data, &who).map_err(down)?.map(|b| (who, b)))
}

pub fn may(c: &Ctx, f: &Flags) -> R<()> {
    if crate::home::windowed() {
        return Ok(());
    }
    let kept = match of(c, f) {
        Ok(k) => k,
        Err(Fault::Down { token, .. }) if token == "E_VAULT_LOCKED" || token == "E_STORE_SEALED" => None,
        Err(e) => return Err(e),
    };
    let Some((_, b)) = kept else { return Ok(()) };
    let verb = f.verb.as_str();
    if CLOSED.contains(&verb) {
        return Err(no(E_BOUND_VERB, verb.to_string()));
    }
    if let Some(k) = COMPANY.iter().find(|k| f.one(k).is_some()) {
        return Err(no(E_BOUND_VERB, format!("{verb} {k}")));
    }
    if verb == "confirm" && f.flag("--hand-over") {
        return Err(no(E_BOUND_VERB, format!("{verb} --hand-over")));
    }
    if !f.signs {
        return Ok(());
    }
    for k in ["--from-chain", "--to-chain"] {
        if let Some(c) = f.one(k).and_then(|c| c.trim().parse::<u64>().ok()) {
            on(&b, c)?;
        }
    }
    Ok(())
}

fn on(b: &Bound, chain: u64) -> R<()> {
    b.on(chain).map_err(|(token, why)| no(token, why))
}

pub fn here(c: &Ctx, f: &Flags) -> R<()> {
    if !f.signs || crate::home::windowed() {
        return Ok(());
    }
    match of(c, f)? {
        Some((_, b)) if !b.chains.contains(&c.chain) => Err(no(E_BOUND_CHAIN, c.chain.to_string())),
        _ => Ok(()),
    }
}
