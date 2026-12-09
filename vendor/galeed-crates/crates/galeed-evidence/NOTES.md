# K3 · NOTES(courtevidence/2 留给实现的选择,逐条)

法文本 `base/docs/courtevidence-v2.md` 是判据的散文,冻结核(§8.5,`evidence2-py/`)是判据;本档只记法与 `HARNESS-EVIDENCE2.md` 没有定、由本实现定的读法。验收形:收敛闸 K3 半(`compare-evidence2.py`,`GEV2_CANDIDATE` 指 `gev2`)零分歧零预测偏差。`courtevidence/1` 的法文、核与语料留在基底里,只由基底完整性闸核摘要。

1. **`canonical(b)` 与 `subjectRef` 取 K1**。§2.3 第一步是 `galeed::json::accept`(§3.5 六测,八枚 token),`subjectRef` 是 `galeed::body::subject_ref`(galeed/1 §6.3 的表);本 crate 不另写正典器与主题表。
2. **§2.1 两种字面一套文法**。`spec` 收 `SPECS_READ` 里的两枚(`courtevidence/2`、`courtevidence/1`),判序与文法一字不分;摘要是字节的 sha256,只换字面即两串字节两枚摘要。写清单只写 `SPEC`(`courtevidence/1`)。
3. **§3.2 的 Bech32 自写在本 crate**。人读部分 `age1pq`,分隔符是第七个字符(串里最后一个 `1`,字母表里没有 `1`),其后 1,952 个字符;BIP-173 校验(常数 1)算在 `age1pq` 的展开上;前 1,946 个字符换成 1,216 字节加两位零填充;全小写、每个字符不过 U+007E。离形一律 `E_RECIPIENT`。`recipient_key` 答那 1,216 字节,§3.2 的谓词与加密前的可用一判共用它。
4. **加密前的可用一判**(`usable`,§3.3)。形外答 `recipient-form`;形内而不可用两种:封装钥(前 1,184 字节)的前 1,152 字节照 ByteEncode12 读出 768 个十二位整数(每字节、每整数低位在先),有一个不小于 3,329 即 `modulus`;末 32 字节是 X25519 小阶点即 `small-order`(以全零共享秘密为判:0、1、两个八阶点、p − 1、p、p + 1 七种拼法,最高位去掉后比,一个不多一个不少)。三种都在交 `cryptox` 之前响亮地拒,什么也不加密、不写。库在解析或加密时自己拒的两条路接成具名的拒(`age-recipient-refused`、`age-encrypt-failed`),不中止。
5. **加密**:age v1,`cryptox` 的外壳只有 `mlkem768x25519` 一型(库的 `legacy` 特性不编进来,对 X25519 收件钥加密在产品里写不出来);一份密文只给挑出的那一把收件钥裹文件钥,二进制形;出品人不给自己留段。
6. **`gev2` 在契约四命令外另有三条产品自证命令**:`age-roundtrip`、`age-decrypt`、`age-encrypt`(先例是 `gl1 kit`)。§8.1 说 §3 除收件钥的形外不入语料,往返与互通是生产者自己的测;契约外的其余命令名仍是误用。
7. **HARNESS 面**:`recipient-check` 的参数装不成 UTF-8 时必含 0x7E 以上的字节,答 `E_RECIPIENT`,不算误用;文件过十六 MiB 即误用;stdout 写不出退 2。`recipient-check` 只答形,不答可用。
8. **旧密文永不重新加密**:本 crate 没有换收件钥重加密的 API。
9. **`build` 只写字节**:清单的正典字节由 K1 写法产出;写出的字节成不成清单由 `check` 判,`build` 不替调用者判。
10. **挑收件钥读审计输入**:`pick(&Value)` 读不成即 `unread`;`pick_of(&Input)` 的绑定取报告 `anchored` 行所指、`entryType` 为 `keybinding` 的携带条目,`recipientForm` 照 §3.2 现判(布尔;带 `courtevidence/1` 收件钥的绑定即假,照样占它的位置)。§4.2 洞:`SEQ_GAP`,或 `missing`/`unproven` 行的 hash 不是任何账本条目、`MALFORMED`、`EXCLUDED` 行的 `entry_id`;只由 VOID 携带的后续绑定不造洞。`gap` 的答面带 `holes`(补扫什么),契约答形不带。
11. **文件项第五员 `zikaron`**:恰四员,判序在 `mediaType` 之后;`_md` 键在封闭表里照该表的拒名拒,字符集从不出场。
12. **生产者义务各一处**:`FileItem` 的摘要与长度只由 `FileItem::listed` 从所列字节算;文件名一判 `file_name`,加文件那一刻判;`usable` 判收件钥可用,发绑定前与加密时同调(命令行、门、桌面都调它);`seal` 只加密给挑出的 `Binding`,清单项列明文,拒即什么都不加密、不回落明文。
13. **`gev2 pick-recipient <audit.json>` 一参**:读得到的档一律有答;读不到的路径是误用。
