## 事件的 `body`

### 是什么

内核认识的 24 种事件，每一种的 `body`：每一格叫什么、是什么写法、有没有、没有时怎么写。外壳、一行怎么读写、瞬时事件见 `kernel/events.md`。

### 在哪

| 代码 | 管什么 |
|---|---|
| `crates/miyu-kernel/src/event/session.rs` | `session.created`、`session.policy_changed`、`session.meta_changed`、`session.workspace_changed`（施工 9-7 上）、`session.recapped`（施工 3-8 四补）、`session.sealed`（施工 C-8 下）、`command.ran`（施工 O-6）、`todos.cleared`（施工 D-3 再补）；权限 `Permission`、级别 `Level` |
| `crates/miyu-kernel/src/event/turn.rs` | `turn.joined`（施工 O-14 下）、`turn.started`、`turn.ended`（`EndReason`）、`turn.reverted`、`turn.unreverted` |
| `crates/miyu-kernel/src/event/dream.rs` | `dream.ended`（施工 DR-1） |
| `crates/miyu-kernel/src/event/message.rs` | `message.user`、`message.assistant`、`message.withdrawn` |
| `crates/miyu-kernel/src/event/tool.rs` | `tool.result`（`ToolStatus`、给人看的说法 `Said`）、`tool.approval_requested`、`tool.approval_decided`（`Decision`） |
| `crates/miyu-kernel/src/event/effect.rs` | 效果 `Effect`：`file.read`、`file.changed`、`file.trashed`、`job.started`（`JobStarted`、`JobKind`，施工 7-1）、`job.messaged`（`JobMessaged`，施工 7-7）、`peer.watch`（`PeerWatch`，施工 C-1）、`todo.written`（`TodoWritten`、`Todo`、`TodoStatus`，施工 D-3）、`file.shown`（`FileShown`，施工 D-5） |
| `crates/miyu-kernel/src/event/question.rs` | `question.asked`、`question.answered`；回答对不对得上 `fits` |
| `crates/miyu-kernel/src/event/context.rs` | `context.injected`、`context.compacted`、`context.compaction_paused`（`PauseReason`） |
| `crates/miyu-kernel/src/event/model.rs` | `model.called`（`FirstDifference`、`Usage`、`BlockSpan`、`CallResult`、`CallError`、`ErrorClass`，截掉的一段 `ForgedCut`、`ForgedRole`（施工 FT-1），不再回传的思考 `ThinkingDropped`（施工 AN-1），辅助请求的用途 `Purpose`、是不是辅助请求 `aside()`，施工 3-8 四补） |
| `crates/miyu-kernel/src/event/nested.rs` | `tool.nested`（`NestedStatus`）（施工 M-1） |
| `crates/miyu-kernel/src/event/shell.rs` | `shell.ran`（`ShellReason`）（施工 SH-1 上） |
| `crates/miyu-kernel/src/event/job.rs` | `job.reported`（`JobReason`）、`child.reported`（`ChildReason`）（施工 7-1）、`job.lines`（施工 MN-1 上） |
| `crates/miyu-kernel/src/event/peer.rs` | `peer.idle`（`PeerIdle`、`IdleReason`，施工 C-1） |
| `crates/miyu-kernel/src/event/image.rs` | `image.described`（`ImageDescribed`，施工 8-17） |

每一种的样本在 `internal/designs/samples/events/<种类>.jsonl`。

### 对外的样子

表里「有没有」一格的四种写法：

| 写法 | 读 | 写 |
|---|---|---|
| 必有 | 没有就报错 | 总写 |
| 可以没有 | 没有、写成 `null`，都当没有 | 没有就不写 |
| 不写是假 | 没有当假 | 是真才写 `true` |
| 空的不写 | 没有当空的 | 空的不写 |

编号、名字、时刻的写法见 `kernel/ids.md`；内容块、原样的 JSON、取值见 `kernel/blocks.md`。整数都是不带负号、不带小数点的（`-1`、`1.5` 读不进来），只有 `job.reported` 的 `exit_code` 带符号（施工 7-1）。写出去，格的先后照表里的先后。

**`session.created`**：会话创建。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `venue` | 场所 | 必有 | 会话所在的场所。本机开的会话是 `local` |
| `policy` | 内容哈希 | 必有 | 开始时的策略快照（`policy.md`） |
| `permission` | 权限 | 必有 | 开始时的权限 |
| `oneshot` | 布尔 | 不写是假 | 一次性的：`miyu ask` 开的；`miyu ask --continue` 接的是最新的这种（`cli/ask.md`） |
| `cwd` | 字符串 | 可以没有 | 开会话时实际干活的目录，人看到的那种写法（施工 4-9 再补三上）。之前的日志没有 |
| `parent` | 会话编号 | 可以没有 | 父会话：派它的那个会话（`agents.md`，施工 7-1）。主会话没有 |
| `depth` | 整数（`u32`） | 可以没有 | 第几层：父会话的加一。主会话是第 0 层，不写。和 `parent` 同有同无、至少是 1，由账本查（`kernel/history.md`） |
| `workspace_from` | 会话编号 | 可以没有 | 默认工作区用哪个会话的（施工 5-14）：子会话、分叉出来的照父会话、来源会话的那一个，一路追到主会话；主会话用自己的，不写。以前的日志没有，照自己的读 |
| `model` | 字符串 | 可以没有 | 会话用哪个模型（施工 8-8，`models.md`「事件」）：造会话时解析好的引用，模型 `<供应商>/<模型>` 或池 `@<池>`（施工 8-8 造的可能是挡位换成的那时的值）。协议造的照 `session.create` 的 `model`，没写的照那时的 `models.chat`；子会话照 `subagent` 的 `pool`（`@<池>`，施工 8-8 补；8-8 是 `tier`），没写的照父会话那时的。那时连 `models.chat` 都没配的不写。内核只记不解读 |
| `persona` | 字符串 | 可以没有 | 会话用哪个人格的编号（施工 P-1 下，`personas.md`）：造会话时钉上，之后不换（`16-人格与预设.md` Y5）。头照它显示用的是谁，拼请求照快照、不看它；以前的日志没有这一格 |
| `preset` | 字符串 | 可以没有 | 会话用哪个预设的编号（施工 P-2 上，`presets.md`）：造会话时钉上，之后不换（Y5）；子会话照父会话的。头照它显示；这一步预设还不改变请求。以前的日志没有这一格 |
| `images` | 布尔 | 可以没有 | 这个会话的场所显示得了图片吗（施工 X-25，`venues.md`「`venue.session`」）：显示不了的写 `false`，显示得了的不写，以前的日志没有这一格，照显示得了读。造的时候定、以后不变；分叉、子会话照父会话的 |
| `titles` | 布尔 | 可以没有 | 这个会话自动起标题吗（施工 O-43，`kernel/session.md`「起标题」第 1 条）：不起的写 `false`，起的不写，以前的日志没有这一格，照起读。造的时候定、以后不变；分叉照父会话的 |
| `dream` | 对象 | 可以没有 | 整理会话（施工 D-1 上，设计 `41-整理会话.md`）：记忆模块为一趟整理开的会话，`{persona?, session?, manual?, from?}`：哪一间（人格那一间写人格的编号；`session` 是以前会话那一间写的，施工 FH-1 起不写，读老日志时认得）、人叫的（`manual`，后台自己合的不写）、人在哪个会话里叫的（`from`）。快照是裸的（`policy.md`「裸的快照」），主请求的 `model.called` 用途记 `memory`。不是的不写，以前的日志没有这一格 |
| `origin` | 字 | 可以没有 | 从哪开的（施工 8-33 四补，2026-10-21 项目主人：会话列表里分得出终端集成开的）：`session.terminal` 开的写 `terminal`，她调 `advisor` 开的顾问会话写 `advisor`（施工 ADV-1，`tools/advisor.md`）。照原样存字，以后多了别的来源旧核心照样读得了。别的不写，以前的日志没有这一格 |
| `forked` | `{from, upto, seal_after?, within?}` | 可以没有 | 分叉出来的（施工 C-8 上，`session/fork.md`）：从哪个会话（`from`）的第几条为止（`upto`，含）分叉，这一条的序号是 `upto` 的下一个；`seal_after`（1 起的整数，施工 C-8 下）是跑完几轮封存，不封存的不写。`within`（施工 A-F 上，`session/fork.md`「fork 子代理」）是分叉点在哪一轮当中：fork 子代理从父会话这一轮派它的那一步分叉，`upto` 是那一步的 `message.assistant`；普通分叉不写。不是分叉出来的不写 |
| `confined` | 布尔 | 不写是假 | 关起来的会话（施工 SU-4 中）：群、陌生人的私聊，只碰得到自己的工作区（`session/guard.md`）。分叉、子会话照父会话的。不关的不写 |
| `voice_max_ms` | 整数 | 可以没有 | 这个场所一段语音至多多少毫秒（施工 SD-1，`venues.md`「`venue.session`」）：桥造场所会话时报的；找回时报的不一样另记一条带 `voice_max_ms` 的 `session.policy_changed`（施工 VM-2），这个会话派给扩展的 `tool.call` 带最新的。分叉照父会话分叉点那一刻的。没有上限的、本机的不写，以前的日志没有 |
| `sandbox` | 布尔 | 不写是真 | 场所会话的沙盒开关（施工 SEC-10，`venues.md`「`venue.session`」）：只在桥造关起来的会话时报了关掉才写 `false`，这个会话每一轮不管谁叫的都照会话的级别跑（`kernel/session.md`「这一轮谁叫的」第 7 条）；后来桥报的不一样另记一条带 `sandbox` 的 `session.policy_changed`。分叉照父会话分叉点那一刻的。开着的不写，以前的日志没有，照开着读 |

子会话不写 `oneshot`：`--continue`、`miyu undo` 找「最近一次 `miyu ask` 开的」不会找到它（`agents.md`）。以前的日志没有 `parent`、`depth`、`model` 几格，原样一个字节不变；没有 `model` 的，路由照载入那一刻的 `models.chat`（`models.md`「怎么走」第一条第 7 条）。样本两条都带 `model`（施工 8-8）。

**权限**（`session.created`、`session.policy_changed` 里的 `permission`）：

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `level` | 取值 | 必有 | 常用的那一级：`full` 完全放开（A16 起只有这一级，施工 LV-1）。别的取值原样留着、按只读算；以前的日志里的 `workspace` 不再读成 `full`（施工 AUD-4，2026-11-13 项目主人定：还没发版，旧会话直接删），也是别的取值 |
| `read_only` | 布尔 | 必有 | 只读开关：开着的时候实际的级别就是只读，关掉回到常用的那一级 |

两格都写，少一格读不进来。不认识的级别按最严的算（`kernel/blocks.md` 第 19 条）。每一级能做什么，见 `session/guard.md`。

**`session.policy_changed`**：记录策略快照或会话设置的变化，一条事件可以包含多项。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `policy` | 内容哈希 | 可以没有 | 新的策略快照（施工 P-1 再补）：人格的文件改了，回合开始的挂接点跑完时内核换上、记下，`by` 是内核，带着回合；这一轮起照它拼请求，撤掉那一轮也不换回去（`kernel/session.md`「换策略快照」）。载入照整份日志里最近一条带它的取快照 |
| `permission` | 权限 | 可以没有 | 新的权限：收紧的当场生效，放宽的下一次请求时生效（`kernel/session.md`） |
| `model` | 字符串 | 可以没有 | 换成的模型引用（施工 8-10，`models.md`「事件」）：模型 `<供应商>/<模型>` 或池 `@<池>`，下一个回合开始时生效；空的是回到跟着 `models.chat`（施工 8-10 再补：每一轮照那时的配置）。人换的 `by` 是人，`cause` 是 `session.configure`；钉着的没了、退回默认的 `by` 是内核，带着回合 |
| `replaced` | 字符串 | 可以没有 | 钉着的引用没了、内核退回默认时写：原来那个（施工 8-10）。只和 `model` 一起出现，账本查（`replaced comes only with model`） |
| `persona` | 字符串 | 可以没有 | 人换成的人格（施工 P-13，`16-人格与预设.md` Y5）：编号，空的是无人格。下一个回合开始时执行器照它重拼快照；内核只记不解读 |
| `preset` | 字符串 | 可以没有 | 人换成的预设（施工 P-13）：编号。同上 |
| `effort` | 对象 | 可以没有 | 人换的会话的思考强度（施工 SM-1，设计 51，`models.md`「事件」）：`{"level": 字符串或 null}`，`level` 总是写，`null` 是回到跟着配置；下一个回合开始时生效，撤掉的回合里的也算。`by` 是人，`cause` 是 `<session.configure 那条命令>/effort`。内核只记不解读 |
| `context` | 对象 | 可以没有 | 人换的会话的上下文上限（施工 CTX-1，设计 68）：`{"tokens": 整数或 null}`，`null` 是去掉；记下当场生效，撤掉的回合里的也算。`by` 是人。写在 `effort` 后面。内核记下，交限额时照它把窗口压到不超过它 |
| `vision` | 字符串 | 可以没有 | 人钉的会话的看图模型（施工 VM-1，`models.md`「事件」）：写法同 `model`，模型 `<供应商>/<模型>` 或池 `@<池>`；空的是去掉，回到跟着 `models.vision`。下一个回合开始时生效，撤掉的回合里的也算，换模型不清它。`by` 是人，`cause` 是 `<session.configure 或 session.create 那条命令>/vision`。写在 `context` 后面。内核只记不解读 |
| `compaction_line` | 对象 | 可以没有 | 人钉的会话的压缩触发线（施工 CT-1，`compaction.md` 第二条第 2 条）：`{"percent": 整数或 null}`，窗口的百分之几，`percent` 总是写，`null` 是去掉、回到跟着 `compaction.line`。下一个回合开始时会话那一层照它换快照里的数（换了的另记一条只写 `policy` 的），撤掉的回合里的也算，换模型不清它。`by` 是人，`cause` 是 `<session.configure 或 session.create 那条命令>/compaction_line`。写在 `vision` 后面。内核只记不解读，范围协议那一头查过 |
| `auto_compaction_disabled` | 布尔 | 可以没有 | `true` 表示此会话单独关闭自动压缩，`false` 表示恢复跟随系统设置。不带这一格不改变会话选择。撤掉的回合里的也算。 |
| `from` | 权限 | 可以没有 | 换以前人设的权限（施工 PL-1，2026-11-17 项目主人定）：内核切权限时写，是切以前那一刻会话的权限（`session.created` 的，或者上一次切成的），两格都写。头读老会话不用往前翻，就知道一页里第一次切以前是哪一级。只和 `permission` 一起出现，账本查（`from comes only with permission`）。会话造的时候就有权限，所以内核切的总带着它。写在 `compaction_line` 后面，以前的日志没有这一格，照没有读（头照以前的办法往前找） |
| `voice_max_ms` | 整数 | 可以没有 | 场所一段语音的上限换了，毫秒（施工 VM-2，`venues.md`「`venue.session`」）：桥找回场所会话时报的和记过的不一样（含造的时候没报的），当场生效，之后派给扩展的 `tool.call` 照它；撤掉的回合里的也算，分叉照分叉点那一刻的。只设不去：桥没报的照记过的，没有去掉的写法。`by` 是报的那个桥的包（`module`），`cause` 是 `<venue.session 那条请求>/voice`。写在 `from` 后面，以前的日志没有这一格。内核只记不解读，正不正协议那一头查过 |
| `sandbox` | 布尔 | 可以没有 | 场所会话的沙盒开关换了（施工 SEC-10，`venues.md`「`venue.session`」）：`false` 是关掉（每一轮不管谁叫的都照会话的级别跑），`true` 是开回来；来回都能换。桥找回会话（`venue.session`）、改会话（`session.configure`）时报的和记过的不一样才记，当场生效（已经交给链的调用不追溯），撤掉的回合里的也算，分叉照分叉点那一刻的。`by` 是报的那个桥的包（`module`），`cause` 是 `<那条请求>/sandbox`。写在 `voice_max_ms` 后面，以前的日志没有这一格。内核只记，谁能写协议那一头查过 |
| `shift` | 对象 | 可以没有 | 换策略快照时请求前缀变了多少（施工 PH-2，`compaction.md` 第一条第 1 款）：`{"tokens": 整数, "messages": 整数}`，两格总是写，新的减旧的、可正可负。`tokens` 是前缀（工具面、system、示范对话）本地估算的差，`messages` 是示范对话的条数差。内核换快照那一刻照新旧两份策略、同一段有效历史各组装一份算出来，估用量时锚加上锚以后每次的差。只和 `policy` 一起出现，账本查（`shift comes only with policy`）。写在 `sandbox` 后面，以前的日志没有这一格：锚照以前的规矩作废 |

施工 8-18 记过同一格，多一个 `model`（`{"model": 字符串, "level": 字符串或 null}`，会话给那一个模型记的一档）；8-18（补）去掉了那一层。那时的日志照样读得进、写回去一字不差，带 `model` 的不算会话的一档。

几格都没有的 `{}` 也读得进来。内核切权限时写 `permission`、`from`（施工 PL-1），换模型时只写 `model`，退回默认时写 `model`、`replaced`（`kernel/session.md`「换模型」），换快照时写 `policy`、`shift`（施工 P-1 再补，`shift` 是施工 PH-2 加的）。换思考强度时只写 `effort`（施工 SM-1），钉看图模型时只写 `vision`（施工 VM-1），钉压缩触发线时只写 `compaction_line`（施工 CT-1），桥报了新的语音上限时只写 `voice_max_ms`（施工 VM-2），桥换了沙盒开关时只写 `sandbox`（施工 SEC-10）。以前的日志没有 `model`、`replaced`、`effort`、`from`，照没有读；带着 8-18 那阵子写的 `effort`（有 `model`）的照样读得进，内核不理它。样本里 52、63 号是人切的权限，带着切以前的（施工 PL-1）；137 号是人钉的压缩触发线，139 号是人换的，140 号是人换的思考强度，141 号是人设的上下文上限，142 号是人钉的看图模型，144 号是 143 号回合开始时池没了、退回的。

**`session.meta_changed`**：改了哪项写哪项。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `title` | 字符串 | 可以没有 | 新的标题：去掉了前后空白，1 到 200 个字（Unicode 字符）；空的 `""` 是去掉标题 |
| `pinned` | 布尔 | 可以没有 | `true` 置顶，`false` 取消置顶 |
| `project` | 字符串 | 可以没有 | 移进哪个项目（施工 H-2）：项目编号；空的是移出来（同 `title` 写空的是去掉）。内核只记不查项目在不在 |

- 标题的写法由协议端点管（`protocol.md` 的 `session.set_meta`）：头写的去掉前后空白再量，空的、超过 200 个字的不收；头写 `null` 去掉标题，这里记成空的 `""`，事件里从不写 `null`（上面「可以没有」的格写成 `null` 当没有）。读的时候不查长短：以后放宽了，老的照样读得进来（施工 3-8 三补）。
- 现在的标题、置顶是日志里的这些一条条盖上去的结果：没写的格照旧；撤掉的回合里的也算（`kernel/session.md`「改标题、置顶」）。
- 谁改的看 `by`：人改的（`session.set_meta`）`by` 是人、`cause` 是那个命令；内核自己起的标题（施工 3-8 五补，`kernel/session.md`「起标题」）`by` 是内核，只写 `title`，没有 `cause`、不带 `turn`，前面紧跟着那一次起标题请求的 `model.called`（`purpose` 是 `title`），同一批追加。人用 `session.retitle` 要求重起的（施工 TT-1）写法同内核起的，只是 `by` 是要它的人（施工 TT-2：算人起的），`model.called` 照旧是内核的。内核起的标题取回复的第一行，超过 50 个字的截掉，所以也在 1 到 200 个字里。

**`session.workspace_changed`**：换了会话在哪个目录干活（施工 9-7 上，`kernel/session.md`「换工作区」）。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `cwd` | 字符串 | 必有 | 新的工作目录：协议那一头判过太不太宽、换成了实际用的，人看到的那种写法 |
| `dirs` | 字符串的数组 | 可以没有 | 新的加进来的目录，整份换掉；空的是去掉全部；没写的照旧 |

- 工作区是会话的属性：只有人明确换才有它（`protocol.md` 的 `session.set_workspace`），头每句话报的目录不再换工作区。`by` 是换的人，`cause` 是那个命令；回合进行中换的带上这个回合。
- 不进她的上下文（渲染时不出）：下一轮开始时，变了的环境照旧注成一块事实。
- 会话的工作目录、加进来的目录照日志里最后一条带它们的算：工作目录照 `session.workspace_changed`、`turn.started`、`session.created` 里最后一条带 `cwd` 的，加进来的目录照最后一条写了 `dirs` 的 `session.workspace_changed` 或者 `turn.started`。会话列表的 `cwd` 照同一个认法（`store/index.md`）。

**`dream.ended`**：整理会话跑完了一趟（施工 DR-1，设计 `41-整理会话.md`）。合并任务收尾时交给会话表（`DreamSessions::close` 的 `result`），核心以记忆模块的名义记在这一趟整理会话的日志末尾。`by` 是记忆模块，`cause` 是 `<会话>/ended`，不带 `turn`。没跑完、崩了没记上的没有这一条；有几条的照最后一条。不进她的上下文（渲染时不出）；会话列表照它给这一项写 `dream.result`（`store/index.md` 的 `dream_result` 一列）。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `given` | 整数 | 必有 | 新记了几条 |
| `revised` | 整数 | 必有 | 改了几条 |
| `retired` | 整数 | 必有 | 作废了几条 |
| `summary` | 布尔 | 必有 | 写了这一间的摘要 |
| `stopped` | 布尔 | 叫停的才写（写 `true`） | 半路叫停的：做了的照数，没做完的不算 |

**`session.sealed`**：分叉出来的会话跑满了 `forked.seal_after` 轮，封存了（施工 C-8 下，`session/fork.md`「封存」）。`body` 是 `{}`。`by` 是内核，`cause` 同它前面那条 `turn.ended`，不带 `turn`：和那一轮的结束同一批追加，崩了载入时收尾的那一轮也是。之后不再开一轮（账本查，`kernel/history.md`）；不进上下文。

**`session.recapped`**：一句回顾（施工 3-8 四补，`kernel/session.md`「回顾」）。头要的（`protocol.md` 的 `session.recap`），推给所有订阅着的头；不进她的上下文（渲染时不出，`kernel/request.md`「组装」），`history` 也不列。`by` 是内核，`cause` 是要它的那个命令（在路上又来的几个并进去，照第一个），不带 `turn`。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `text` | 字符串 | 必有 | 那一句：她写的，去掉了前后空白，不是空的 |
| `upto` | 序号 | 必有 | 照到第几条：喂进回顾请求的最新那一条消息，在这一条之前，账本查（`kernel/history.md`） |

- 有效历史里最近一条的 `upto` 和下一次要照到的一样，下一次 `session.recap` 直接交回它的 `text`，不再请求。
- 它前面紧跟着那一次回顾请求的 `model.called`（`purpose` 是 `recap`），同一批追加。

**`command.ran`**：人用了一个斜杠命令（施工 O-6，`protocol.md` 的 `command.run`，`kernel/session.md`「斜杠命令」）。执行了的才记，被拒的什么都不记；给人和聊天记录看，不进她的上下文（渲染时不出）。`by` 是说命令的人（本人、群里的外部身份），`cause` 是派生的命令编号 `<那个命令>/ran`；回合进行中记的带上那一轮。

**`todos.cleared`**：人清掉了待办（施工 D-3 再补，`/todo clear`；2026-12-09 `/todo` 撤掉了，现在只在旧日志里，照读，`protocol.md` 的 `command.run` 第 14 条，`kernel/session.md`「待办」）。`body` 是空对象 `{}`。`by` 是说命令的人，`cause` 是那个命令的编号；回合进行中记的带上那一轮，撤掉那一轮清单跟着回来。有效历史从这一条起当前的清单是空的；不进她的上下文（渲染时不出）。没有待办时不记（内核拒 `nothing_to_clear`）。

**`package.state`**：包的程序直接换上了它在这个会话里的一份状态（施工 TW-1，设计 `46-包的会话状态.md`，`kernel/session.md`「包的会话状态」）。`body` 是 `{"package", "state"}`：`state` 是 `{"widgets"?, "note"?, "data"?}`，三格都没有的是清掉；内核不解读里面的格，写法由协议端点查过（`session.set_state`）。`by` 照扩展替谁干活记（`sessions::person`），`cause` 是那个请求的编号；回合进行中记的带上那一轮，撤掉那一轮就退回更早的一份。不进她的上下文（渲染时不出）。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `text` | 字符串 | 必有 | 人打的原文，例如 `/reset` |
| `command` | 字符串 | 必有 | 执行了哪个命令的正名（别名换成正名）：`clear`、`stop` |

**`turn.started`**：

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `trigger` | 序号 | 可以没有 | 引起这一轮的那条事件：人发来的消息；排着队接着开的，是最后一条排着队的消息；重启以后接着干的，是那时排着队的最后一条，没有排着队的就是那条 `turn.ended`（`kernel/session.md`）；不写 `to` 的 `session.respond` 开的，是桥的最后一块事实（施工 O-64）。是什么引起的，看那条事件的种类。人要的压缩、人要的清空单开的那一轮不是哪一条引起的，没有（`compaction.md` 第七条、第十四条，施工 6-8、6-8 补）；以前的日志里都有 |
| `triggers` | 序号的列表 | 可以没有 | 照记下的几条开的一轮（`session.respond`，施工 O-14 上）：开这一轮的那几条旁听消息，照序号排好，`trigger` 是最后一条。别的回合没有，不写 |
| `cwd` | 字符串 | 可以没有 | 这一轮开始时会话的工作目录，照会话的环境，人看到的那种写法（施工 4-9 再补三上）。之前的日志没有。核心重启以后载入会话，照它找回工作目录（`protocol.md`） |
| `dirs` | 字符串的数组 | 可以没有 | 这一轮加进来的目录，照头报的原样（施工 5-10 上）。没有加进来的目录就不写，所以原来的日志一个字节不变 |
| `tail` | 字符串 | 可以没有 | `session.respond` 带的那一句（施工 RT-1）：这一轮每次请求接在最末尾（`kernel/request.md`「组装」第 8 条）。只为重启以后接着干的那一轮还带得上，渲染不读它；由并进来的几条接着开的那一轮带上上一轮的。没有的不写 |

**`turn.joined`**（施工 O-14 下）：照记下的几条并进正在跑的这一轮，带回合编号，`by` 是内核，`cause` 是那个 `session.respond`。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `triggers` | 序号的列表 | 必有 | 并进来的那几条旁听消息，照序号排好；不写 `to` 的 `session.respond` 并进来的是空的（施工 O-64），别的不空。账本查：都是旁听的、都没当过触发；记下以后算当过（`kernel/history.md`） |
| `tail` | 字符串 | 可以没有 | `session.respond` 带的那一句（施工 RT-1）：换掉这一轮的；没带的不写，这一轮照旧带原来的 |

**`turn.ended`**：

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `reason` | 取值 | 必有 | 为什么结束，下表 |

| `reason` | 是什么 |
|---|---|
| `completed` | 走完了：模型说完了，没有要执行的工具 |
| `interrupted` | 被人打断 |
| `error` | 出错。细节在那一次请求的 `model.called` 里 |
| `step_limit` | 走到了步数上限 |
| `aborted` | 核心崩了，没走完：载入时补上 |
| `restarted` | 被有计划的重启打断：再起来时接着干 |
| `forked` | fork 子代理接过来的那一轮（施工 A-F 上）：父会话这一轮派它的那一步，子会话给每个调用记了占位结果就收住。只在 fork 子代理日志的头几条里，`by` 是内核，`turn` 是父会话那一轮的编号；不进上下文，不叫向上回报 |

**`turn.reverted`**、**`turn.unreverted`**：

| 种类 | 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|---|
| `turn.reverted` | `turns` | 回合编号的列表 | 必有 | 撤掉的回合：某一轮，和它以后还在有效历史里的每一轮，照先后 |
| `turn.reverted` | `from` | 序号 | 撤整轮的没有 | 第一轮只撤一截（施工 UN-2，`kernel/history.md`「撤到最近一句」）：第一轮里序号不小于它的事件撤掉，前面的留着。没有的不写，撤整轮的那一条和以前一个字节不差 |
| `turn.reverted` | `messages` | 序号的列表 | 撤整轮的没有 | 只撤一截时跟着撤、放回输入框的那几句人话：第一轮里你中途说的、被同一次请求一起带上的几句，照先后，都比 `from` 小（施工 UN-2）。空的不写 |
| `turn.unreverted` | `turns` | 回合编号的列表 | 必有 | 恢复的回合：照最近那一条 `turn.reverted` 原样写 |
| `turn.unreverted` | `from`、`messages` | 同上 | 撤整轮的没有 | 照最近那一条 `turn.reverted` 原样写（施工 UN-2） |

**`message.user`**：人发来的消息，或者另一个会话发来的消息：父会话发给子会话的交代、留言（`by` 是父会话），子代理发给父会话的留言（`by` 是子会话，不带回合编号，施工 7-7，`kernel/session.md`「子代理的留言」），别的会话发来的话（`by` 是那个会话，不带回合编号，施工 C-2，`kernel/session.md`「别的会话发来的话」）。`by` 是会话的照关系分三种，见 `kernel/ids.md`「谁」。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `blocks` | 内容块的列表 | 必有 | 消息的内容：文字、图片、文件。现在经协议发来的只有一块文字（`protocol.md`） |
| `command` | 对象 | 人敲的斜杠命令发出的才有：命令模板、MCP 提示词展开的（施工 X-14 上，`slash.md`），人敲 `/loop` 当场开的第一轮（`by` 是 `schedule`；施工 FX-15，2026-11-22 项目主人定：「我发什么消息，显示就该是什么消息」），之后到点的不带。撤掉的长期目标（施工 GOAL-RM）留在旧日志里的 `/goal <目标>` 那一条（`by` 是模块 `goal`）照常认这一格 | `name` 命令名，`text` 人敲的那一行原文（去掉前后空白）。`blocks` 是展开的那段，模型照它看；给人看的地方（视图、撤销的回执、会话列表的预览）照 `text` |
| `venue` | 对象 | 通讯平台上的消息才有（施工 O-13 上） | `msg` 平台的消息编号（必有）；`reply_to` 引用的平台编号；`name` 发的人此刻在这个场所里叫什么；`my_name` 她此刻在这个场所里叫什么（施工 E-1 修三）；`place` 这个场所此刻叫什么（群名，施工 E-4 上，只给记忆）；`mentions` @ 了谁（平台身份的列表）；`mentions_me` @ 了她；`mentions_all` @ 了全体成员（不算 @ 她）；`media` 带的东西（每项 `kind`：`image`、`file`、`voice`、`video`、`sticker`，`id` 平台的编号，`name` 文件名、表情的字，`size` 多少字节（施工 O-33，以前记的没有），`shown` 原图已经当图片块交进来了（施工 O-35，假的不写，以前记的没有），不进内容块）；`forwards` 合并转发的内容（施工 O-34，每项 `nodes`（每条 `name`、`text`、`media`（每样可以带 `index`，转发里的编号，施工 O-61）、`forwards`）、`more`，写法和上限见 `venues.md`「场所的格」，以前记的没有）；`quoted` 引用的那一条的内容（施工 QT-1，形状同 `forwards` 里的一条，以前记的没有）；`ambient` 旁听；`asleep` 睡着时收到的；`show_ids` 渲染这一条时写不写发的人的平台身份（施工 O-13 中）；`backfill` 补拉回来的，`sent` 平台给的时刻（施工 O-40，`venues.md`「场所的格」）。假的、空的、没写的不写。`ambient` 的不带回合编号：只记下，不开回合，回合进行中也不排进这一轮；投影这一步先跳过它，O-13 下渲染成群聊近况。群会话里不旁听的渲染成一行一条（施工 O-13 中，`miyu-assemble` 的 `group.rs`） |
| `shell` | 布尔 | 是真时才有（施工 SH-1 上，设计 57） | 人在头里用 `!` 打的一条命令：`blocks` 是一块字，就是那一行命令。核心在她听到它的那一刻跑，结果记 `shell.ran`。不是真的不写，以前的日志一个字节不变 |

**`message.assistant`**：模型一次响应的完整内容，工具调用、供应商侧工具（施工 HT-1）也在里面。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `blocks` | 内容块的列表 | 必有 | 照模型给出的先后：文字、思考、工具调用、供应商侧工具（`kernel/blocks.md`） |
| `seen` | 序号 | 必有 | 发这次请求时，日志到第几条为止：这条回复是看着它们写的 |
| `interrupted` | 布尔 | 不写是假 | 响应中途被人打断了，或者出错断了：`blocks` 只有收到的部分 |
| `indexes` | 整数的数组 | 可以没有 | 每一块在流里是第几块（`model.delta` 的 `index`），照 `blocks` 的先后（施工 9-8 上，视图投影照它给块起编号，`view.md`「编号」）。空块、丢掉的工具调用不进回复，后面的位置和块号就错开了：只在错开时写；以前的日志没有，照位置算 |
| `tool_targets` | 调用编号到目标的表 | 可以没有 | 供时间线显示（施工 LL-3）。查参数时记 `{"kind":"describe","names":[…]}`，只列可见名字。通过入口校验后记 `{"kind":"invoke","name":"…"}`。没有目标时省略整张表。模型回放仍用原始内容块 |

- 被打断的：正文、思考收到多少留多少，工具调用只留参数收全了的；出错断了的，工具调用一个不留（`kernel/session.md`）。供应商侧工具一律留下，没收到结果的没有 `outcome`；编号接在留下的工具调用后面（`kernel/ids.md`）。
- 一个块都没有的，不写成回复。
- 请求在路上的时候到的事件，序号比 `seen` 大，投影时排在这条回复后面（`kernel/request.md`）。

**`message.withdrawn`**：撤回排着队、她还没听到的消息。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `messages` | 序号的列表 | 必有 | 撤回了哪几条 `message.user`，照序号的先后 |

撤回的消息和这一条都不进有效历史（`kernel/history.md`）。

**`tool.result`**：一个工具调用的结果。结果照到的先后记进日志，投影时照调用的先后排。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `call_id` | 调用编号 | 必有 | 哪一次调用的结果。在哪条消息里、是第几个，编号本身写着 |
| `status` | 取值 | 必有 | 结果怎样，下表 |
| `blocks` | 内容块的列表 | 必有 | 给模型看的内容。内核写的是一句英文（`kernel/tools.md`） |
| `duration_ms` | 整数 | 可以没有 | 执行用了多少毫秒：执行器量的，从开始执行到结束，等人确认不算。没真执行过的没有 |
| `human` | 说法 | 可以没有 | 给人看的说法，不发给模型。工具没交的、老日志里的没有 |
| `effects` | 效果的列表 | 空的不写 | 给内核和头看的效果，不发给模型，照工具交的先后。内核自己写的结果没有 |
| `end_turn` | 布尔 | 假的不写 | 这一次调用要结束这一轮（施工 4-14）：这一步齐了不再请求模型，回合照 `completed` 结束。只有 `ok` 的带它；老日志没有 |
| `sent` | 数组 | 空的不写 | 她发出去的东西，照交的先后，不发给模型，头画在正文里；老日志没有。图（施工 X-19）：每项同图片块（`blob`、`media_type`、`width`、`height`、`name`?）加 `alt`?（看不了图时的一句）、`sticker`?（表情包）。语音（施工 SD-1）：`{"blob", "name"?, "media_type", "voice": true, "duration_ms"?}`，`media_type` 是 `audio/` 开头的；没有种类的格，写了 `"voice": true` 的是语音（`event::Sent` 照它分，`voice` 不是 `true` 的读不成） |
| `display_name` | 语言到名字 | 空的不写 | 这件工具给人看的名字（施工 9-8 六补）：脚本的「显示名称」、MCP 服务给的 `title`（记在 `en` 下）、扩展登记时写的，执行器派它那一刻取下、随结果交回；头在时间线上照连接的语言挑。不发给模型。核心自带的、内核替它写的结果、没写显示名的、老日志没有 |
| `detail` | 对象 | 没有的不写 | 给头看的结构化结果（施工 W-11，2026-10-17 两个头要的）：形状由那件工具定、写在它自己那一页图纸里（`memory_search` 见 `memory.md`「工具」，`kb_search`、`kb_read` 见 `knowledge.md`「她的工具」）；扩展的工具只能交三种通用形状 `links`、`table`、`images`（施工 W-11 补，`providers.md`、`miyu_tool::detail`），带 `kind` 那一格。不发给模型，内核不看，原样记、原样回放（`RawJson`）。工具没交的、内核替它写的结果、老日志没有 |

| `status` | 是什么 |
|---|---|
| `ok` | 成功 |
| `error` | 失败：工具执行了，但是出了错，错在哪写在 `blocks` 里。内核执行之前就拦下的（没有这件工具、参数不是 JSON 对象）、执行器替工具说的（现在用不了、崩了）也是它 |
| `cancelled` | 已取消：回合被打断、有计划地重启、崩了以后载入时，还没有结果的调用 |
| `denied` | 被拒绝：执行之前被人、执行前的链或者内核拦下了，谁拦的看 `by` |
| `skipped` | 已跳过：人急着插话；等人回答的时候来了一句话；这里没有人能回答 |

执行器交回的只有 `ok` 和 `error`，另外三种是内核写的。哪一种情况写哪一句、`by` 是谁，见 `kernel/tools.md`。

**`tool.nested`**（施工 M-1，设计 `39-脚本调工具.md` 第四节、第七节）：脚本里的一次 `miyu call` 了结了。了结时记一条，开始时不记（开始只推一条瞬时事件，`kernel/events.md`「瞬时事件」）；崩了以后不补。不进上下文。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `id` | 嵌套调用编号 | 必有 | `<父级>#<序号>`（`kernel/ids.md`）：挂在哪一次调用或哪一个任务下面、是第几个 |
| `name` | 字符串 | 必有 | 调的哪件工具 |
| `args` | 字符串 | 必有 | 修正过的参数，JSON 原文 |
| `status` | 取值 | 必有 | 了结成什么样，下表 |
| `duration_ms` | 整数 | 可以没有 | 执行用了多少毫秒，执行器量的。没真执行过的没有 |
| `result` | 内容哈希 | 可以没有 | 交给脚本的那份结果存成的 blob（一行 JSON，或者文字）。没执行过的、没存下来的没有 |
| `bytes` | 整数 | 可以没有 | 那份结果有多少字节，和 `result` 一起有 |
| `reason` | 字符串 | 可以没有 | `denied` 的：拒绝的那一句，照直接调用的原话 |

| `status` | 是什么 | 谁写 |
|---|---|---|
| `ok` | 成功 | 执行器交回的 |
| `error` | 工具执行了，但是出了错 | 执行器交回的 |
| `denied` | 执行前的链、内核拦下了（类别不准的、只读开着时写的） | 内核 |
| `needs_approval` | 链判出要问人：不问，当场了结（设计 39 MC4） | 内核 |
| `cancelled` | 父级先结束了（前台的调用交回、被打断，后台的任务结束），还在跑的、还在排队的 | 内核 |

**说法**（`tool.result` 的 `human`）：

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `key` | 字符串 | 必有 | 哪一句。前一截是字放在哪：`core` 是内核的，`software/<软件包>` 是软件包的；后一截是那里 `human/<语言>.json` 的 `said` 下的名字。例如 `core/tool-results/unattended`、`software/basesystem/read/lines` |
| `fields` | 字符串到字符串 | 空的不写 | 换进去的字段，值都是字符串。写出去照字段名排 |

- 记进日志以后原样回放；头照自己的语言换成字，换一种界面语言照样换得出（`store.md`）。
- 代码里 `Said::new(key)` 造一句，`.with(字段, 值)` 再换进一个字段。

**效果**（`tool.result` 的 `effects`）：每一项用 `kind` 分开，`kind` 写在最前。

| `kind` | 格 | 是什么 |
|---|---|---|
| `file.read` | `path`，必有 | 读了一个文件：换成真实位置以后的绝对路径 |
| | `lines`，可以没有 | 读了第几行到第几行，`[从, 到]`，从 1 数起，含两头；正好两个整数。一行都没显示的（空文件、过了结尾）没有 |
| | `hash`，必有 | 读的时候整份文件的内容哈希，读了一段的也是整份的：改之前照它核对 |
| | `skill`，可以没有 | 读的是开着的技能的 `SKILL.md`：技能的名字（施工 X-10 下）。执行器照开着的技能文件夹认，压后照它重建（`compaction.md` 第九条）；别的文件没有 |
| | `display_name`，可以没有 | 读的那一刻这个技能给人看的名字，照语言（`{"en": …, "zh": …}`，同 `SKILL.md` 的显示名；施工 9-8 五补）：头的时间线照它写，卸了包、改了名字照旧。没写显示名的技能、别的文件没有 |
| `file.changed` | `path`，必有 | 改了一个文件（新建、覆盖、编辑） |
| | `before` | 改前的内容的哈希。新建的写 `null`；没有这一格的，也当新建读 |
| | `after`，必有 | 改后的内容的哈希 |
| | `before_text`、`after_text`，可以没有 | 改前、改后的原文（施工 V-18，`03-事件模型.md` E4）：那一边是 UTF-8、不长过 32 KiB（32,768 字节）的才写，这时它不另存 blob；新建的改前、大的、不是 UTF-8 的不写，照哈希取 blob。读的一方先用它，它的哈希和 `before`、`after` 对不上的当没写（`protocol.md` 的 `view.detail`）。有效历史不留（`kernel/history.md`「有效历史收事件」第 9 条）。以前的日志没有 |
| | `too_big`，可以没有 | 改前、改后有一边长过 1 MiB（`DIFF_MOST_BYTES`），那一边只记了哈希、没存 blob（施工 AUD-9）：`view.detail` 不去取，差异照 `too_big` 说。只写 `true`，没有的不写、字节和以前一样；以前的日志没有，照存了 blob 读 |
| `file.trashed` | `path`，必有 | 移进了回收站：移走之前的位置 |
| | `trash`，必有 | 回收站里的位置，各平台自己的写法：撤销时照它移回来 |
| `job.started` | `job`，必有 | 任务编号（`kernel/ids.md`）：派出去的那次调用报一条，这就是任务开始的记录，不另记事件（`agents.md`，施工 7-1） |
| | `what`，必有 | `command` 后台命令，`agent` 子代理；不认识的原样留着 |
| | `title`，必有 | 调用时给的 `description`，头显示用 |
| | `session`，可以没有 | 子代理的会话编号：`agent` 必有，`command` 没有，不认识的种类不管，由账本查 |
| | `foreground`，可以没有 | 前台跑的子代理（施工 T-1 下）：后台运行关着的会话派的，内核记结果时照策略填，派它的那一步等它报回来、回报不叫醒；后台的、以前的日志不写 |
| | `fork`，可以没有 | fork 子代理（施工 A-F 补，`agents.md`「一补、fork 子代理」）：`subagent` 写了 `fork` 派出去的，写 `true`，头照它换图标；普通子代理、后台命令、以前的日志不写 |
| `job.messaged` | `job`，必有 | 给这个任务编号的子代理留了言（施工 7-7，`agents.md` 第六条）：`send_message` 那次调用报一条，它欠一份回报。对得上这个会话派的一个子代理，由账本查 |
| `peer.watch` | `session`，必有 | 订了别的会话的「空了告诉我」（施工 C-1，`cross-session.md`「效果 peer.watch」）：被等的会话的整个编号。`send_message` 写 `notify_when_idle` 的那次调用报一条（施工 C-6），这就是订的记录，账本照它算在等哪几个会话、从带着这次调用的那条回复（`message.assistant`）的时刻算起（施工 FX-6，原来是这条结果的时刻）；不是这个会话自己，由账本查 |
| `todo.written` | `todos`，必有：照先后的每一项 `{"content": 一句话, "status": "pending"、"in_progress"、"completed"}`，不认识的状态原样留着 | 换上的整份待办（施工 D-3，原来是 `todowrite` 写的；2026-12-09 `todowrite` 撤掉了，出厂的东西不再写它，旧日志里的照读，扩展报的照 `providers.md` 只查写法收下）：全部做完、清空的是空列表。`done`，可以没有（施工 D-3 补）：因为全部做完而清空的，清空前那一份，写法同 `todos`；空的不写。有效历史另记一张表，当前的清单是最近一份没撤掉的（`kernel/session.md`「待办」）；不发给模型 |
| `package.state` | `package`，必有；`state`，可以没有（没有的当 `{}`） | 扩展的工具结果带的包的会话状态（施工 TW-1）：写法同事件 `package.state` 的 `body`。有效历史照每个包最近一份没撤掉的算（`history/states.rs`），交给头、压缩时把 `note` 写进检查点 |
| `file.shown` | `path`、`name`、`media_type`、`size`，必有；`modified`、`title`、`language`、`width`、`height`，可以没有（`modified` 施工 SW-1 起都写，以前记的没有） | `show` 给人看了一个文件（施工 D-5，`tools/show.md`）：施工 SW-1 起不存内容，只记真实路径、展示那一刻的大小和修改时间，头照这几格选怎么显示、照 `path` 或 `session.shown` 读，同一个 `path` 再来一条换掉那一张；以前记的多一格 `blob`，照样读得进（不认、不写出去）；不发给模型，内核不读 |

- 改前改后的内容：小的由执行器照原文写进 `before_text`、`after_text`，超过 1 MiB 的只记哈希、标 `too_big`，别的存成 blob；效果里都有它们的哈希（`session/tools.md` 第 2 条）。
- 缺了 `kind`、认识的种类缺了必有的格、哈希或者任务编号不合写法的，读不进来。
- 不认识的种类，例如第三方的工具报来的，整块原样留着，内核不解读。
- 扩展的工具交的效果（施工 XG-1 上，`providers.md`「扩展交的效果」）：协议端点查过才交给执行器，只收文件的三种和 `todo.written`，路径要是这次调用过了链的，改前改后、读的哈希由核心自己读；从这里往下和内置工具交的分不出来。
- 她看过的文件照效果记（`session/actor.md`）。施工 U-1 起撤销不再照效果改回文件。`job.started`、`job.messaged`、`peer.watch`、`todo.written`、`package.state`、`file.shown` 不改回什么，撤销时也不算改过文件。
- `job.started` 的编号整份日志里不重复，撤掉的回合里的也算，由账本查（`kernel/history.md`）。

**`tool.approval_requested`**：请人确认一次调用。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `call_id` | 调用编号 | 必有 | 请人确认的是哪一次调用 |
| `access` | 访问类别 | 必有 | 要的是哪一类访问（`kernel/tools.md`）。收紧成只读时，要写入的当场拦下 |
| `rule` | 原样的 JSON | 可以没有 | 提的放行规则：选本会话都允许、这个工作区以后都允许时，放行的就是它。没提的，只能选允许这一次或者拒绝 |
| `detail` | 原样的 JSON | 可以没有 | 给头看的：为什么要问 |
| `nested` | 正整数 | 可以没有 | 脚本里调的（施工 M-7 上）：`call_id` 是父级那次调用，这是嵌套调用的序号，拼起来是 `tool.nested` 的编号；直接调用的没有，以前的日志没有 |
| `expires_at` | 时刻 | 可以没有 | 到这一刻还没人确认就自动拒（施工 CD-1，`kernel/asking.md`「到时没人确认」）：记请求的时刻加这一轮配的等多久；头照它画倒计时。配了一直等的没有 |
| `driver` | `{seen, index}` | 可以没有 | 扩展驱动在一次请求进行中问的（施工 ACP-8，`kernel/asking.md`「驱动问的确认」）：画在第 `seen` 次请求的第 `index` 块供应商侧工具上。这时 `call_id` 是 `call_<这一条的序号>_1`，不对着调用，不会有结果。工具调用的确认、以前的日志没有 |

`rule`、`detail` 的写法由提问的模块定，内核原样记，不看里面（权限策略写的样子见 `session/guard.md` 第五条）。例如越过沙盒跑一条命令（施工 D-4）：`{"call_id":"…","access":"execute","detail":{"command":"touch ~/Downloads/x.txt","sandbox":false,"title":"Create a file","tool":"shell"}}`，没有 `rule`：只能选允许这一次或者拒绝。装包（施工 F-10 下，`tools/package.md`）：`{"call_id":"…","access":"install","detail":{"install":"/home/me/work/notes","preview":{"package":"notes","skills":["take-notes"],"scripts":["dice"],"files":3,"size":713},"tool":"package"}}`：`preview` 是装之前看一眼的那一份（同 `package.install` 带 `preview` 的回应；卸的是 `package.remove` 带 `preview` 的），头照命令行 `miyu pkg install` 那样列；也没有 `rule`。

**`tool.approval_decided`**：人对一个请求的决定。到时没人确认的（施工 CD-1），内核替人拒绝：`by` 是内核，`decision` 是 `deny`，没有 `reason`。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `call_id` | 调用编号 | 必有 | 决定的是哪一次调用的请求 |
| `decision` | 取值 | 必有 | `once` 允许这一次；`session` 本会话都允许；`workspace` 这个工作区以后都允许；`deny` 拒绝，拒绝以后她接着干 |
| `nested` | 正整数 | 可以没有 | 决定的是脚本里调的那一件（施工 M-7 上），同请求的 |
| `reason` | 字符串 | 可以没有 | 拒绝的理由，会写进给她看的结果。只跟着拒绝 |
| `attachments` | 块的列表 | 空的不写 | 拒绝时附的图、文件（施工 Q-A），接在理由后面进结果。只跟着拒绝；以前的日志没有 |

**`question.asked`**：一个在跑的调用请人回答一组题。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `call_id` | 调用编号 | 必有 | 问的是哪一次调用 |
| `questions` | 题的列表 | 必有 | 一组题，照先后。几道都行，内核不设上限 |

一道题：

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `header` | 字符串 | 可以没有 | 顶上那一排标签里的短名字 |
| `question` | 字符串 | 必有 | 问的话 |
| `options` | 选项的列表 | 空的不写 | 几个选项，也可以一个都没有：人总能自己写 |
| `multiple` | 布尔 | 不写是假 | 能多选的写 `true` |

一个选项：`label` 字符串，必有，一行标题，回答里写的就是它；`description` 字符串，可以没有，一行说明；`preview` 字符串，可以没有，一段文字画（代码片段、界面草图），头照等宽字显示，内核原样记（施工 D-2，2026-09-29 项目主人定）。

**`question.answered`**：人对一组题的回答。`call_id` 必有，回答的是哪一次调用的题；`answers` 必有，照题目的先后一道一条：

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `picked` | 字符串的列表 | 空的不写 | 选了哪几项，写选项的标题 |
| `text` | 字符串 | 可以没有 | 自己写的 |
| `notes` | 字符串 | 可以没有 | 补的一句备注，不选「其他」也能写（施工 D-2，照 Claude Code，2026-09-29 项目主人定） |
| `attachments` | 块的列表 | 空的不写 | 这道附的图、文件（施工 Q-A），同用户消息的附件；以前的日志没有 |

`picked`、`text`、`attachments` 都没有，就是这道没答。

**`context.injected`**：注入进上下文的一块事实。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `kind` | 事实块的类别 | 必有 | 这一块的类别。内核注入的有 `env`、`permission`、`session`（施工 1-13 再补）、`reply_cut`、`output_limit`（施工 3-10）五类（`kernel/request.md`）；模块交的有记忆的 `memory`（施工 R-4 上，`memory.md` 第三条）；扩展经 `session.respond`、`session.note` 交的，类别由它定（施工 O-14 上、补） |
| `text` | 字符串 | 必有 | 发给模型的原文：标签外壳、转义都已经做好，以后一字不改地回放 |
| `refs` | 字符串的数组 | 可以没有 | 交它的模块记下的编号（施工 R-4 上：记忆写这一块里那几条的编号）。内核不解读、不进请求，原样记，回合开始原样交回给挂接点（`RunTurnStartHooks` 的 `present`）；空的不写，以前的没有这一格，读进来写出去一字不差 |

| `after` | 布尔 | 可以没有 | 排在触发这一轮的那句话后面（施工 X-16 补：扩展经 `user.append` 交的写真）。假的不写这一格，以前的没有，读进来写出去一字不差 |
| `keep` | 布尔 | 可以没有 | 常驻：压缩、清空以后内核再注入一次（施工 KF-1：扩展经 `session.note`、`session.respond` 交的写真，内核补的那一块照写真，`kernel/request.md`「事实」第 8 条）。假的不写这一格，以前的没有，读进来写出去一字不差 |

放在请求里的哪个位置，由投影照日志的先后、回合的触发、类别和 `after` 推出来：内核的提醒、`after` 是真的排在触发那句话后面，别的排前面。

**`context.compacted`**：压缩的检查点。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `upto` | 序号 | 必有 | 检查点替代到哪个序号为止，这一条也替代掉。之后的事件照常排在检查点后面 |
| `summary` | 字符串 | 必有 | 摘要的正文，模型写的，草稿已经剥掉，内核不解读；混合压缩的是清单（看 `outline`）。清空的是空的，照样写出这一格：只有 `trigger` 是 `clear` 的能空，账本查（`kernel/history.md`，施工 6-8 补） |
| `trigger` | `auto`、`manual`、`overflow`、`clear` | 可以没有 | 为什么压：到线了、人要的、供应商报超长、人要清空。以前的日志里没有，当作 `auto`；不认识的原样留着。现在内核写 `auto`（施工 6-2 上）、`manual`（施工 6-8）、`overflow`（施工 6-7）、`clear`（施工 6-8 补，`compaction.md` 第十四条） |
| `instructions` | 字符串 | 可以没有 | 手动压缩时人附的要求，原样；没附的、只有空白的没有（`compaction.md` 第七条第 3 条，施工 6-8） |
| `notes` | 字符串 | 可以没有，没有就是空的 | 代码写的几段：读过、改过的文件清单，取回指路，太大没重读的（`compaction.md` 第八条）。写的时候拼好，以后逐字节回放（施工 6-5） |
| `restored` | 数组 | 可以没有，没有就是空的 | 压后重读的文件，照渲染的先后，一个一项：`path` 照清单的写法、`blob` 原文的哈希、`tokens` 估出来的（施工 6-5） |
| `refills` | 整数 | 可以没有 | 压完很快又到线，连着的第几次；不是的没有（`compaction.md` 第十条第 5 条，施工 6-6 上） |
| `prepared` | 布尔 | 可以没有 | 换上的是提前在后台压好的那一份（施工 6-11 三补，`compaction.md` 第十五条第 3 条）：头照它不画压缩的结果。当场压的、以前的日志没有的是假，不写 |
| `truncated` | 整数 | 可以没有 | 摘要请求太长、截掉最老的几组才写成的：一共截掉了几组（`compaction.md` 第三条第 10 条，施工 UP-2），头照它写「最早的一段没进摘要」。没截过的、以前的日志没有的不写，字节和以前一样 |
| `outline` | 对象 | 可以没有 | `summary` 是混合压缩写的清单时，由哪几截拼成（施工 CT-5，`compaction.md` 第十六条）：`early` 最早几轮合成的摘要、`turns` 一轮一截的清单、`current` 没走完那一轮的摘要，没有的不写；每一截 `{"upto":<讲到第几条>,"bytes":<几个字节>}`，照这个先后接起来就是整份 `summary`。整份是摘要的、以前的日志没有的不写 |

**`context.compaction_paused`**：暂停了自动压缩（`compaction.md` 第十条，施工 6-6 上）。不进上下文；有效历史里、最近一次压缩那一条以后写下了它，就是暂停着。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `reason` | `failures`、`too_large` | 必有 | 连续失败；压完很快又到线。不认识的原样留着 |
| `failures` | 整数 | 可以没有 | `failures` 的：连着失败了几次 |
| `entry` | 序号 | 可以没有 | `too_large` 的：估得最大的那一条 |

摘要外面那层包装、重读的文件那一块的头尾是投影的模板（`resources/core/checkpoint-open.txt`、`checkpoint-close.txt`、`checkpoint-end.txt`、`compaction/restored-*.txt`），不存在这里；重读的原文在 blob 里。

**`model.called`**：一次模型请求的记录，出错的也记。写在这次请求的回复后面；这一轮就此结束的，`turn.ended` 跟在它后面。压缩的摘要请求也记一条，`seen` 是它替代到的 N，没有回复；取到了摘要的，`context.compacted` 跟在它后面（`compaction.md` 第三条第 12 条）。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `seen` | 序号 | 必有 | 这次请求看到了第几条为止，也是这次请求的名字。有回复的，和回复的 `seen` 一样 |
| `endpoint` | 供应商 | 可以没有 | 发给了哪个供应商。没发出去就失败了的没有 |
| `model` | 模型 | 可以没有 | 发给了哪个模型。同上 |
| `request` | 内容哈希 | 可以没有 | 驱动编码以后的请求字节的 SHA-256。同上：这三格是执行器报「发出去了」时一起报来的，没报过的三格都没有 |
| `sent` | 内容哈希 | 可以没有 | 真发出去的字节的 SHA-256（施工 MD-2，设计 66 第七节第 3 条）：扩展提供的驱动编线上的字节，核心看不见，它在回答里报，随说完了交来（`ModelEnded`、`AsideEnded` 的 `sent`）。内置驱动的、没报的没有；以前的日志没有这一格 |
| `messages` | 整数 | 必有 | 统一的请求里有几条消息 |
| `estimate` | 整数 | 可以没有 | 发这一次主请求时整份请求的本地估算，不带锚、不乘倍数（施工 CT-2，`compaction.md` 第一条第 4 款）：和 `usage` 配成一对，算估算和真值的倍数。摘要请求、辅助请求、没发出去的不写，以前的日志没有这一格 |
| `first_difference` | 第一处不同 | 可以没有 | 和这个会话上一次请求比，第一处不同在哪。只是接着加的、前面没有请求可比的（载入以后的第一次也是）没有 |
| `usage` | 用量 | 可以没有 | 供应商没报的没有；被打断的没有 |
| `cost` | 金额 | 可以没有 | 这一次花了多少（施工 8-15，`models.md`「事件」）：执行器照价格、倍率算好，随说完了交来，内核原样记下。没报用量的、哪一项用了却没有价格的、单写了思考价的、被打断的没有；以前的日志没有这一格 |
| `first_token_ms` | 整数 | 可以没有 | 从请求发出去到第一段增量的毫秒数。没发出去的、一段增量都没来的没有 |
| `duration_ms` | 整数 | 可以没有 | 从请求发出去到说完的毫秒数，被打断的算到打断为止。没发出去的没有 |
| `blocks` | 块的起止的数组 | 可以没有 | 回复里每一块从哪一刻开始、到哪一刻收全，照这次请求写成的 `message.assistant` 的块的先后，一块一项。没写回复的没有；以前的日志没有这一格（施工 2-3 补） |
| `result` | 取值 | 必有 | `ok` 说完了；`error` 出错；`interrupted` 被人打断；`superseded` 一个字都还没回就来了人的消息，撤掉重发了（施工 4-15） |
| `error` | 出错 | 可以没有 | 出错的分类、原话，有的话还有 HTTP 状态码；只在出错时有 |
| `compaction` | `auto`、`manual`、`overflow` | 可以没有 | 这是哪一种压缩的摘要请求；主请求没有。以前的日志没有这一格（施工 6-6 上） |
| `purpose` | `recap`、`title`、`compaction`、`memory` | 可以没有 | 辅助请求的用途（施工 3-8 四补，`26-提示词.md` J6）：回顾，起标题（施工 3-8 五补），提前压好的摘要（施工 6-11 上，`compaction.md` 第十五条：不带 `compaction` 那一格，不数进熔断）；`memory` 是整理会话的主请求（施工 D-1 上），不算辅助请求，照会话记用量时用途记成记忆。主请求、摘要请求没有；以前的日志没有这一格。不认识的原样留着，也算辅助请求 |
| `truncated` | `true` | 可以没有 | 回复写到了输出上限、没写完（施工 3-10）：驱动报的照写，出错收的那一次（连着到了次数）也写；没有的不写，以前的日志没有这一格 |
| `fell_back` | `true` | 可以没有 | 旁路请求退到了会话的模型（施工 Q-2，设计 43 第三节第 3 条）：登记的档位池全在冷却、试过都出了会换人的错，这一次发给了会话的模型；没退的不写，以前的日志没有这一格 |
| `cut` | 截掉的一段的数组 | 可以没有 | 回复里截掉的「模型编的下一轮」（施工 FT-1，`kernel/session.md`「截掉模型编的下一轮」）：一块字截了一处记一项，照块的先后，每项 `{block, at, bytes, role}`：`block` 流里的第几块（同 `model.delta` 的 `index`，整块都是编的回复里就没有这一块）、`at` 从这一块原文的第几个字节起（角色词那一行的行首）、`bytes` 截掉多少字节（到原文末尾；截完又去掉的末尾空白不算）、`role` 那个角色词的小写（`user`、`assistant`、`system`、`human`、`tool`，不认识的原样留着）。截掉的原文不记。没截的不写，以前的日志没有这一格 |
| `thinking_dropped` | `{driver, blocks}` | 可以没有 | 发回去的思考被供应商当成绑在别的对话上拒了（施工 AN-1，`kernel/session.md`「思考被拒，去掉重发」）：从这一次起，驱动家族 `driver` 的、在第 `seen` 条及以前产生的思考不再回传，内核当场去掉它们重发一次；`blocks` 是这一次请求里发回去的这一家的思考块数，运行日志照它记。只记在出错、没写成回复、真发回过这一家思考块的主请求、摘要请求上；没有的不写，以前的日志没有这一格 |

- 带 `purpose` 的是辅助请求（`ModelCalled::aside()`；`memory` 除外，那是整理会话的主请求）：它和主对话无关，她没在这次请求里听到什么，它报的用量也不是主对话的大小。所以用量的锚（`compaction.md` 第一条）、排着的话她听到没有（`kernel/history.md`）、压缩的边界（`compaction.md` 第三条第 2 条）、渲染时回合开始的那几块（`kernel/request.md`「组装」）都不看它。它不带 `turn`、没有回复，`seen` 是它照到的那一条，`first_difference`、`blocks` 没有。回顾的 `cause` 是要它的命令；起标题、提前压好的没有 `cause`（内核自己要的）。
- `first_difference` 在代码里装在盒子里（施工 3-8 四补）：它多半没有；`purpose` 加进来以后 `model.called` 比别的种类大出两百字节，clippy 的 `large_enum_variant` 拦下了。JSON 的写法不变。`cost` 照样装在盒子里（施工 8-15），`thinking_dropped` 也是（施工 AN-1）。

金额（施工 8-15，代码在 `event/cost.rs`）：

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `amount` | 数 | 必有 | 这一次花了多少，币种照 `currency`，不取整 |
| `currency` | 字 | 必有 | 那一份价格的币种：目录的是 `USD`，手写的照写的 |
| `price` | `{input, output, cache_read, cache_write}` | 必有 | 实际用的那一档价格，每一百万 token，只写有的几项 |
| `multiplier` | 数 | 必有 | 乘的倍率 |
| `source` | 字 | 必有 | 价格从哪来：`catalog:<供应商>/<模型>`、`config:<文件>:<行>`、`local` |
| `above` | 整数 | 可以没有 | 用了按上下文分档的价格：是超过多少 token 的那一档 |

- 这几个数在代码里是 `Real`：双精度，照位比相等（`ModelCalled`、内核的输入都要能比）。写出去整数值写成整数（`1` 不写 `1.0`），别的照最短能读回原值的写法。

第一处不同：

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `part` | 取值 | 必有 | `tools` 工具面；`system`；`message` 一条消息 |
| `index` | 整数 | 可以没有 | 第几条消息，从 0 数起。只有 `message` 有 |
| `role` | 取值 | 可以没有 | 那一条的角色：`user`、`assistant`、`tool`；这一次少了的，是上一次那一条的角色。只有 `message` 有 |

先比工具面，再比 system，再一条条比消息（`kernel/request.md` 的指纹）。

块的起止：`start_ms` 这一块第一段增量到的时刻，`end_ms` 它最后一段增量到的时刻，两格都必有，都是从请求发出去算起的毫秒数，和 `first_token_ms` 同一个起点。收块的 `End` 不算：驱动流完了才一起收块（`drivers/openai-chat.md`「收尾」第 2 条），算上它，每一块都收在流的末尾。时钟往回拨了，早于发出去的算 0，`end_ms` 不往回挪。被打断、出错收的半截，照留下的那几块记；流里有、回复里不要了的块（空块、没收全的工具调用、出错时去掉的工具调用）不记。形状 `[{"start_ms":640,"end_ms":2310},{"start_ms":2330,"end_ms":2980}]`。头照它写「已思考 N 秒」：思考那一块的 `end_ms` 减 `start_ms`。以前的日志没有这一格，照读，写出去还是没有（施工 2-3 补）。

用量：`uncached` 没命中缓存的输入、`cache_read` 缓存读取、`cache_write` 缓存写入、`output` 输出（含思考），四格都必有，都是 token 数。另有一格可以没有的 `reasoning`（施工 2-3 再补）：输出里思考占了多少，已经算在 `output` 里；供应商报了、不是 0 才写（OpenAI 兼容对话接口的 `completion_tokens_details.reasoning_tokens`、Responses 的 `output_tokens_details.reasoning_tokens`；Anthropic 不另报），头照它写「思考 N 词元」。以前的日志没有这一格，读进来再写出去一字不差。还有一格可以没有的 `context`（施工 ACP-1，设计 73 第三节）：这一次调用结束时上下文一共多少 token，扩展驱动一次调用里来回请求几次时另报的（四格是几次加起来的、记账照它们，上下文只是最后一次那么大）；判满、估算的锚照它（`estimate::anchor`），没有的照四格加起来；内置驱动不报，没有的不写。

出错：`class` 分类、`message` 原话，两格都必有；原话给查问题的人看，不进上下文。`status` 是供应商回的 HTTP 状态码，整数，可以没有：连不上的、流里报的错、内核自己查出来的都没有。形状 `{"class":"other","message":"HTTP 404: …","status":404}`。头照它分 429、402、404 说人话，不从原话里抠；分类不看它。以前的日志没有这一格，照读，写出去还是没有（施工 3-5 三补）。`retry_after_ms` 是供应商说了还要等多久才能再来，毫秒，可以没有：照驱动认的那几种写法（头 `retry-after-ms`、`retry-after`，原话里的 `try again in …`）；池里的都在冷却的 `cooling` 是最早恢复的那一个还要多久。形状 `{"class":"auth","message":"HTTP 429: Free usage limit reached. …","status":429,"retry_after_ms":59321000}`（OpenCode Zen 免费档用完了，2026-10-22 实测）。给头告诉人什么时候回来，不拿来等：内核等不等照端口交的要等多久，最多 2 分钟（`kernel/session.md`），额度用完的（`auth`）不重试。以前的日志没有这一格，照读，写出去还是没有（施工 3-5 四补，项目主人 2026-10-22 要的）。

| `class` | 是什么 | 谁分的 |
|---|---|---|
| `retryable` | 可重试 | 驱动 |
| `stalled` | 卡住了（施工 YC-3，压测 F3）：原来连上了却一直不出新的内容、等满空闲超时的，驱动扩展长时间没动静的，执行器报它；施工 TO-2 起执行器不照安静多久判错，不再报，扩展驱动在回答里明着报的照收，以前的日志里也有。照可重试再来，同一步连着两次卡住就不再来 | 扩展驱动（以前的执行器） |
| `rate_limited` | 限速 | 驱动 |
| `context_too_long` | 上下文超长 | 驱动 |
| `auth` | 认证失败 | 驱动 |
| `quota` | 额度、余额用完（施工 Q-4 中从 `auth` 里分出来）：重试没用，池里冷却到供应商说的重置时刻、换别的成员 | 驱动 |
| `content_policy` | 被内容策略拦截 | 驱动 |
| `image_too_large` | 图片太大，供应商拒了整个请求（施工 IMG-1）：Anthropic 一次请求里的图超过 20 张时有一张一边超过 3000 像素、一边超过 8000、一张超过 5 MB。日志里还带着这张图，重试、压缩都没用，不再来；头的出错说明在原话前面叫人撤回带图的那一轮或者清空上下文（`view.md`） | 驱动 |
| `other` | 其他：驱动分不进上面几种的 | 驱动 |
| `bad_stream` | 增量对不上，或者执行器的回报先后不对：驱动或执行器的错；流里有一段不是 JSON 的，驱动也分成它 | 内核；驱动 |
| `empty_reply` | 回复里一个块都没有；回顾的回复里没有正文（施工 3-8 四补） | 内核 |
| `bad_summary` | 摘要请求的回复里取不出摘要：空的，或者调了工具（施工 6-2 上） | 内核 |
| `compaction_paused` | 自动压缩暂停着，这一次请求明知放不下，没发（施工 6-6 上） | 内核 |
| `output_limit` | 回复连着几次写到输出上限（施工 3-10）：第 4 次照出错收，不再来 | 内核 |
| `no_model` | 没有能用的模型：`models.chat` 没配、会话的引用解析不出也退不回去、那一家用不了、key 一个都取不到。没发出去，没有 `endpoint`、`model`、`request`，不再来（施工 8-6，`models.md`「事件」） | 执行器（会话的路由） |
| `cooling` | 候选不止一个，全在冷却：没发出去，没有 `endpoint`、`model`、`request`；原话写每个候选为什么、到什么时候。能再来：等到最早恢复的那一个（施工 8-9，`models.md`「怎么走」第五条第 6 条） | 执行器（会话的路由） |

**`job.reported`**：后台命令结束了（施工 7-1，`agents.md`）。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `job` | 任务编号 | 必有 | 哪一个后台命令：对得上一条 `command` 的 `job.started`，由账本查 |
| `reason` | 取值 | 必有 | 为什么结束，下表 |
| `exit_code` | 带符号的整数（`i32`） | 可以没有 | 退出码，照系统交回的原样（`ExitStatus::code()`）：Windows 上的 NTSTATUS 是负的，例如 `-1073741819`。被信号杀掉的没有 |
| `signal` | 整数（`u32`） | 可以没有 | 杀掉它的信号的编号（Unix），和前台 `shell` 写的 `Killed by signal N` 一样 |
| `by_model` | 布尔 | 不写是假 | 不是人直接停的：她自己用 `jobs` 停的，或者它所在的会话被父会话停下、连它一起停的（施工 7-4）。只跟着 `stopped`，不叫醒她 |
| `duration_ms` | 整数 | 可以没有 | 从起进程到结束的毫秒数。载入时补的 `aborted` 没有：进程什么时候没的不知道 |
| `output` | 内容哈希 | 可以没有 | 整份输出存成的 blob。没存下来的没有 |
| `chars` | 整数 | 可以没有 | 整份输出有多少个字（Unicode 字符），和 `output` 一起有 |
| `tail` | 字符串 | 可以没有 | 输出的最后一段（施工 7-13）：最多 2000 个字，从那以后的第一个行首切（换行落在这一段的前一半里才切）；整份不超过 2000 个字的就是整份。和 `output` 一起有；以前的日志没有，最后一段是二进制的也没有（施工 SH-5），照没有渲染 |

| `reason` | 是什么 |
|---|---|
| `exited` | 自己退出了，被信号杀掉的也算 |
| `stopped` | 被停掉了：人停的，或者她自己用 `jobs` 停的、连着父会话一起停的（`by_model`） |
| `undone` | 撤销派它的那一轮时停掉的 |
| `restarted` | 有计划的重启停掉的 |
| `aborted` | 核心崩了，进程跟着没了：载入时补（不变量 8） |
| `timed_out` | 跑到了最长时间，停掉的（施工 7-12 下，`agents.md`「后台命令」第 7 条） |
| `too_large` | 输出超过了上限，停掉的（施工 7-12 下） |
| `too_chatty` | 监视的命令最近一小时记满了 120 条 `job.lines`，停掉的（施工 MN-1 上，`agents.md` 第四条第 8 条） |

不认识的原样留着。哪一种都算结束：之后这个任务不再报。`by` 照原因记（2026-09-30 定，`kernel/session.md`「回报」第 2 条）：`exited`、`timed_out`、`too_large`、`too_chatty` 是起它的那次调用，`stopped` 是停它的人或者停它的那次 `jobs` 调用，`undone` 是撤销的人，`restarted`、`aborted` 是内核。

**`job.lines`**：监视的后台命令（`shell` 写了 `watch`）标准输出出的一批行（施工 MN-1 上，设计 56 第四节，`agents.md` 第四条第 8 条）。不带回合编号；`by`、`cause` 照 `job.reported` 的 `exited`：起它的那次调用、那一轮的命令。账本查它对得上一个还没结束的后台命令。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `job` | 任务编号 | 必有 | 哪一个后台命令 |
| `text` | 字符串 | 必有 | 这一批的行，行和行之间一个 `\n`（`\r\n` 换过），末尾没有；超过 4000 个字的留头尾各一半、中间一行写省了多少个字（`Reports::cut`） |
| `lines` | 整数 | 必有 | 这一批原来有几行；她忙着时合成的是合进来的几批加起来的 |
| `omitted` | 整数 | 必有 | 截掉了多少个字（Unicode 字符），没截的是 `0` |

样本 `internal/designs/samples/events/job.lines.jsonl`：

```json
{"seq":107,"at":"2026-09-25T07:53:02.000Z","kind":"job.lines","by":{"kind":"tool","call_id":"call_100_1"},"cause":"cmd-6f92","body":{"job":"j1","text":"FAIL tests::tmpdir (macOS)\nFAIL tests::symlink (macOS)","lines":2,"omitted":0}}
```

**`shell.ran`**：人用 `!` 打的一条命令跑完了（施工 SH-1 上，设计 57 第四节第 2 条，`kernel/session.md`「人跑的命令」）。`by` 是内核；`cause` 照那句话的，打断、重启时补的照打断的命令、那一轮的。在哪一轮跑的带那一轮的编号，撤掉那一轮就跟着撤；不带效果：命令改了的文件照「外面改的」算。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `message` | 序号 | 必有 | 哪一句：那条写了 `shell` 的 `message.user` |
| `exit` | 整数 | 自己退出的才有 | 退出码，照系统交回的原样（带符号） |
| `signal` | 整数 | 被信号杀掉的才有（Unix） | 信号的编号 |
| `duration_ms` | 整数 | 必有 | 从起进程到结束的毫秒数；没跑起来的（补的）是 `0` |
| `text` | 字符串 | 必有 | 输出：标准输出、标准错误合在一起，`\r\n` 换成 `\n`，太长的照前台 `shell` 的截法留头尾、中间一行写省了多少；起不来的是为什么 |
| `omitted` | 整数 | 必有 | 截掉了多少个字（Unicode 字符），没截的是 `0` |
| `reason` | 字符串 | 异常结束的才有 | `timed_out` 跑到 120 秒整组杀掉了（施工 TO-1 起人跑的命令不限时，只在老日志里有）；`interrupted` 人打断了，在跑的整组杀掉、带着到这时的输出，排着没跑、也不接着发的没有输出；`aborted` 核心重启了或者崩了，没跑完、不重跑（重启时记，崩了的、重启以后不接着干的载入时补）。不认识的原样留着 |

样本 `internal/designs/samples/events/shell.ran.jsonl`：

```json
{"seq":184,"at":"2026-11-04T08:10:00.130Z","kind":"shell.ran","turn":181,"by":{"kind":"kernel"},"cause":"cmd-a91c","body":{"message":180,"exit":0,"duration_ms":130,"text":" M src/main.rs\n?? notes.md\n","omitted":0}}
{"seq":190,"at":"2026-11-04T08:14:20.000Z","kind":"shell.ran","turn":187,"by":{"kind":"kernel"},"cause":"cmd-b02d","body":{"message":186,"duration_ms":120000,"text":"Compiling miyu v0.1.0\n","omitted":0,"reason":"timed_out"}}
```

**`child.reported`**：子会话的回报（施工 7-1，`agents.md` 第二条）。`by` 是那个子会话（`{"kind":"session","id":<子会话>}`），由账本查。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `job` | 任务编号 | 必有 | 哪一个子代理：对得上一条 `agent` 的 `job.started`，由账本查 |
| `session` | 会话编号 | 必有 | 子会话，和那条 `job.started` 记的一样 |
| `reason` | 取值 | 必有 | 下表 |
| `text` | 字符串 | 必有 | 那一轮最后的回答，超过 `jobs.report_chars` 的留头尾各一半。一个字都没说就结束的是空的 |
| `truncated` | 布尔 | 不写是假 | 正文截过 |
| `person` | 布尔 | 不写是假 | 那一轮里人插过话，或者那一轮是人开的、里面进过父会话的留言（`agents.md` 第二条第 4 条） |
| `by_model` | 布尔 | 不写是假 | 同 `job.reported`：只跟着 `stopped`，不是人直接停的（她用 `jobs` 停的、连着父会话一起停的），不叫醒她（施工 7-4） |
| `running` | 任务编号的数组 | 可选 | 记下这一条的那一刻，父会话派的别的子代理里还在跑的，照编号；空数组是一个都没有（施工 SA-1，#91）。父会话的内核记下时填，子会话交来的不算数；以前造的快照没有那几份字的会话不写（`kernel/session.md`「回报」第 4 条）。渲染成回报末尾那一句（`request.md`「回报」第 4 条） |

| `reason` | 是什么 |
|---|---|
| `done` | 那一轮结束了：走完的，出错、到了步数上限结束的也算 |
| `stopped` | 被停掉了 |
| `undone` | 撤销父会话派它的那一轮时停掉的 |
| `aborted` | 核心崩了，它那一轮没走完：载入时补 |

- 不认识的原样留着。
- 子会话交来的命令编号是 `<子会话>/report/<报的那一轮>`（施工 7-6）：`cause` 就是它，子会话的哪一轮看它；同一份再交，父会话照它认出是重的，不再记（`kernel/session.md`「回报」第 10 条）。
- 一个子代理可以报好几次：父会话留言叫醒它，那一轮结束时再报（`agents.md` 第六条）。以 `stopped`、`undone` 报过的不再报，被停掉的不会再起来；`aborted` 以后还能再报（`agents.md` 第八条），不认识的也不拦。

**`peer.idle`**：等的那个会话空下来了，或者等不到了（施工 C-1，`cross-session.md`「事件 peer.idle」），记在等的那一边。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `session` | 会话编号 | 必有 | 等的是哪个会话 |
| `reason` | 取值 | 必有 | 下表 |
| `status` | 字符串 | 可以没有 | `idle` 的才有：它最近结束的那一轮最后一条有字的回复的第一行，截到 `peers.status_chars`。没说话的不写 |

| `reason` | 是什么 | `by` |
|---|---|---|
| `idle` | 空下来了 | 那个会话 |
| `expired` | 订了 `peers.watch_hours`（12 小时）没等到，作废了 | 内核 |
| `gone` | 那个会话不在了 | 内核 |

- 不认识的原样留着：新版本才有的，也算等到了头，账本不查它的 `by`（`kernel/history.md`）。
- `by` 由账本查：这时在等 `session`，`idle` 的是那个会话、`expired`、`gone` 的是内核（`kernel/history.md`）。
- `cause`：`idle` 的是交来通知的那个命令，`<被等的会话>/idle/<等的会话>/<等的那一边记下这次订的那条工具结果的序号>`；`expired`、`gone` 的是订它的那一轮的 `cause`（施工 C-6、FX-3，`cross-session.md`「起草时定的」第 53、67 条）。
- 不带回合编号：它是别处来的，撤哪一轮都不拿走（`cross-session.md` 第七条第 2 款）。账本照「带 `turn` 的是正在进行的那个回合」查，不另立规矩，和两种回报一样。
- 名字不叫 `session.*`：渲染表里 `session.*` 一律不进上下文（`kernel/request.md`「组装」第 3 条）。渲染成带标签的一块（施工 C-6，`kernel/request.md`「空了的通知」）。

**`image.described`**：一张图的转述（施工 8-17，`models.md`「怎么走」第十三条）。主对话的模型看不了图，`models.vision` 替它看过，内核记下；以后每次请求照它把图换成这段字。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `blob` | 内容的哈希 | 必有 | 哪一张图：图片块的 `blob` |
| `endpoint` | 供应商编号 | 必有 | 替它看的供应商：一次性入口真发给的那一家 |
| `model` | 模型名 | 必有 | 替它看的模型 |
| `text` | 字符串 | 必有 | 转述的原文，去掉了前后空白。内核不记空的，读的时候不查 |

- `by` 是内核，`cause` 是发这次转述的那一轮的（那一轮没有 `cause` 的不写）。账本不另查。
- 不带回合编号：转述挂在图上，不属于哪一轮，撤哪一轮都不拿走。压缩也不拿走它：内核照日志里的每一条算这个会话转述过哪些图，不看有效历史（`kernel/session.md`「替它看图」）。
- 不渲染：它不是对话的一部分，转述经统一的请求的 `described` 进请求（`kernel/request.md`「替它看的图」）。
- 同一张图记了两条的（照理不会有），用先记的那一条。

：一律不带（2026-09-30 定）：回报不属于哪一轮，带了这一轮的编号，撤这一轮时会跟着被拿走，和「别处来的留着」冲突（`kernel/history.md`「拿走什么」）。账本照「带 `turn` 的是正在进行的那个回合」查，不另立规矩。谁写、到了开不开一轮见 `kernel/session.md`「回报」，渲染成什么样见 `kernel/request.md`「回报」（施工 7-2）。

**`venue.recalled`**（施工 O-13 上，`internal/blueprint/chat.md` 第七条第 2 条）：场所里有人撤回了一条消息。桥经 `events.append` 记，不带回合编号；`by` 是桥这个模块。投影这一步先跳过，O-13 下渲染成群聊近况里那一条的撤回标记。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `msg` | 字 | 必有 | 被撤的那一条的平台编号 |
| `by` | 平台身份 | 必有 | 谁撤的 |

**`venue.delivered`**（施工 O-13 上）：她的一句话实际发到了平台上（出站链洗过的）。桥经 `events.append` 记，不带回合编号；`by` 是桥这个模块。O-13 下照它渲染 `[you]` 行。

| 格 | 写法 | 有没有 | 是什么 |
|---|---|---|---|
| `line` | 会话编号 | 必有 | 哪条线：主线或支线 |
| `turn` | 回合编号 | 必有 | 哪一轮 |
| `to` | 平台身份的列表 | 必有 | 回的是谁 |
| `msg` | 字 | 必有 | 平台给的编号 |
| `text` | 字 | 必有 | 发出去的正文 |
| `images` | 内容哈希的列表 | 有图才有 | 带的图 |

### 怎么走

1. 「必有」的没有，报「body of <种类> not readable: missing field `<格>` …」；某一格不合写法，报那一格的错，前面同样带着「body of <种类> not readable: 」（`kernel/events.md`「出错」）。
2. 「不写是假」「空的不写」的格写成 `null`，读不进来：只有「可以没有」的格（和 `file.changed` 的 `before`）把 `null` 当没有（照 serde 的读法推的，没有测试证实）。
3. 空的列表格式上读得进来。空的撤销、撤回的列表，账本不收；空的消息，发的时候就拒绝（`kernel/history.md`、`kernel/session.md`）。
4. 回答对不对得上题目（`fits`）：几道题几条；选的都是那道题选项的标题；同一条里不重复；不能多选的至多选一项。自己写的不查。对不上的回答，收命令时就拒绝，写不进日志（`kernel/asking.md`）。
5. `turn.started`、`message.assistant`、`tool.result` 这些种类之间怎么对得上（有 `trigger` 的 `trigger` 在前、`seen` 在前、调用编号接得上、结果对得上一个还在等的调用），追加时由账本查（`kernel/history.md`）。任务的几种也是（施工 7-1）：`job.started` 的编号不重复、`agent` 带会话、`command` 不带；两种回报对得上一个派出去的任务；`session.created` 的 `parent`、`depth` 同有同无。跨会话的也是（施工 C-1）：`peer.watch` 订的不是这个会话自己；`peer.idle` 对得上在等的会话，`by` 对得上原因。

### 守着它的

| 测试 | 守哪几种 |
|---|---|
| `crates/miyu-kernel/src/event/session/tests.rs` | 会话的四种：图纸上的写法、一次性的写与不写、每一级读成自己那一种、不认识的级别原样留着、权限两格都要写、坏的说是哪一种；子会话的 `parent`、`depth` 读写一字不差，主会话不写这两格（施工 7-1）；`session.recapped` 两格都要写（施工 3-8 四补）；`session.policy_changed` 的 `model`、`replaced` 读写一字不差、以前的日志照读、`null` 当没有、不是字的读不进来（施工 8-10）；以前日志里带 `effort` 的照读得进、内核不理它（施工 8-18 加，8-18（补）去掉）；`from` 两格都写、读写一字不差，以前的日志照读、写回去一个字节不变，`null` 当没有，少一格的读不进来（施工 PL-1） |
| `crates/miyu-kernel/src/event/turn/tests.rs` | 回合的四种：图纸上的写法、没有 `trigger` 的不写这一格（施工 6-8）、每种结束原因、不认识的原样留着、坏的说是哪一种 |
| `crates/miyu-kernel/src/event/message/tests.rs` | `message.assistant` 图纸上的写法、`seen` 必有、`interrupted` 只在是真时写；`message.withdrawn` 的写法和序号从 1 起 |
| `crates/miyu-kernel/src/event/tool/tests.rs` | `tool.result` 的五种状态、不认识的原样留着、没真执行过的没有用时、说法怎么记；确认的两种：每种决定、没写规则、说明、理由的不写这几格；坏的说是哪一种 |
| `crates/miyu-kernel/src/event/effect/tests.rs` | 四种效果读写一字不差；没显示行的不写 `lines`；新建的 `before` 写成 `null`、没写的当新建；不认识的原样留着；`job.started` 不认识的 `what` 原样留着、命令不写 `session`；`job.messaged` 读写一字不差（施工 7-7）；`peer.watch` 读写一字不差（`a_watch_on_another_session_round_trips`，施工 C-1）；`file.changed` 的 `before_text`、`after_text` 写了的读写一字不差、排在哈希后面，没写的不写（`small_contents_ride_along_and_are_left_out_when_absent`，施工 V-18）；`too_big` 写了的读写一字不差、没有的读成没标（`a_change_too_big_to_keep_is_marked_and_old_lines_read_unmarked`，施工 AUD-9）；坏的读不进来 |
| `crates/miyu-kernel/src/event/job/tests.rs` | 两种回报（施工 7-1）：图纸上的写法读写一字不差、每种 `reason` 读成自己那一种、不认识的原样留着、不写是假的几格是假时不写、没有的格不写、负的退出码、坏的说是哪一种 |
| `crates/miyu-kernel/src/event/shell/tests.rs`（施工 SH-1 上） | `shell.ran`：图纸上的写法读写一字不差、正常结束的不写 `reason`、不认识的 `reason` 原样留着；`message.user` 的 `shell` 只在是真时写 |
| `crates/miyu-kernel/src/event/image/tests.rs`（施工 8-17） | `image.described`：图纸上的一行读写一字不差、四格都要写、坏的说是哪一种 |
| `crates/miyu-kernel/src/event/peer/tests.rs`（施工 C-1） | `peer.idle`：图纸上的两行读写一字不差、每种 `reason` 读成自己那一种、不认识的原样留着、`status` 写成 `null` 的不写、坏的说是哪一种 |
| `crates/miyu-kernel/src/event/question/tests.rs` | 提问的两种：图纸上的写法、没写的格子不写、第 4 条对不对得上题目、坏的说是哪一种 |
| `crates/miyu-kernel/src/event/context/tests.rs` | 上下文的几种：图纸上的写法、手动压缩带着要求（施工 6-8）、清空的空摘要照样写出 `summary`（施工 6-8 补）、坏的说是哪一种 |
| `crates/miyu-kernel/src/event/model/tests.rs` | `model.called` 图纸上的写法；没发出去就失败的只有知道的几格；每种出错的分类；出错带着 HTTP 状态码、没有这一格的旧日志照读（施工 3-5 三补）；出错带着还要等多久、十几个小时也照记、没有这一格的旧日志照读（施工 3-5 四补）；块的起止读写一字不差、没有这一格的旧日志照读（施工 2-3 补）；截掉的那一段读写一字不差、不认识的角色词原样留着、没有这一格的旧日志照读（施工 FT-1）；第一处不同的写法；`purpose` 读写一字不差、不认识的原样留着、带了的才是辅助请求（施工 3-8 四补）；不再回传的思考读写一字不差、没有这一格的旧日志照读（施工 AN-1） |
| `crates/miyu-kernel/tests/samples.rs` | 每一种的样本读写一字不差；换模型的几条一条接一条：退回的带着回合、原来的正是前面换成的（施工 8-10） |
| `crates/miyu-kernel/tests/resources.rs` 的 `the_sample_denial_is_the_sentence_with_the_reason` | 样本里 71 号被人拒绝的结果，就是资源里带理由的那一句 |

### 出处

- `03-事件模型.md` 第三节：「会话与回合的事件怎么写」「消息和工具结果怎么写」（含效果）「确认的事件怎么写」「提问的事件怎么写」「上下文的事件怎么写」「模型调用怎么写」。
- `03-事件模型.md` E5：策略快照按内容哈希存，会话里记引用。
- `10-自带软件.md` 第五节：效果是标准接口；第七节「改回文件的细则」。
- `26-提示词.md` 第三节：给人看的字和给模型看的字分两份（`human`）。
- `11-权限与沙盒.md` 第二节：级别（A16 起只剩完全放开）和只读开关，四个选项；A13：拒绝以后她接着干。
- `agents.md`「对外的样子」：效果 `job.started`、`job.reported`、`child.reported`、子会话的 `parent`、`depth`（施工 7-1）；`03-事件模型.md` 第三节：派子代理不另记 `child.spawned`。
- `04-核心协议.md` 第九节 `session.recap`：那一句另记一条事件推给所有头，不进她的上下文；请求记进 `model.called`（2026-10-01 项目主人定）。`26-提示词.md` J6：辅助请求各自声明用途（`purpose`，施工 3-8 四补）。
- `cross-session.md`「效果 peer.watch」「事件 peer.idle」（施工 C-1）。
- `10-自带软件.md` 第三节末尾「替不能看图的模型看图」：转述记进日志、挂在这张图上，同一张图只转述一次（施工 8-17）。

### 还没有的

- `session.created` 的分叉来源：做分叉时加（`03-事件模型.md` 第七节）。
- `tool.result` 里大输出的全文（`03-事件模型.md` 第三节，`08-上下文投影.md` C9）。
- `job.started` 的后台命令由 `shell` 写、`job.reported` 由执行器的任务表交、载入时内核补 `aborted`（施工 7-3）；子代理的 `job.started`、`session.created` 的 `parent`、`depth` 由派子代理写（施工 7-5），`child.reported` 由子会话交（施工 7-6）。
- 选了「本会话都允许」「这个工作区以后都允许」的，决定记下了，执行前的链还不照它放行；工作区的那种还要存进工作区的配置（`02-内核.md` 第六节「确认怎么走」第 3 条，M5）。
- `session.policy_changed` 的 `policy`：人格改了的施工 P-1 再补写了；目录变了、配置改了的还没有（`05-内核接口.md` 第八节，`02-内核.md` K3）。
