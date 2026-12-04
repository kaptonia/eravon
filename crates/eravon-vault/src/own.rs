use crate::deploy::Deployment;
use crate::lang::Key;

pub const DEPLOYMENTS: [Deployment; 4] = [
    of_preset(PRESET_MAINNET, Key::DeployMainnet, "0x36Ea8A857a5FE813429d4D9947000C644A88809A", 26_087_229),
    of_preset(PRESET_SEPOLIA, Key::SetChainSepolia, "0xC29410B882c4C3b77e33659d2f06ac563e7B08a3", 11_715_660),
    Deployment {
        name: "arbitrum-one",
        label: Key::ChainArbitrumOne,
        kind: crate::deploy::Kind::Legacy,
        chain_id: 42_161,
        registry: "0x36Ea8A857a5FE813429d4D9947000C644A88809A",
        from_block: 511_445_184,
        nodes: ["https://arb1.arbitrum.io/rpc", "https://arbitrum.gateway.tenderly.co"],
        own: (),
    },
    Deployment {
        name: "op-mainnet",
        label: Key::ChainOpMainnet,
        kind: crate::deploy::Kind::Preset,
        chain_id: 10,
        registry: "0x36Ea8A857a5FE813429d4D9947000C644A88809A",
        from_block: 157_735_914,
        nodes: ["https://mainnet.optimism.io", "https://optimism.gateway.tenderly.co"],
        own: (),
    },
];

pub type DeployOwn = ();

const PRESET_MAINNET: eravon_literals::constants::Network = eravon_literals::constants::NETWORK_MAINNET;
const PRESET_SEPOLIA: eravon_literals::constants::Network = eravon_literals::constants::NETWORK_SEPOLIA;

const fn of_preset(n: eravon_literals::constants::Network, label: Key, registry: &'static str, from_block: u64) -> Deployment {
    let kind = match n.kind {
        eravon_literals::constants::PresetKind::Wizard => crate::deploy::Kind::Wizard,
        eravon_literals::constants::PresetKind::Test => crate::deploy::Kind::TestOnly,
        eravon_literals::constants::PresetKind::Sheet => crate::deploy::Kind::Preset,
    };
    Deployment { name: n.name, label, kind, chain_id: n.chain_id, registry, from_block, nodes: [n.factory[0], n.factory[1]], own: () }
}

pub const DEPLOY_DEFAULT: &str = "mainnet";

pub const DEPLOY_CODE_HASH: &str = "0xfa97a1d9b22fab2b52f4e27c9a965b32734c40001b565ab365d05c887118f57d";

#[cfg(test)]
mod tests {
    #[test]
    fn every_network_has_its_deployment_row_on_its_chain() {
        for n in eravon_literals::constants::PRESETS {
            let row = super::DEPLOYMENTS.iter().find(|d| d.name == n.name).unwrap_or_else(|| panic!("{}: no deployment row", n.name));
            assert_eq!(row.chain_id, n.chain_id, "{}", n.name);
            assert_eq!(row.nodes.as_slice(), &n.factory[..2], "{}: the deployment row carries the preset's first two factory nodes", n.name);
            assert_eq!(row.kind == crate::deploy::Kind::Wizard, n.kind == eravon_literals::constants::PresetKind::Wizard, "{}", n.name);
        }
        assert!(eravon_literals::constants::PRESETS.iter().any(|n| n.name == super::DEPLOY_DEFAULT), "the default row is a network's");
    }
}
