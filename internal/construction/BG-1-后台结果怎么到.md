## 施工单 BG-1：后台结果怎么到

状态：做了（2026-12-17），等合。项目主人 2026-12-17 定：照 LiteMiyu 的做法做，不用真模型重测，不往提示词里加任何教法。

### 目的

1. 放到后台的命令、派出去的子代理，启动时那一句写明结果怎么到：作为一条消息送来，这一轮结束了就另开一轮，在那以前答的话后面还跟着那一轮。她不再用 `sleep`、`jobs` 反复查看跑完没有，也不在上一级干等。
2. 子代理自己放到后台的命令还没结束时，不向父会话交报告。以前它这一轮结束就交，命令结束后它再答的那一轮不再向上报，最终结果到不了父会话；新启动句在子代理里说「后面还跟着那一轮」，这一条是那句话属实的前提，所以两样一起上。

### 依据

- LiteMiyu 的实测（deepseek flash，只改这两句、不加教法）：后台构建那道题的 `sleep` 轮询，各 20 次，106 步降到 49 步；派子代理那道题上一级白等，各 8 次，95 步降到 42 步。
- Miyu 上没有重测（项目主人 2026-12-17 定）。
- 交报告的时机照 LiteMiyu 的「甲法」：交报告的条件加一条「它自己的后台命令都结束了」。

### 蓝图改哪几节

1. `agents.md`：第一条第 3 条（调用返回写明报告怎么到）；第二条第 2 条（还有没结束的后台命令先不报，不叫醒的结束落了盘就报，不结束的命令一直扣着报告的代价）；第四条第 1 条（`started.txt` 写明结果怎么到）、第 6 条（子会话里的服务扣着报告）；「守着它的」。
2. `kernel/session.md`「向上回报」第 2 条（条件加账本的 `running_commands` 是空的）、第 4 条（不叫醒的四种结束落了盘就报，叫醒的等那一轮结束）；「守着它的」。
3. `tools/shell.md`、`tools/subagent.md`「样子」那两行原文；`internal/designs/samples/events/tool.result.jsonl` 的 102、103 号。
4. 登记簿（`26-提示词.md` 第十节）两行：token、为什么改、指纹；`prompts.md` 重出。

### 改了什么

1. 两句启动句（照 LiteMiyu 的原文，中间的分号照 `26-提示词.md` 的文风规矩改成句号）：
   - `shell/started.txt`：`Started {job} in the background. When it ends, its exit code and output arrive as a message, which starts a new turn if this turn has ended. A reply given before then is followed by that turn.`（o200k 43，改前 19；去掉了看输出的路那一句）
   - `agent/started.txt`：`Started subagent {job}: "{title}". When it finishes, its report arrives as a message, which starts a new turn if this turn has ended. A reply given before then is followed by that turn.`（o200k 44，改前 11）
   - `started-watch.txt`、`started-watch-endless.txt`、工具说明、`core/jobs/*.txt` 不改。别的句子一句不加。
2. 内核 `Duty::due`（`crates/miyu-kernel/src/session/report.rs`）：欠着、闲着、最近结束的那一轮不是被打断或重启打断、自己派的子代理都报过了，再加自己放到后台的命令都结束了（`Ledger::running_commands()` 是空的）。
   - 命令结束叫醒它（自己退出、到时、太大、太吵、人停的）：开的那一轮结束时照常判，报那一轮最后说的话。
   - 命令结束不叫醒它（它自己用 `jobs` 停的、撤销停的、载入补 `aborted` 的）：`job.reported` 落了盘走「落了盘」里的 `report_up`，闲着就报最近结束的那一轮的话。载入补的 `aborted` 由载入交回的 `Append` 落盘，同一条路。
   - 重启停的（`restarted`）：收到过「要重启了」照旧不交；再载入时照日志走一遍算出该报，当它报过了，交回的 `Recall` 后面再交一次。
   - 三条路（`session.rs` 的「落了盘」、`session/load.rs` 的收尾、`session/load/loader.rs` 的一条条过）用的都是同一个 `due`，不用补调用。
3. 父会话那一侧不改：子代理没报之前，账本的 `waiting_children`、`running_jobs` 照「在跑」算，`jobs list` 列为在跑，「空了」不成立，`miyu ask` 照事件流数没报的子代理接着等。

### 不做什么

- 不为不结束的命令（起服务、没有时限的监视）加参数、标记、超时：报告一直扣着，到命令结束、到最长运行时间（`jobs.max_running`）被停，或者父会话停掉它（报 `stopped`）为止。蓝图照实写了这个代价。
- 主会话不受影响：它什么都不欠。
- 不改「空了」（`vacant()`）：后台命令照旧不算。

### 验收

1. 内核新测试 `crates/miyu-kernel/src/session/tests/scenario/upward_commands.rs` 6 条：交代那一轮放了后台命令、说完了不报；命令自己结束叫醒的那一轮结束时报那一轮的话、载入再交同一份；监视的命令出的行叫醒的那一轮结束时命令还在跑不报；她自己停的、撤销停的、载入补 `aborted` 的当场报最近那一轮的话、不开轮；重启停的这时不交、再载入时交一次。
2. 先红：没改 `due` 时 6 条全红（交代那一轮一结束就报了）。
3. 启动句的测试跟着改：`miyu-basesystem` 的 `background.rs`、`subagent.rs`，`miyu-session` 的 `spawn.rs`、`spawn/depth.rs`、`spawn/pool.rs`、`fork_subagent.rs`。
4. `cargo test -p miyu-kernel`、`-p miyu-basesystem`、`-p miyu-session`、`-p xtask`，`cargo clippy --workspace --all-targets -- -D warnings`，`cargo xtask check` 全过。

### 风险

- 子代理里起了服务又没停的，父会话会一直等到最长运行时间（默认不限）或者人去停。这是选定的代价，LiteMiyu 同样如此。
- 启动句变长，每次放到后台、派子代理的工具结果多 24、33 个 token（o200k）。
