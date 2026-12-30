# B9 galeed 三 crate 冻结快照

来源:galeed-desk 仓提交 `52d7a97b`(2026-12-07,GALEED 带证据法 `courtevidence/2` 的产品提交,即它那一轮全册板所量的字节;工作区版本 `0.1.1`),2026-12-07 以 `git archive` 抽出 `crates/galeed`、`crates/galeed-roster`、`crates/galeed-evidence` 三 crate 加它们依赖的 `crates/galeed-os`(`galeed` 经路径依赖取系统熵),以及 `.cargo/config.toml`(`galeed` 编译期以 `env!` 读的 `GALEED_DESK_TRACE_CAP_BYTES` 由它的 `[env]` 给)、`rust-toolchain.toml`、`Cargo.lock`、`FAMILY-LITERALS.md`;本案不改一字,改动只经重取重锁。本目录的 `Cargo.toml` 与本说明是本家写的接线档。

重建夹具:`cargo build --release -p galeed -p galeed-roster -p galeed-evidence`,得 `target/release/gl1`、`gro`、`gev2`(HARNESS.md、HARNESS-ROSTER.md、HARNESS-EVIDENCE2.md 契约)。

入锁闸:`gl1`、`gro` 对 ../galeed-conformance 的 corpus、roster-corpus seed 1 至 4,`gev2` 对 evidence-corpus2 seed 1 至 4,零分歧零预测偏差,结果见 VENDOR-LOCK.json 的 galeedCrates 节。
