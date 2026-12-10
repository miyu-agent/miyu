## 施工单 PH-2：换策略快照以后，锚照旧用、加上新旧前缀的估算差

状态：做完，等合。

### 为什么

外部 PR #87 的另一半（原作者的提交「换策略快照以后照用上一次的实测」，作者信息不动）要解决的问题是真的：走压缩代理（billion-context）的会话，换了策略快照以后 `anchor()` 丢掉实测、退回整份本地估算，会多估十倍，每说一句压一次（真机会话 `01a256a2`，见 CT-3 补）。

可它的前提「换快照只差几千 token」不成立：策略快照里还有工具面，换预设会换，装卸带工具的包也会换（`kernel/session.md`「换策略快照」、`providers.md`「目录换代」），一次可能差上万。照旧锚不加差会少估，快满时不压，请求超出窗口被拒。

core1（2026-12-10）照方案 A 定：换快照时把新旧前缀的估算差记进日志，锚加上它。

### 改了什么

1. **记下差**（`crates/miyu-kernel/src/session/policy.rs`、`session/compaction/weigh.rs`）：`swap_policy` 换上新策略以前，`shift_to` 照现在的和新的组装器、同一段有效历史各组装一份，前缀（工具面、system、示范对话，新加的 `estimate::prefix`）的本地估算差、示范对话的条数差（`request.stable`）新的减旧的，写进内核记的那一条 `session.policy_changed`。图片、文件的价钱照会话的，没交限额的照 0（两份里的图一样多，差里抵掉）。
2. **事件多一格**（`crates/miyu-kernel/src/event/session.rs`）：`session.policy_changed` 的 `shift: {"tokens", "messages"}`，写在最后一格，以前的日志没有。账本查它只和 `policy` 一起出现（`shift comes only with policy`，`ledger.rs`）。
3. **锚加差**（`crates/miyu-kernel/src/estimate.rs`）：`anchor()` 倒着找锚时把碰到的每一条带 `policy` 的差加起来（`Anchor::shift`）；碰到没有 `shift` 的（以前的日志）照以前的规矩没有锚。`usage()`：用量 = 锚 + token 差（减成负的照 0）+ 之后新增的估算；锚盖住的那一截照条数差挪（前 `messages + 1 + 条数差` 条），挪到请求开头以前的整份估。
4. 原作者那条测试 `a_swapped_snapshot_keeps_the_anchor` 换成 `estimate/tests/shift.rs` 里的几条；`scenario/swap.rs` 记的那一条多了 `shift`（两份 system 一样长，差是 0）。

### 蓝图改哪几节

- `compaction.md` 第一条第 1 款（锚、锚盖住哪些、整份估的兜底）、第二条第 2 款「什么时候生效」。
- `kernel/session.md`「换策略快照」第 2、4 条。
- `kernel/events-bodies.md` 的 `session.policy_changed`：`shift` 一行，换快照时写哪几格。
- `docs/zh/reference/events.md`、`docs/en/reference/events.md`：提一句 `shift` 是核心自己估用量用的，界面不用读。
- 施工单 CT-3 末尾补一段，指到这里。

### 不做什么

- 差不乘校准倍数（`Scale`）：只是两份本地估算的差，和 core1 定的口径一样。
- 换快照那一刻已经在锚以后的几条消息，要是新快照把它们拼得不一样（例如行首的写法），这部分差不算进 `shift`：它们本来就照新的拼、本地估。
- 不往事件样本（`internal/designs/samples/events/`）里加换快照的一条：那份样本讲的是同一个会话，好几个测试照它的序号，现在也没有换快照的那一条。

### 验收

- `cargo test -p miyu-kernel --lib`：1406 过。新测试：
  - `estimate::tests::shift`：`the_anchor_carries_every_swap_after_it`、`a_swap_from_an_old_log_drops_the_anchor`、`a_larger_tool_face_raises_the_usage`、`a_smaller_tool_face_lowers_the_usage_but_not_below_zero`、`more_demos_move_what_the_anchor_covers`、`fewer_demos_move_what_the_anchor_covers_back`、`a_shift_before_the_start_estimates_the_whole`、`behind_a_compression_proxy_a_swap_stays_on_the_measure`。
  - `session::tests::scenario::swap_anchor`（真会话跑两轮，中间换快照）：`a_larger_prefix_raises_the_usage_after_a_swap`、`a_smaller_prefix_lowers_the_usage_after_a_swap`、`behind_a_compression_proxy_a_swap_stays_on_the_measure`、`added_demos_move_what_the_anchor_covers`、`a_restart_after_a_swap_keeps_the_shift`。
- 退回修复（`anchor()` 不加差、`usage()` 不挪不加，也就是 PR 原来的写法）：上面 13 条都红。改成以前「换快照就作废锚」的写法：压缩代理的场景和重启的那条红。
- `cargo xtask check` 全过。

### 风险

- 以前的日志里换过快照、还没再说完的会话，升级以后下一次请求仍照整份本地估算（和换快照以前的规矩一样），说完一次就有新锚。
- 每次换快照多组装一次请求（旧的那一份），只在回合开始换快照时有。
