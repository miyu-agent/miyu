## 施工单 CT-3：上下文用量按供应商报的实测起算

状态：做完，等合。

### 为什么

2026-12-09，主人的会话在压缩代理（billion-context，ACP）后面跑，网页右下角一直显示估算约 99.9%、压缩线 95%，每说一句就自动压一次，可供应商报的输入只有十万里头的一点零头。

查下来是内核取用量的规矩：锚那一截 `reported.max(本地估算)`，报的比估的少就取估的。压缩代理只把压过的内容发给供应商，报的是压后的大小；本地估算算的是压缩前的整段历史，两者差十倍，取大就把用量抬到线上。换了模型也一样：`anchor()` 和明细都按模型过滤，换过模型直接丢锚，退回整份本地估算。仓库的图纸和文档里也写着「报的比估的小取估的」「换了模型锚作废」。

项目主人（2026-12-09）：「可以，审计一下当前这个方案是否有其他潜在bug，如果没有则准备给原项目提交一个pr」。

### 改了什么

1. **锚只认报的数**（`crates/miyu-kernel/src/estimate.rs`）：`Anchor` 去掉 `model`，`anchor()` 不再按模型过滤，`reported` 取 `usage.context`（大于 0 的才用），没有再取四项之和；报 0 的不当锚，退到前一条。`usage()` 不再和本地估算取大：锚盖住的一截照报的实测，只把锚以后新增的那一截乘校准倍数加上去。
2. **明细照旧给锚**（`crates/miyu-kernel/src/session/limits/breakdown.rs`）：有锚就用，不再按模型对。
3. **端点摊块不摊掉对话**（`crates/miyu-endpoint/src/session_context.rs`）：实测比本地估的少得多时，有内容的叶子会被摊成 0；从最大的叶子让 1 回来，`used` 比有内容的叶子还少才补不全。
4. 测试：`estimate/tests.rs` 去掉 Anchor 的模型、加 `a_zero_usage_is_not_an_anchor`；`estimate/tests/usage.rs` 改成 `the_whole_request_is_estimated_without_an_anchor`，删掉换模型那一截；`session/tests/limits.rs` 的明细照旧有锚。

### 蓝图改哪几节

- `compaction.md` 第一条第 1、2 款：锚照供应商报的，不跨压缩、不跨辅助请求、不跨换策略快照；换过端点和模型照旧；报 0 的不当锚。
- `models.md` 轮换池限额、换模型两处：用量照最近一次实测起算。
- `protocol.md` 的 `session.context`：`used` 的口径，摊块时补 1 的规矩。
- `crates/miyu-session/src/route.rs`、`route/pool.rs` 的注释照同一个口径。

### 偏差（写清楚）

- 锚以后新增的那一截仍是本地估算，照校准倍数（1 到 3 倍）换算；压缩代理的缓存命中、压缩比例看不出来，只能估。
- 没有成功请求、报 0、换策略快照（system、工具面换了）的照整份本地估算；换策略这一条照旧，因为内容真的变了。
- 摊块时本地估算按 `used` 比例缩小，各块的相对大小不变，绝对值不再是真实的分块用量。

### 不做什么

- 不改 `Scale` 的校准办法（CT-2 定的），不改压缩线（窗口 × N%）。
- 不改端点以外读 `used` 的地方（压缩判定、视图、被动压缩照旧）。

### 验收

- `cargo test -p miyu-kernel -p miyu-endpoint -p miyu-session`：1398 通过（`miyu-extract` 先 `cargo build -p miyu-extract`）。
- 真机：会话 `01a2560e` 的 `session.context` 从 `estimated`、998675 变成 `measured`、锚 105919；换模型以后仍是 `measured`。
- 手写变异：把锚的实测改回取大、把报 0 也当锚、把摊块补 1 去掉，测试都红。

### 风险

- 供应商真报少了（例如只报新增部分）时，用量会长期偏低，压缩被推迟；有被动压缩（供应商报超长）兜底。
- 压缩代理后面各块大小不再准确，网页的明细只作比例参考。

## 补：换策略快照不再丢锚

2026-12-09 真机（会话 `01a256a2`）：18:44 重装 `billion-context` 包，工具面和 system 变了，`session.policy_changed` 带 `policy`；`anchor()` 从那一行往回 `take_while`，把 18:41 那条实测 63,694 的调用也挡掉，退回整份本地估算 1,079,855（108%）。于是又「每句一压」，请求还被压缩代理判成退化。

- 去掉 `anchor()` 里按策略快照截断的那一段：system、示范对话变了，实测也只差几千；本地整段估算高十倍以上，丢了实测反而更糟。
- 蓝图 `internal/blueprint/compaction.md` 第一条第 1 款、第十一条跟着改。
- 测试 `a_swapped_snapshot_keeps_the_anchor` 替换原来的 `…drops_the_anchor_until_the_next_call`。
- 真机：同一会话 `session.context` 变成 `measured`、锚 63,694、used 65,853；`cargo test -p miyu-kernel --lib` 1390 通过。

## 再补：换快照加上前缀差（施工 PH-2）

上面那一补的前提「实测也只差几千」不成立：策略快照里还有工具面，换预设、装卸带工具的包都会换，一次可能差上万 token，照旧锚会少估。PH-2 改成：换快照时记下新旧前缀的估算差和示范对话的条数差（`session.policy_changed` 的 `shift`），锚照旧用、加上这个差；以前的日志没有差的照旧作废锚。测试 `a_swapped_snapshot_keeps_the_anchor` 换成 `estimate/tests/shift.rs` 里的几条，见施工单 [PH-2](PH-2-换快照的锚.md)。
