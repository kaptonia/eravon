#[path = "../../eravon-buyer/tests/common/scenes.rs"]
mod scenes;
#[path = "../../eravon-buyer/tests/common/sends.rs"]
mod sends;
#[path = "../../eravon-buyer/tests/common/world.rs"]
mod world;
#[path = "common/desk.rs"]
mod desk;

use eravon_cli::fault::Fault;
use eravon_cli::send::{self, Leg, Opts, Sender};
use eravon_cli::shared::Wire;
use eravon_standard::call::Call;
use sends::{Hands, Net, Step, Who};
use std::sync::Arc;
use std::time::Duration;

#[derive(Default)]
struct Desktop(Option<Wire>);

fn refused(f: &Fault) -> String {
    let gap = send::fee_gap(&format!("E_V_PRECHECK:{}", f.detail())).or_else(|| send::fee_gap(&f.detail()));
    let name = match f {
        Fault::Down { token, .. } => token.clone(),
        f => f.name().to_string(),
    };
    if name == "E_V_IO" {
        eprintln!("{}", f.detail());
    }
    format!("{name}{}", gap.map(|g| format!(" short {} has {}", g.wei, g.have)).unwrap_or_default())
}

impl Hands for Desktop {
    fn on(&mut self, net: &Arc<Net>) {
        eravon_chain::patience::set_waits(Some(Duration::ZERO));
        eravon_cli::seam();
        eravon_seal::keybox::hold_master(&[0x24; 32]);
        let s = net.now();
        let nodes: Vec<String> = (0..s.nodes).map(|n| {
            let net = net.clone();
            desk::answered(Arc::new(move |method, params| (0, net.says(n, method, params))))
        }).collect();
        self.0 = Some(Wire {
            t: eravon_chain::transport::Auto::web_roots().expect("a transport"),
            table: eravon_chain::endpoints::Table::new(s.chain, nodes).expect("a table"),
            source: eravon_cli::home::Source::Inline,
            chain_id: s.chain,
            logic: eravon_literals::constants::STANDARD_TABLE.logic.to_ascii_lowercase(),
            registries: Vec::new(),
        });
    }

    fn send(&mut self, who: &Who, call: &Call, wait: Option<u64>) -> String {
        let w = self.0.as_ref().expect("a wire");
        let _one = eravon_chain::action::open(None);
        let key = who.key;
        let o = Opts { wait, ..Opts::default() };
        match send::deliver_key(&|| Ok(key), &o, w, Sender { data: desk::root(), who: &who.at }, call, "0") {
            Ok(d) => {
                let said = match d.outcome() {
                    Ok(tx) => format!("mined {tx}"),
                    Err((name, _)) => format!("{name} {}", d.tx_hash),
                };
                format!("{said} nonce={} gas={} max={} tip={}", d.nonce, d.gas_limit, d.max_fee, d.priority_fee)
            }
            Err(f) => refused(&f),
        }
    }

    fn plan(&mut self, who: &Who, legs: &[Step]) -> String {
        let w = self.0.as_ref().expect("a wire");
        let _one = eravon_chain::action::open(None);
        let legs: Vec<Leg<'_>> = legs.iter().map(|s| match s {
            Step::Sure(c) => Leg::Call(c),
            Step::Later(c, work) => Leg::Later(c, *work),
        }).collect();
        match send::plan(w, &who.at, &legs, &Opts::default()) {
            Ok(p) => {
                let each: Vec<String> = p.legs.iter().map(|o| format!("{:?}/{:?}/{:?}", o.gas_limit, o.fees, o.l1_fee)).collect();
                let short = p.afford(w.chain_id).err().map(|f| refused(&f)).unwrap_or_default();
                format!("need={} gas={} {} {} {short} | {}", p.cost.need, p.cost.gas_limit, p.cost.fee_source, p.cost.gas_source, each.join(" "))
            }
            Err(f) => refused(&f),
        }
    }
}

#[test]
fn the_desktop_sends_what_was_frozen() {
    let off = sends::off(include_str!("../../eravon-buyer/tests/fixtures/sends.json"), &mut Desktop::default());
    desk::cleared();
    assert!(off.is_empty(), "victim: a buyer whose transaction goes out otherwise than it did:\n{}", off.join("\n"));
}

#[test]
#[ignore]
fn what_the_desktop_sends_is_written_down() {
    let said = sends::frozen(&mut Desktop::default());
    desk::cleared();
    let at = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("sends.json");
    std::fs::write(&at, said).expect("written");
    println!("{}", at.display());
}
