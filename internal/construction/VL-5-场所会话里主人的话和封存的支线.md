# VL-5　场所会话里主人的话和封存的支线

状态：已完成（2026-12-17），待验收。

## 目的

VL-4 被别的会话实际用起来以后找出的几处，2026-12-17 主会话定。

1. 主人从终端、网页往群会话（关着、沙盒开关关着的直播间这类）里说的话，她看到的是一行写明主人说的群聊记录，不再是夹在一行行 `[12:00] 观众A [msg=1]: …` 中间、分不出是谁说的原文。
2. 桥照 `session.fork {seal_after: 1}` 分出来、跑完就封存的支线，会话列表里不再写 `operable`：封存了什么都发不进。
3. 场所会话里敲 `/todo` 回 `unknown_command`：查下来是 12-09 的提交（`refactor(core): remove todowrite tool and /todo command …`）连 `todowrite`、`/todo`、`base-todowrite` 一起撤了，哪种会话都没有。照「功能不在就改文档」，还说它们在的蓝图、注释、用户文档改成如实，行为不动。
4. `venues.md`「主人的头在场所会话里」第 5 条改写：开关开回来以后人的头说话照常回 `session_not_found`，`venue_session` 只出在第 4 道放过去以后、`as_owner` 判以前开关刚好开回来的那一刻。

## 蓝图改哪几节

- `kernel/request.md`：「在哪」的 `group.rs` 一行加 `group/owner.rs`；「群里的一行」加一条没有平台消息的主人那一句；「守着它的」加 `group/owner/tests.rs`。
- `venues.md`：「在哪」VL-4 那一行补 VL-5 的测试；「主人的头在场所会话里」第 1 条补请求里的写法、第 4 条封存了的不写、第 5 条改写；「起草时定的」加一条。
- `protocol.md`：`session.list` 第 1 条封存了的不写 `operable`；「会话列表的推送」第 3 条支线封存；`command.run` 第 1、11、14 条和 `command.catalog`（`/todo` 撤掉了）。
- `store/index.md`：一行多 `sealed`，版本 21；「守着它的」加 `index/tests/sealed.rs`。
- 还说 `/todo`、`todowrite` 在的：`slash.md`、`packages.md`、`kernel/events-bodies.md`、`tools/interface.md`、`compaction.md`、`memory.md`、`perf.md`、`session/tools.md`、`agents.md`、`cli/acp.md` 里的那几句，内核为读旧日志留着的照写明是为旧日志留的。设计文档是当时的记录，不改。
- 用户文档（中英两份）：参考 `sessions.md`（封存的不带 `operable`）、`venues.md`（主人那一句在群里是一行；开关开回来写的方法回 `session_not_found`）；`/todo`、`todowrite` 的几页（`guide/commands.md`、`editors.md`、`sessions.md`、`tools.md`、`packages.md`，`reference/packages.md`、`extensions.md`，`dev/extensions.md`）。

## 定下的（技术细节，照推荐定）

1. 只认 `by` 是带 `owner` 的外部身份、`command` 是空的、不是 `!` 命令的。照字面「带 `owner` 的外部身份」会改旧请求：群里的主人经桥跑命令模板、MCP 提示词、点名技能，记成同样的 `by`、带 `command`、没有 `venue`（`commands/templates.rs`、`skills.rs` 的 `Command::Typed`），VL-4 以前就有。主会话同一天定照推荐加 `command` 为空这一条。别的 `by`（定时、别的 harness、别的会话、子代理、不是主人的外部身份、本人）照旧走原来那条路，一个字节不变。
2. 发的人照一般一行没有名字、看不到身份的写法（`group.rs` 的 `named`，原 `sender` 拆出来共用）：转义过的平台身份加 ` (owner)`；内容照一般一行（`text_of` 拆出来共用）；行首另一个 `head::unnumbered`。
3. 「封存了」照索引那一行：多一格 `sealed`（`session.sealed` 来了就是），版本 20 → 21，旧表照版本重建；列表的 `operable` 照它，不读日志。第 4 道、`operator` 不改：内核本来就拒，人的头发给封存了的支线回 `session_sealed`，不误导。
4. 推送不改：`session.sealed` 和那一轮的 `turn.ended` 同一批（`kernel/session/seal.rs`），`turn.ended` 本来就让会话报「变了」，那一次推送照补好的索引写，就不带 `operable` 了；端点测试断言这一条推送。

## 不做什么

- 认行首的 `starts`（截模型编的下一轮）不认没有编号的那一行：模型编下一轮照一般一行的样子编，不扩这一道。
- 判官看的记录、群聊近况只收带 `venue` 的话，主人那一句不进，照旧。
- 不补一个假的平台编号，不另造身份，不改协议。`/todo`、`todowrite` 不加回来。

## 验收

- `cargo test -p miyu-assemble --lib group::`：`group::owner::tests` 五条（没有编号的一行和会话的时区、图片接在后面和只有图的、转义和 4096 字节截断、夹在一般一行中间那几行一字不差、带 `command` 的主人和别的 `by` 与不在群里渲染的一字不差），原有的群里一行的测试照旧绿。
- `cargo test -p miyu-store --lib index`：`index::tests::sealed`。
- `cargo test -p miyu-endpoint --test all -- venue_operable`：人的头说的那一句在下一次请求里是 `[时:分] live:owner (owner): 在吗`；桥分出的支线跑完一轮封存，推一条不带 `operable` 的，再发回 `session_sealed`，列表里父会话照旧 `operable`、支线带 `parent`、不写 `operable`。
- 退回看见红：`render.rs` 不走主人那一行时组装的四条、端点第一条红；`operable` 不看 `sealed` 时端点第三条等不到推送红；`Row::see` 不看 `session.sealed` 时索引那条红。
- `cargo xtask check` 全过。

## 风险

- 桥写 `as` 不写 `venue`、`as` 是主人的那一句，以前照原文，现在成了这一行：协议一直允许 `venue` 不写，接入QQ、直播间、语音助手三个桥发话一律带 `venue`（各自仓库的 `session.send` 那一处），主会话定接受这一处旧日志可能变。
- 索引版本加一，升级后头一次列会话照日志重建整张表，同以前每次加列。
