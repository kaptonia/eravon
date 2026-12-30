#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Past {
    pub chain_id: u64,
    pub lists: &'static [&'static [&'static str]],
}

pub const PAST: [Past; 7] = [
    Past {
        chain_id: 1,
        lists: &[
            &["https://ethereum-rpc.publicnode.com", "https://eth.drpc.org", "https://eth.llamarpc.com"],
            &["https://ethereum-rpc.publicnode.com", "https://eth.drpc.org"],
            &["https://mainnet.gateway.tenderly.co", "https://0xrpc.io/eth", "https://rpc.mevblocker.io"],
            &["https://mainnet.gateway.tenderly.co", "https://rpc.mevblocker.io"],
            &["https://mainnet.gateway.tenderly.co", "https://rpc.mevblocker.io", "https://ethereum-rpc.publicnode.com"],
        ],
    },
    Past {
        chain_id: 10,
        lists: &[
            &["https://mainnet.optimism.io", "https://optimism.gateway.tenderly.co"],
            &["https://mainnet.optimism.io", "https://optimism.gateway.tenderly.co", "https://optimism-rpc.publicnode.com"],
            &["https://mainnet.optimism.io", "https://optimism.gateway.tenderly.co", "https://optimism-rpc.publicnode.com", "https://optimism.drpc.org"],
            &["https://mainnet.optimism.io", "https://optimism.gateway.tenderly.co", "https://optimism.drpc.org"],
        ],
    },
    Past {
        chain_id: 8_453,
        lists: &[
            &["https://mainnet.base.org", "https://base.gateway.tenderly.co", "https://base-rpc.publicnode.com"],
        ],
    },
    Past {
        chain_id: 42_161,
        lists: &[
            &["https://arb1.arbitrum.io/rpc", "https://arbitrum.gateway.tenderly.co"],
            &["https://arb1.arbitrum.io/rpc", "https://arbitrum.gateway.tenderly.co", "https://arbitrum-one-rpc.publicnode.com"],
        ],
    },
    Past {
        chain_id: 11_155_111,
        lists: &[
            &["https://rpc.sepolia.ethpandaops.io", "https://0xrpc.io/sep"],
            &["https://rpc.sepolia.ethpandaops.io", "https://sepolia.gateway.tenderly.co"],
            &["https://rpc.sepolia.ethpandaops.io", "https://sepolia.gateway.tenderly.co", "https://ethereum-sepolia-rpc.publicnode.com"],
            &["https://rpc.sepolia.ethpandaops.io", "https://sepolia.gateway.tenderly.co", "https://ethereum-sepolia-rpc.publicnode.com", "https://sepolia.drpc.org"],
            &["https://sepolia.gateway.tenderly.co", "https://ethereum-sepolia-rpc.publicnode.com", "https://rpc.sepolia.ethpandaops.io"],
            &["https://sepolia.gateway.tenderly.co", "https://ethereum-sepolia-rpc.publicnode.com", "https://rpc.sepolia.ethpandaops.io", "https://sepolia.drpc.org"],
            &["https://sepolia.gateway.tenderly.co", "https://sepolia.drpc.org", "https://rpc.sepolia.ethpandaops.io"],
            &["https://sepolia.gateway.tenderly.co", "https://sepolia.drpc.org", "https://rpc.sepolia.ethpandaops.io", "https://ethereum-sepolia-rpc.publicnode.com"],
        ],
    },
    Past {
        chain_id: 11_155_420,
        lists: &[
            &["https://sepolia.optimism.io", "https://optimism-sepolia.gateway.tenderly.co", "https://optimism-sepolia-rpc.publicnode.com"],
            &["https://sepolia.optimism.io", "https://optimism-sepolia.gateway.tenderly.co", "https://optimism-sepolia-rpc.publicnode.com", "https://optimism-sepolia.drpc.org"],
            &["https://sepolia.optimism.io", "https://optimism-sepolia.gateway.tenderly.co", "https://optimism-sepolia.drpc.org"],
            &["https://sepolia.optimism.io", "https://optimism-sepolia.gateway.tenderly.co", "https://optimism-sepolia.drpc.org", "https://optimism-sepolia-rpc.publicnode.com"],
        ],
    },
    Past {
        chain_id: 84_532,
        lists: &[
            &["https://sepolia.base.org", "https://base-sepolia.gateway.tenderly.co"],
            &["https://sepolia.base.org", "https://base-sepolia.gateway.tenderly.co", "https://base-sepolia-rpc.publicnode.com"],
        ],
    },
];

pub fn was(chain_id: u64, nodes: &[String]) -> bool {
    PAST.iter().filter(|p| p.chain_id == chain_id).flat_map(|p| p.lists).any(|l| nodes == *l)
}
