# ZIKARON 核心与读链层冻结快照

来源:zikaron-main 仓提交 `84019c62314185d9f5691d777c56cc0015b2de62`(2026-12-26),2026-12-27 取自该提交的只读解包树;这一提交直接接在 `a56bc6c7fe8de62edb7c095659fa176ae24debf5` 之后,五个 crate 里只有 `zikaron-anchor` 变了(取序号与核空位那一件,新档 `nonce.rs`),另四个与前一提交逐字节同,抽出五个 crate 整个:`crates/zikaron`(包名 `zikaron`,核)、`crates/zikaron-anchor`(节点表、问多家、判、头与时刻、日志、证明)、`crates/zikaron-net`(传输)、`crates/zikaron-together`(各链同读)、`crates/zikaron-os`(前几个所依的系统口),以及 `.cargo/config.toml`(`zikaron` 编译期以 `env!` 读的 `ZIKARON_TRACE_CAP_BYTES` 由它的 `[env]` 给)、`rust-toolchain.toml`、`Cargo.lock`;本案不改一字,改动只经来家侧再取重锁。五个 crate 同一份、同一个提交:它们彼此以 `../<名>` 引,型是同一个。来家的语料不入本家基底:这份快照的判据由来家自己的收敛闸守。本目录的 `Cargo.toml` 与本说明是本家写的接线档。

本快照不是根工作区成员(根 `Cargo.toml` 的 `exclude = ["vendor"]`);本家的 crate 要引它时以路径依赖引。核的依赖键名是 `zikaron-core`(码里 `zikaron_core`),与本家核 `eravon` 分开;读链层照原名引(`zikaron-anchor`、`zikaron-net`、`zikaron-together`、`zikaron-os`),只由本家的转出壳引:`eravon`(json、hexfmt、cryptox、tokens)、`eravon-net`、`eravon-together`、`eravon-chain`。产品名、环境变量名、比对字段表、系统代理的读法由壳登记。cargo 编 `vendor/` 下被引的 crate 时只读根工作区的配置,故根 `.cargo/config.toml` 另给一份 `ZIKARON_TRACE_CAP_BYTES` 与 `ZIKARON_LOOPBACK_ONLY`。

单独编与跑件测:把本目录拷到别处(本目录自带的 `Cargo.lock` 是来家整个工作区那一份,在此处起 cargo 会把它改写),在拷贝里 `cargo test --release -p zikaron -p zikaron-anchor -p zikaron-net -p zikaron-together -p zikaron-os`,环境带 `ZIKARON_LOOPBACK_ONLY=1`。

怎样重建:`git -C <zikaron-main> archive 84019c62314185d9f5691d777c56cc0015b2de62 crates/zikaron crates/zikaron-anchor crates/zikaron-net crates/zikaron-together crates/zikaron-os .cargo/config.toml rust-toolchain.toml Cargo.lock | tar -x -C <空目录>`,再放回本家写的这两档;`vendor/zikaron-crates` 与 `base/zikaron-crates` 两份逐字节同,逐档摘要记在 `BASE-LOCK.json` 的 `files`(`zikaron-crates/*` 各行),来源记在 `zikaronCrates` 节。
