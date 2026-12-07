## 确认和提问

### 是什么

派一个调用之前，内核先把它交给执行前的链（权限策略和各扩展的守卫）判：放行、拒绝，或者要问人。要问人的，这个调用停下来，等人确认；等到配置的时限还没人确认，内核替人拒绝（施工 CD-1）。在跑的调用也能问人一组题，等人回答，回答落了盘交给它。扩展驱动在一次请求进行中也能请内核问人（施工 ACP-8，下面「驱动问的确认」）：同一种请求和决定，不对着调用。

这一页写链的结论、确认、到时没人确认、提问，和在等的调用遇上来了一句话、打断、收紧成只读、重启、崩了时怎么了结。会话别的部分在 `session.md`，账本怎么查这几种事件在 `history.md`。

### 在哪

| 代码 | 管什么 |
|---|---|
| `crates/miyu-kernel/src/session/approval.rs` | 链的结论；人的确认；到时没人确认（施工 CD-1） |
| `crates/miyu-kernel/src/session/nested/asking.rs` | 脚本里调的要人确认：问不问、一父一问、人的回答（施工 M-7 上）；到时没人确认（施工 CD-1） |
| `crates/miyu-session/src/actor/back.rs`、`actor/model.rs`、`settings.rs` 的 `ConfirmSettings`（施工 CD-1） | 执行器那一半：回合开始照配置 `permission.confirm.timeout` 交等多久；照内核交出的截止时刻起定时的任务，到时交回，带上编进程序的那一句 |
| `crates/miyu-kernel/src/session/driver_ask.rs`（施工 ACP-8） | 驱动问的确认：问不问得了、记请求、人的回答、到时没人确认、请求有了结局时了结；回驱动的话落了盘再交 |
| `crates/miyu-session/src/driver_ask.rs`、`actor/driver_asks.rs`、`route/extension/approve.rs`（施工 ACP-8） | 执行器那一半：`driver.approve` 的参数读成内核的输入和 `detail`，结论写回给驱动；辅助请求的当场拒（问着时停表的那一截随施工 TO-2 去掉了：执行器不再计时） |
| `crates/miyu-kernel/src/session/grants.rs` | 本会话放行过的规则：每追加一条记一次，交给链（施工 D-1） |
| `crates/miyu-kernel/src/session/question.rs` | 在跑的调用问人；人的回答；来了一句话，在等人的作废 |
| `crates/miyu-kernel/src/session/step.rs` | 每个调用走到了哪 |
| `crates/miyu-kernel/src/session/tools.rs` | 交给链、允许了派、答完了交回答；打断、插话、收紧成只读时补结果 |
| `crates/miyu-kernel/src/session/input.rs` | `Verdict`、`Answer` |
| `crates/miyu-kernel/src/event/tool.rs`、`event/question.rs` | 请求、决定、题目、回答；回答对不对得上题目（`fits`） |
| `resources/core/tool-results/` | 给模型看的七句 |
| `resources/core/human/{zh,en,ja}.json` | 这七句给人看的说法 |

### 对外的样子

**链的结论**（`Input::ToolGuarded { at, call_id, verdict }` 的 `Verdict`）：几个守卫合起来，最严者胜，由执行器合好交回；守卫超时的按拒绝交回。链上先是权限策略（`session/guard.md`），它没拒绝的再问挂在这次调用上的扩展守卫（施工 HK-1，`extensions.md`「工具调用前的守卫」）：扩展拒绝的 `Deny` 的 `module` 是那个包、那一句套 `core/guard/blocked.txt`；策略放行、扩展要问人的 `Ask` 的 `module` 是那个包、不提规则。内核不管有几个守卫、谁先答：结论照旧只收这一步里在 `Guarding` 的调用的。

| 结论 | 带着 |
|---|---|
| `Allow` | — |
| `Deny { module, text, human }` | 哪个模块拒的；写给模型的那一句；给人看的说法，模块没交的是空的 |
| `Ask { module, access, rule, detail }` | 哪个模块问的；要的是哪一类访问（`read`、`write`、`execute`、`network`、`outbound`、`venue`、`install`，不认识的原样留着；`venue` 权限策略从不问人，`install` 完全放开每次都问、不提规则，施工 LV-1）；提的放行规则，没提就没有；给头看的为什么要问。`rule`、`detail` 是 JSON，内核原样记，不看里面 |

**回答**（`Command::Answer { call_id, answer }`，`session.answer`）：

| 回答 | 带着 |
|---|---|
| `Answer::Approval { decision, reason }` | 选了哪一项：`once` 允许这一次、`session` 本会话都允许、`workspace` 这个工作区以后都允许、`deny` 拒绝，不认识的原样留着；拒绝的理由，只有拒绝能带 |
| `Answer::Questions(回答)` | 照题目的先后一道一条：`Response { picked, text, notes }`，选了哪几项（写选项的标题）、自己写的、补的一句备注（施工 D-2）。`picked`、`text` 都没有的，这道没答 |

**题目**（`Input::ToolAsks { at, call_id, questions }`）：一组题，照先后，几道都行。一道题 `Question { header, question, options, multiple }`：顶上标签里的短名字（可以不写）、问的话、几个选项（`Choice { label, description, preview }`，一行标题、一行说明、一段文字画，后两样可以不写；选项可以一个都没有）、能不能多选。施工 D-2 起会问的工具是 `ask_user`（`tools/ask_user.md`）。

**动作**：`GuardTool { call_id, name, args, cwd, permission }` 交给链；`RunTool { call_id, name, args, cwd, permission, asked }` 派去跑，带着派出去那一刻实际生效的那一级（施工 5-4 上）；`AnswerTool { call_id, answers }` 把回答交给在等的调用；`CancelTool { call_id }` 叫停（`session.md`）；`ExpireApproval { at, call_id, nested }` 到 `at` 这一刻还没人确认就交回到时了（施工 CD-1）。

**等多久、到时了**（施工 CD-1）：`Input::TurnStartHooksDone` 多一格 `confirm_ms`，这一轮等人确认最多等多少毫秒，没有的一直等；`Input::ApprovalExpired { at, call_id, nested, text, human }`，到时了：哪一次调用（脚本里调的带序号），写给模型的那一句和给人看的说法，执行器交。

**事件**：

| 事件 | `body` | `by` | `cause` |
|---|---|---|---|
| `tool.approval_requested` | `call_id`、`access`、`rule`、`detail`（后两样没有就不写）；`expires_at`，到这一刻没人确认就自动拒（这一轮配了等多久才有，施工 CD-1） | 问的模块 | 回合的 |
| `tool.approval_decided` | `call_id`、`decision`、`reason`（拒绝时写了才有） | 回答的人；到时没人确认的是内核（`deny`，施工 CD-1） | 回答的命令；到时没人确认的是回合的 |
| `question.asked` | `call_id`、`questions` | 那次调用 | 回合的 |
| `question.answered` | `call_id`、`answers` | 回答的人 | 回答的命令 |

**一个调用走到了哪**（`step::State`）：

| 状态 | 是什么 | 归哪一类 |
|---|---|---|
| `Waiting` | 还没轮到 | 没跑过 |
| `Guarding` | 交给了链，等结论 | 没跑过 |
| `Asking` | 链说要问人，等人确认 | 没跑过；等人 |
| `Approved { decided }` | 人允许了，等那条决定落盘 | 没跑过 |
| `Running` | 派出去了，等结果 | 在跑 |
| `Questioning` | 跑着的时候问了人，等人回答 | 在跑；等人 |
| `Answered { answered }` | 人答完了，等那条回答落盘 | 在跑 |
| `Done` | 有了结果 | — |

过链的、等人的、允许了还没派的、问着人的，都和在跑的一样占着位置（`session.md`「调工具」第 4 条）。请人确认过的，调用上记着请求要的那一类访问、提没提规则。

### 怎么走

**执行前的链**：

1. 每个调用轮到时都先过链，完全放开时也过：出 `GuardTool`，带上工具名、修正过的参数、这一轮的工作目录、实际生效的那一级。调用到 `Guarding`。
2. 结论只收这一步里在 `Guarding` 的调用的；别的不理：被打断、跳过、拦下以后迟到的，已经在跑的，没有这个调用的。
3. `Allow`：调用到 `Running`，当场出 `RunTool`，不记事件。
4. `Deny`：记一条 `denied` 的结果：`by` 是拒绝的模块，`cause` 是回合的，内容是模块写的那一句，说法是模块交的。
5. `Ask`，照这个先后判：
   1. 策略里没人能确认（`attended` 是假的）：不记请求，记一条 `denied` 的结果，`by` 是内核，那一句是 `unattended`。
   2. 实际生效的是只读，要的是写入（`write`，或者不认识的）：不记请求，记一条 `denied`，`by` 是内核，`read-only`。
   3. 别的：记一条 `tool.approval_requested`，调用到 `Asking`，停下来等人。这一轮配了等多久的（`confirm_ms`），请求写上截止的时刻 `expires_at`（记请求的时刻加等多久），接着出 `ExpireApproval`（施工 CD-1，下面「到时没人确认」）。
6. 记了结果的，这一步因此齐了就往下走（`session.md`「调工具」第 7 条）；然后派后面轮到的。
7. 内核只记放行规则，不判：选了 `session`、`workspace` 以后怎么放行，是链照日志去用的事。规则里有哪几格（`tool`、`read`、`write`）也是链的事，内核原样记（`session/guard.md` 第五条）。

**人确认**（`Answer::Approval`）：

1. 理由去掉空白是空的，当没写。
2. 照这个先后判，拒绝的什么都不记：
   1. 这个调用不在这一步里等确认（没问过、答过了、已经有了结果，或者它等的是回答题目）：`not_asking`。
   2. 选项不认识：`unknown_decision`。
   3. 请求没提规则，选了 `session`、`workspace`：`no_rule`。
   4. 不是拒绝，却带了理由：`unexpected_reason`。
3. 记一条 `tool.approval_decided`。
4. 允许（`once`、`session`、`workspace`）：调用到 `Approved`，那条决定落了盘才出 `RunTool`。
5. 拒绝（`deny`）：再记一条 `denied` 的结果，`by` 是拒绝的人，`cause` 是这个命令；写了理由的用 `denied-with-reason`，理由照模板转义换进去，没写的用 `denied`。这一步照常往下走，她看到结果接着干；这一步因此齐了的，往下走。
6. 回应附上这一次追加的全部；然后派后面轮到的。
7. 等多久照这一轮的配置（施工 CD-1）：配了的到时内核替人拒绝（下面「到时没人确认」）；配 `0` 的一直等，打断随时进得来。

**到时没人确认**（施工 CD-1，2026-11-12 项目主人定：自己跑的时候不会因为一个确认卡住）：

1. 等多久是配置 `permission.confirm.timeout`（秒，出厂 300，`0` 一直等，`config.md`）：执行器回合开始冻结这一轮的配置时读，换成毫秒跟着 `TurnStartHooksDone` 交给内核（`confirm_ms`），下一轮生效。内核不读时钟：截止的时刻照记请求那一条的时刻（执行器交进来的 `at`）加等多久算，写进 `tool.approval_requested` 的 `expires_at`，出 `ExpireApproval { at: 截止的时刻, call_id, nested }`。
2. 执行器照它起一个定时的任务（同到点叫醒 `Wake`），到时交回 `Input::ApprovalExpired`，带上写给模型的那一句：出厂的 `core/tool-results/approval-timed-out.txt` 编进程序，不进策略快照（进了快照，以前造的会话的快照就缺这一格），说法 `core/tool-results/approval-timed-out`。不收回：人先定了、作废了的，到时照样交回，内核不理。
3. 这一步里这个调用还在 `Asking`（脚本里调的：父级下面第 `nested` 件还在问）的，内核替人拒绝：记一条 `tool.approval_decided`，`decision` 是 `deny`，`by` 是内核，`cause` 是回合的；直接调用的再记一条 `denied` 的结果，`by` 是内核，`cause` 是回合的，内容是那一句，这一步因此齐了的往下走；脚本里调的那件了结成 `denied`，交给脚本、退出码 1，排在它后面的接着过链。她看到的是「没人确认」，不是人拒绝的，换别的办法往下走。
4. 不在等的不理：人先定了的、有了结果的（作废、打断、收紧、重启）、没问过的、对不上的。不需要跨重启接着计：重启、崩了以后在等的照下面的表了结。
5. 用时照旧刨掉等人的那一段：到时了也是等完了（`miyu_kernel::waits`，`view.md` 的 `waited_ms`）。
6. 谁能确认照旧：没人能确认的（`attended` 是假的）当场拒，不问、不计时；场所会话、子代理里问了人的，同样到时拒。她的提问（`question.asked`）不计时，照旧一直等。

**脚本里调的要人确认**（施工 M-7 上，设计 `39-脚本调工具.md` MC4，`session.md`「嵌套调用」第 4 条）：请求记在父级那次调用上，多一格 `nested`（序号）；一个父级同时只问一件。

1. `Answer` 多一格 `nested`。带了的：父级下面正在问的是这一件才收，不然 `not_asking`。没带的：这次调用自己在等确认的，照上面「人确认」；不然它下面有一件正在问的，答那一件（旧的头不认 `nested` 也答得到）；都没有的 `not_asking`。
2. 选项、规则、理由照上面第 2 条的 2 到 4 查；记一条 `tool.approval_decided`，带 `nested`。
3. 允许：那件派去跑（`Nested(Run)`），推开始；`session` 的照第 7 条记下规则（`grants.rs` 照 `call_id` 认，一父一问认不错）。
4. 拒绝：那件了结成 `denied`，那一句照第 5 条（`denied`、`denied-with-reason`），交给脚本、退出码 1。附件照记在决定里，脚本收不到。
5. 回应附上这一次追加的全部；然后派后面轮到的。
6. 父级有了结果（跑完、被打断、被停、有计划的重启），在问的随之记 `cancelled`；之后到的回答 `not_asking`。

**在跑的调用问人**（`ToolAsks`）：

1. 只收这一步里 `Running` 的调用问的；别的不理：还没派的、已经在问的、答完了还没交回回答的、没有这个调用的。
2. 没人能回答（`attended` 是假的）：不记题目，调用有了结果：`skipped`，`by` 是内核，`cause` 是回合的，那一句是 `question-unattended`；出 `Append`、`CancelTool`，这一步因此齐了的往下走，再派后面轮到的。之后这个调用交回的结果不理。
3. 别的：记一条 `question.asked`，调用到 `Questioning`，记着题目。
4. 几道题都行，不设上限。答完了、交回给它以后，同一个调用还能再问。

**人回答**（`Answer::Questions`）：

1. 自己写的去掉空白是空的，当没写。
2. 这个调用不在这一步里等回答（没问过、答过了、已经有了结果，或者它等的是确认）：`not_asking`。几个头同时回答，先答的记下，后到的就是这一种。
3. 回答对不上题目：`bad_answer`。对得上是：几道题几条；每一条选的都是那道题的选项标题，不重复；单选的至多选一项。
4. 记一条 `question.answered`（空的自己写已经去掉），调用到 `Answered`；回应只附这一条。
5. 那条回答落了盘，出 `AnswerTool`，调用回到 `Running`，之后照常等它交回结果。

**在等的怎么了结**：调用一有了结果，在等的请求、题目就了结了（账本随之清掉，`history.md`）；之后到的结论不理，之后到的回答拒绝，`not_asking`。

| 什么时候 | 在过链 | 等人确认 | 允许了还没派 | 问着人 | 答完了等落盘 |
|---|---|---|---|---|---|
| 来了一句话（`session.send`） | 照常 | `skipped`，`skipped` | 照常 | `skipped`，`question-voided`，叫停 | 照常 |
| 急着插话 | `skipped`，`skipped` | 同上一行 | `skipped`，`skipped` | 同上一行 | 照常 |
| 打断 | `cancelled`，`cancelled-before` | 同左 | 同左 | `cancelled`，`question-interrupted`，叫停 | `cancelled`，`cancelled-running`，叫停 |
| 收紧成只读 | 工具要写入的：`denied`，`read-only` | 工具要写入、或者请求要写入的：同左 | 同左 | 照常 | 照常 |
| 有计划的重启 | `cancelled`，`restarted` | 同左 | 同左 | 同左，叫停 | 同左，叫停 |
| 崩了，载入时 | `cancelled`，`restarted` | 同左 | 同左 | 同左 | 同左 |
| 交回了结果（`ToolDone`） | 不理 | 不理 | 不理 | 照收，题目了结 | 照收，回答不再交给它 |
| 到时没人确认（`ApprovalExpired`，施工 CD-1） | 不理 | 先记内核替人拒的决定，再 `denied`，`approval-timed-out` | 不理 | 不理 | 不理 |

- 格里写的是补的结果的状态和那一句；「照常」是不动它；「叫停」是出 `CancelTool`。
- 来了一句话、急着插话：`by` 是说话的人，`cause` 是这句话的命令。急着插话时，先作废等人的，再跳过还没跑的。
- 打断：`by` 是打断的人，`cause` 是打断的命令。
- 收紧成只读、重启、崩了、到时没人确认：`by` 是内核，`cause` 是回合的。
- 这一步因此齐了的，往下走。

**驱动问的确认**（施工 ACP-8，设计 73 第四节第 7 条；扩展那一头见 `extensions.md`「驱动要人确认」）：

1. 执行器交 `Input::DriverAsked { at, seen, token, module, access, index, detail }`：`module` 是驱动所在的包，`index` 是要画在哪一块，`detail` 执行器写好（跑命令的写 `{driver, tool, title, command}`，别的写 `{driver, guard, tool, reason}`：头照已有的两种样子画），`token` 是执行器给这一问的编号。
2. 照这个先后判，问不了的不记事件，当场出 `AnswerDriver { token, answer }`：不在等请求、在路上的不是第 `seen` 次的 → `Cancelled`；第 `index` 块不是这一次已经开始了的供应商侧工具 → `NotHosted`；是压缩的摘要请求 → `Auto(Aside)`；没人能确认（策略的 `attended` 是假：场所会话、不是能输入的头开的会话）→ `Auto(Unattended)`；只读时要的是写入或者执行（对方跑的不在 Miyu 的沙盒里，执行也拦）→ `Auto(ReadOnly)`。
3. 问得了的：记一条 `tool.approval_requested`，`by` 是那个包，`cause` 是回合的，`call_id` 是 `call_<这一条的序号>_1`（不对着调用；账本照 `driver` 不查它在不在等结果，只查编号是这么写的），`rule` 不写，`driver` 是 `{seen, index}`，这一轮配了等多久的带截止的时刻、出到时叫醒。这一问记在在路上的那次请求上。
4. 人回答（`session.answer`）：先看是不是在等的这种；照工具调用的确认查（没有规则，`session` 回 `no_rule`；写了 `nested` 的 `not_asking`），记一条决定，`by` 是回答的人，`cause` 是这个命令；落了盘才出 `AnswerDriver`（`Allowed` 或者带理由的 `Denied`）。附件照记进决定，不交给驱动。
5. 到时没人确认：记内核替人拒的决定，`cause` 是回合的，不记结果（没有调用）；落了盘才出 `AnswerDriver { Auto(Expired) }`。
6. 请求有了结局（说完了、出错、被打断、撤掉重发、重启，都经 `call/settle.rs` 的 `settle`）：还在等的各记一条内核替人拒的决定，排在回复前面、在回合里；当场出 `AnswerDriver { Cancelled }`。之后的回答 `not_asking`。
7. 崩了，载入时：账本里那一问留着在等，没有人再认领（不对着调用，载入时不补结果）；视图里那一步照旧带着没定的请求，回合收了尾就不再算在等人。

### 样子：给模型看的

内核写的结果，原文在 `resources/core/tool-results/<名字>.txt`，末尾带一个换行；字段照模板的规矩转义。token 数、指纹在 `26-提示词.md` 第十节的登记簿里。链拒绝时，结果的内容是那个模块写的那一句，不是这里的（权限策略写的三句：`resources/core/permissions/` 的两句，和只读时的 `read-only`，见 `session/guard.md`）。

| 名字 | 什么时候 | 状态 | 原文 |
|---|---|---|---|
| `denied` | 人拒绝了，没写理由 | `denied` | `The user denied the call.` |
| `denied-with-reason` | 人拒绝了，写了理由 | `denied` | `The user denied the call and said "{reason}".` |
| `unattended` | 要确认，没人能确认 | `denied` | `Not run: it needs the user's approval, and no one here can give it.` |
| `question-interrupted` | 问着人的时候被打断 | `cancelled` | `The user interrupted the turn before answering.` |
| `question-voided` | 问着人的时候来了一句话 | `skipped` | `The user sent a new message instead of answering.` |
| `question-unattended` | 要问人，没人能回答 | `skipped` | `No one can answer questions here.` |
| `approval-timed-out` | 等确认到时，没人确认（施工 CD-1） | `denied` | `Not run: no one answered the approval request in time.` |

`approval-timed-out` 不在策略快照里：执行器编进程序，到时随 `ApprovalExpired` 交给内核（「到时没人确认」第 2 条）。

请求、决定、题目、回答都不进请求：她看到的只有那次调用的结果（默认的组装不渲染它们，`crates/miyu-assemble/src/render.rs`）。

### 给人看的字

说法是 `core/tool-results/<名字>`，`denied-with-reason` 带字段 `reason`，别的不带。字在 `resources/core/human/{zh,en}.json` 的 `said` 里：

| 名字 | 中文 | 英文 |
|---|---|---|
| `denied` | 已拒绝 | Denied |
| `denied-with-reason` | 你拒绝了：{reason} | you said no: {reason} |
| `unattended` | 需要确认，无人确认 | Needs confirmation, no one to confirm |
| `question-interrupted` | 已中断，未回答 | Interrupted, not answered |
| `question-voided` | 已作废 | Voided |
| `question-unattended` | 无人回答 | No one to answer |
| `approval-timed-out` | 无人确认，已自动拒绝 | No one confirmed in time, denied automatically |

链拒绝的，说法是模块交的，没交就没有。`not_asking`、`unknown_decision`、`no_rule`、`unexpected_reason`、`bad_answer` 这几个原因码，核心现在还没配专门的话，照「已拒绝。」「Refused.」说（`crates/miyu-endpoint/src/refusal.rs`）。

### 守着它的

| 测试 | 守哪几条 |
|---|---|
| `crates/miyu-kernel/src/session/tests/approval.rs` | 每个调用都先过链、带上实际生效的那一级；链拒绝的 `by` 是模块、说法原样；要问人记请求、调用等着；等着的占着位置；允许的决定落了盘才派；拒绝的记决定和结果、空理由当没写、她接着干；四个原因码；没人能确认当场拒绝；收紧成只读拦下要写入的；打断、急着插话时在等的补结果；过时的结论不理 |
| `crates/miyu-kernel/src/session/grants/tests.rs`、`tests/grants.rs`（施工 D-1） | 只记本会话都允许的；没提规则的、对不上请求的不算；照先后、一样的只记一次；交给链的动作带上；载入以后照日志算回来、撤销不收回 |
| `crates/miyu-kernel/src/session/tests/question.rs` | 在跑的调用问人、等人；回答落了盘才交给工具；答完了还能再问；对不上的回答、答错了种类、先答者胜；没人能回答跳过、叫停；打断时问着人的、答完了的；来了一句话作废提问、跳过确认；工具先交回结果了结题目；不是在跑的调用问的不理 |
| `crates/miyu-kernel/src/session/tests/load.rs` | 崩在等确认、等回答的时候，载入时补结果，之后的回答拒绝 |
| `crates/miyu-kernel/src/session/tests/scenario/asking.rs` | 执行器替身跑整轮：她问、工具拿到回答；允许、拒绝两种决定以后她都接着干 |
| `crates/miyu-kernel/src/session/tests/random/asking.rs`、`random/watch/approval.rs`、`random/watch/question.rs` | 随机输入里的结论、题目、回答、到时了；每一步查请求只在链要问人时记、没人能确认和只读的当场拒绝、回答照规矩接受或拒绝、到时了还在等的才记内核替人拒的决定、`by` 写对 |
| `crates/miyu-kernel/src/session/tests/approval/expiring.rs`、`tests/scenario/approval_expiry.rs`（施工 CD-1） | 请求带截止的时刻、出到时叫醒；没配的一直等；到时内核替人拒、她接着干、之后的回答 `not_asking`；人先定了的、来了一句话作废了的、对不上的不理；脚本里调的到时拒、交给脚本、后面的接着过链 |
| `crates/miyu-session/tests/confirm_timeout.rs`、`crates/miyu-session/src/settings/tests.rs`（施工 CD-1） | 真的 actor：配 1 秒不理，到时 `denied`、`by` 是内核、她拿到那一句接着说话；到时前允许的照常跑、到时不理；配 0 不带截止、一直等；没配的 5 分钟；配置项的默认、范围、生效时机 |
| `crates/miyu-kernel/src/session/tests/driver_ask.rs`（施工 ACP-8） | 驱动问的记请求、画在哪一块、编号；允许、拒绝落了盘才回、记住的 `no_rule`；没人能确认、只读时执行当场拒、读的照问；问的不是这一次、不是供应商侧工具的；打断、说完了时先了结再写回复、回「没了」；到时没人确认 |
| `crates/miyu-endpoint/tests/extension_driver_approve.rs`、`crates/miyu-session/src/driver_ask/tests.rs`（施工 ACP-8） | 真核心、真扩展：问到、视图里那一步带着、允许、拒绝带理由、没人能确认、打断回 `cancelled`、别的 `call` 和没开始的块被拒；参数怎么读、选项怎么挑 |
| `crates/miyu-kernel/src/event/question/tests.rs` | 回答对不对得上题目 |
| `crates/miyu-kernel/src/tool/texts/tests.rs`、`crates/miyu-kernel/tests/resources.rs` | 拒绝的理由照模板转义、只收 `reason` 一个字段；样本里被拒绝的那一条就是资源里带理由的那一句 |

**本会话放行过的**（施工 D-1，`grants.rs`；`02-内核.md` 第六节「确认怎么走」第 3 条：记住的放行规则由链照日志去用，内核只记，不判）

0. 施工 PV-RM（2026-11-16）起核心自带的链都不提规则：权限策略问人的只剩不报路径的命令、装包卸包（高危命令施工 SEC-8 起直接拒、不问，施工 HZ-3 起不拦、同别的命令），扩展的守卫本来就不提；以前提规则的只有只读时读私密目录，随私密目录去掉了。内核这一套照旧在、照旧交 `grants`，链不看。
1. 人回答确认选了 `session`（本会话都允许）：那一次 `tool.approval_requested` 提的 `rule` 记进这个会话放行过的规则，照先后，一样的只记一次。别的决定不记；请求没提规则的，内核本来就拒（`no_rule`）。
2. 照日志算：活着时每追加一条记一次，载入时照日志从第 1 条再走一遍（载入本来就读整份日志）。不另开事件，不进上下文。
3. 撤销、压缩都不收回：放行是人的决定，不是她说的话（Claude Code 回退也不收回权限）。子会话有自己的日志，不继承父会话的。
4. 交给链：每一个 `GuardTool` 带上 `grants`，放行过的规则原样照先后，链照它判（`session/guard.md`「判一次调用」第 7 条）。
5. 请求没等到决定就了结的（打断、跳过、收紧成只读拦下），它的规则留着不再有人认领：调用编号在一个会话里不重复，留着不放行任何东西。

### 出处

- `02-内核.md` 第六节「确认怎么走」「提问怎么走」。
- `03-事件模型.md` 第三节「确认的事件怎么写」「提问的事件怎么写」。
- `05-内核接口.md` 第五节：执行前的链最严者胜，守卫超时按拒绝。
- `11-权限与沙盒.md` 第二节（四个选项）、A11（没有确认界面的场所）、A13（拒绝以后她接着干）。
- 到时没人确认：项目主人 2026-11-12 定（施工 CD-1）。
- `08-上下文投影.md` 第四节：请求和决定、题目和回答都不进上下文。

### 还没有的

- 这个工作区以后都允许：要存进工作区的配置，存哪还没定（`11-权限与沙盒.md` 第二节，2026-09-28 项目主人定以后再加）；协议上先不认这一项（`protocol.md` 的 `session.answer`）。
