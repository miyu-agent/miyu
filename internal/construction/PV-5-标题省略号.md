# PV-5　第一句话截过的末尾加省略号

## 为什么

会话还没起好标题时，头用第一句话当标题：核心存的 `preview`（`crates/miyu-store/src/index/row.rs`）是第一句话的第一行，截到 50 个字，但不加省略号。网页照写整句，看着像话说了一半（例：「请写一篇五千字…先认真想一」）。

## 怎么改

1. `row.rs` 多一个 `clipped`：`Row::see` 取第一句话（`said`）、`/goal` 的目标原文（`first_line`）时多取一个字，超过 `PREVIEW_CHARS`（50）个字的就是截过的，留 49 个字、去掉末尾空白、加「…」，总数仍不超过 50；没截的、正好 50 个字的原样。只看第一行：第一行完整、后面还有行的不算截过。
2. `said`、`first_line` 本身不变：`session.prompts`（`crates/miyu-endpoint/src/asked.rs`，网页的「问话跳转」，最多 100 个字）照旧不加。
3. 会话索引的结构版本 18 → 19（`crates/miyu-store/src/index.rs` 的 `VERSION`）：列没变，可 `preview` 是照日志算的派生内容，算法变了，照 LF-15（17）、RM-1（18）的惯例加一；旧的索引版本对不上，删掉照日志重建，以前存的不带省略号的 `preview` 跟着重算。

用到 `preview` 的地方都照索引里的那一格原样交，跟着带上省略号，不用另改：`session.list` 和 `sessions.changed` 的 `preview`（`list.rs`）、视图流 `view/branches` 的 `title`（`view/branches.rs`）、导出 Markdown 的标题（`export/markdown.rs`）、ACP 的会话列表（`crates/miyu-cli/src/acp/setup.rs`，没标题时用 `preview`）。现有测试里只有 `index/tests.rs` 断言截断结果（60 个「长」截成 50 个），跟着改成 49 个加「…」；`sessions_changed.rs` 断言的都是短句，不受影响。

## 蓝图

- `store/index.md`：「一行记什么」的 `preview` 一格写上截过的加「…」；版本说明改成 19；「守着它的」加 `index/tests/preview.rs`。
- `protocol.md`：`session.list` 的 `preview` 一句。
- `docs/{zh,en}/reference/sessions.md`：`preview` 一行。

## 不做什么

- `session.prompts` 的字不加省略号（不在这一步的范围，要加另开一步）。
- 内核起的标题照旧截到 50 个字、不加省略号（`kernel/session.md`「起标题」原有的规矩）。

## 验收

- 门禁全绿。
- 新测试 `crates/miyu-store/src/index/tests/preview.rs`：没截的、正好 50 个字的不加，51 个字的截到 49 个加「…」，只看第一行，截完末尾的空白先去掉，总数不超过 50；人说的第一句、`/goal` 的目标原文两条路都测。`index/tests.rs` 原有的一条跟着改。
- 先证明不修时会红：不改 `row.rs` 时这两条测试都红（.91 上 `cargo test -p miyu-store --lib index::tests`，23 过 2 红）。
