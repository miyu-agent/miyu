# VL-4　关掉沙盒的场所会话照主人自己的会话用

状态：已完成（2026-12-17），待验收。

## 目的

项目主人 12-17 定（经 core1 转）：软件包的直播间会话这类关起来的场所会话（清单声明了 `[connection] sessions` 和这个平台上的 `owner`），桥把它的沙盒开关关掉以后，要像主人自己的会话一样用：权限放开、派得了子代理、主人在头上能直接操作它处理问题。核心不认识任何一个包或平台，全照清单声明和已有的沙盒开关（SEC-10）走。

1. 人的头在关着、沙盒开关这一刻关着、平台声明了主人的场所会话里，和 VL-1 主人本人的场所会话一样：说话、命令、命令目录、打断、重做撤销、改名、置顶、删、导出、换配置都成；说的话照桥报那个主人的样子记（外部身份带 `owner`）。列表那一项跟着开关写不写 `operable`，桥换开关推一条 `sessions.changed`。开关开回来照旧只读。
2. 造的时候关掉了沙盒的场所会话派得了子代理：工具面有 `subagent`、`send_message`；不可信的那一轮（开关后来开回来、群友叫的）派不了、也给子代理留不了言。子会话照父会话的场所、关着，沙盒开关照派出去那一刻的。

## 蓝图改哪几节

- `venues.md`：「是什么」的沙盒开关一条；「在哪」加 `venues/operable.rs`、`tests/venue_operable.rs`；「主人的头在场所会话里」改成两种会话（没关起来的、关着但开关关着的），第 4 条 `operable` 照索引那一行；「`venue.session`」`sandbox` 一行补列表、子代理；「起草时定的」加一条、改 SEC-10 那一条的「派不了子代理」。
- `agents.md`：第一条第 1 条子会话照抄开关、第 5 条改成本机或造的时候关掉沙盒的场所会话、第 6 条 `send_message` 照范围 `tree`；「守着它的」加 `spawn/venue.rs`。
- `kernel/session.md`：「这一轮谁叫的」第 7 条补子代理照派出去那一刻的开关；「换场所会话的沙盒开关」第 1 条同。
- `session/tools.md`：工具面那一段，范围 `tree`。`session/guard.md`：第四条末补碰子代理的那一道、给人看的字加一行。`tools/interface.md`：`scope` 多 `tree`、`spawn` 的意思。`tools/send_message.md` 范围。
- `protocol.md`：`session.list` 的 `operable`、「关着的场所会话只给桥」、「会话列表的推送」换开关也推。
- `store/index.md`：一行多 `confined`、`unsandboxed`，版本 20。
- 设计 `64-工具职能.md` 第五节范围表加 `tree`。
- 用户文档：`guide/automation.md` 子代理那一句、`guide/extending.md` 的 `Scope`；参考 `reference/sessions.md`（`operable`）、`reference/venues.md`（沙盒开关、主人的头）、`reference/extensions.md`（`scope`）；作者文档 `dev/extensions.md`、`dev/scripts-skills.md` 的 `scope`。中英两份。
- 登记簿（设计 26 第十节）加 `core/permissions/no-subagents.txt`，`send_message.json` 换指纹（只改了不发给模型的 `scope`），`cargo xtask prompts` 重新生成。

## 定下的（技术细节，照推荐定）

1. 开关这一刻关没关，照会话列表索引那一行算：一行多两格 `confined`（`session.created` 的）、`unsandboxed`（`session.created` 的 `sandbox`，被带 `sandbox` 的 `session.policy_changed` 盖掉，撤掉的回合里的也算，同内核的 `Reference`），表的版本 19 → 20，旧表照「结构变了删掉重建」。列表照它写 `operable`，不再读日志第一条；第 4 道和 `as_owner` 照 `list::one` 补到日志末尾的那一行读（只在关着、平台声明了主人时读），没载入的会话也对，不整份读日志。
2. 推送：会话报「变了」的事件里加上带 `sandbox` 的 `session.policy_changed`（`actor/listing.rs`），那一项照索引重算。
3. 第 4 道（`sessions/confined.rs` 的 `reachable`）：人的头（没有包的连接）另外碰得到这种会话，读写都放行；扩展照旧（`reaches` 不变，`tool.after` 收件人不变）。`schedule.add` 的 `target.session` 照同一道，跟着放开。
4. 说话记成谁：照旧经 `speaker`，关着的会话里是外部身份带 `owner`、`role` 是 `member`、不带 `trusted`。不另造身份。
5. 工具面：`Site` 多一格 `unsandboxed`（造的时候的），`Agents::allowed` 是「本机，或者造的时候关掉了沙盒」且没到深度上限；造会话、`session.tools` 预览、载入后重筛（`Refresh` 多同一格，照 `session.created` 读）都照它。`send_message` 的范围从 `local` 改成新的 `tree`（本机的，和造的时候关掉了沙盒的场所会话）：父会话接着给子代理留言、子代理给父会话留言要它；这种会话没有列会话的端口，发给别的会话照旧 `not-here`。`todowrite`、`session_usage`、`sessions`、`ask_user` 不放宽。
6. 派的时候挡：权限策略里关着的会话、这一轮不可信时（`Guard::judge` 的 `confined` 只在不可信时有），`subagent` 和 `to` 是任务编号的 `send_message` 拒，写给她一句新的 `core/permissions/no-subagents.txt`（`Subagents can't be started or messaged in this chat right now.`，o200k 14 个）。原有的几句都不合：`no-commands` 说的是命令，`send_message/not-here` 说的是别的会话。不进策略快照，同 `no-commands.txt`。给人看的是 `core/permissions/no-subagents`。
7. 子会话：`Child` 多一格 `unsandboxed`，照派出去那一刻内核的开关（`Inherit` 带 `!Session::sandboxed()`），记进子会话 `session.created` 的 `sandbox`。主人叫的可信一轮在开关开着时派的，子会话照记开着。子会话一直照它跑，父会话之后换开关不追溯。到了深度上限的子会话没有 `subagent`，照样有 `send_message`。
8. 子会话挂在父会话下面：`venue.session` 的 `find`、`venue.sessions` 只找主会话（`row.parent.is_none()`，原来就是）；会话列表、删父会话连子会话、收没派成的空子会话都照会话树走，不看场所，不用改。桥碰子会话照它的场所，人的头照上面第 3 条。

## 不做什么

- 不做带原因的打断；不改记忆「谁在听」（关着的会话照旧是场所听众）；清单不加新格；不做旧兼容（旧索引照版本号重建）。
- 头在场所会话里的 `!` 命令照旧 `shell_not_allowed`，`cwd` 照旧只给本机会话；沙盒开关照旧只有接这个平台的桥写得了。

## 验收

- `cargo test -p miyu-endpoint --test all -- venue_operable`：桥造关着、关掉沙盒的直播间会话；人的头说话记成外部身份带 `owner`，`/clear`、命令目录、换上下文上限、改名都成，写 `sandbox` 回 `needs_approval`，`shell` 回 `shell_not_allowed`，列表写 `operable`；桥开回开关，推一条不带 `operable` 的，人的头说话、命令、删都 `session_not_found`；再关掉，推一条带 `operable` 的，删得了。没声明主人的平台关了开关，说话、命令、删照旧 `session_not_found`。
- `cargo test -p miyu-session --test all -- spawn::venue audit_tool_scope tool_scope spawn`：造的时候关掉沙盒的群有 `subagent`、`send_message`，没有本机才有的四件；群友叫的一轮派得出去，子会话关着、关掉沙盒、第 1 层；子会话再派是第 2 层，到了上限的只剩 `send_message`；开着沙盒造的群两件都没有；开关开回来、载入以后工具面照旧，群友叫的一轮派子代理、留言都拒、什么都没交出去，主人叫的一轮照派、子会话开着沙盒。
- `cargo test -p miyu-store --lib index`：一行的两格照日志来回换，写进表里读得回来。
- 退回看见红（各退一处，其余不动）：`reachable` 不认这种会话、`as_owner` 不看开关时端点那条红；推送不看 `sandbox` 时端点那条等不到推送红；`Agents::allowed` 只认本机、`send_message` 照旧 `local` 时 `spawn::venue` 第一、三条红；权限策略不挡时第三条红；`Inherit` 不带开关时第一条红；`Row::see` 不看 `sandbox` 时索引那条红。
- `cargo xtask check` 全过。

## 风险

- 子会话照父会话的场所：场所专用的工具（平台的发消息工具这类）子会话也有，子代理发得到这个场所。原来的规矩，这一步没改。
- 第 4 道对这种会话多读一次索引那一行和日志末尾多出来的一截：只在人的头、关着、平台声明了主人时读。
- 开关换了以后，已经在跑的子会话照它造的时候的开关继续跑（主人定的「已经交出去的不追溯」）；要收住的，从头上停掉它或者删父会话。
