## 撤销、恢复的回应

### 是什么

`session.revert`（撤销）、`session.unrevert`（恢复最近一次撤销）、`session.redo`（重做，施工 4-7 再补：撤销的那一半照撤销写）被接受时，回应除了 `events`，还带给人看的几样：会话的工作目录、撤的是哪一轮、撤掉的几轮调过几次执行命令的工具、撤掉了几次压缩、几次清空、停掉了哪几个任务（施工 7-8）、每个文件怎样、之后又被改过的差异。这几样由核心算，头照着印（`cli/undo.md`）。

协议的其余部分见 `protocol.md`。

### 在哪

| 代码 | 管什么 |
|---|---|
| `crates/miyu-endpoint/src/methods.rs` | 三个方法的参数；交给会话，等它的回应 |
| `crates/miyu-endpoint/src/undo.rs` | 照会话的日志写回应里给人看的几样：只照序号读要的那几条（施工 V-41 中） |
| `crates/miyu-endpoint/src/undo/jobs.rs` | 停掉了哪几个任务（施工 7-8）：从撤的第一轮开头起边读边记（施工 V-41 中，内核的 `JobTally`） |
| `crates/miyu-kernel/src/session/revert.rs` | 能不能撤、撤哪几轮、能不能恢复（`kernel/history.md`） |

### 对外的样子

**参数**

| 方法 | 参数 | 类型 | 说明 |
|---|---|---|---|
| `session.revert` | `session` | 字符串，必写 | 哪个会话 |
| | `turn` | 正整数，可以不写 | 从哪一轮起撤：那一轮 `turn.started` 的序号，整轮撤。不写的撤到你最近说的那一句（施工 UN-2，`kernel/history.md`「撤到最近一句」）：最后一轮里你中途说的、她听到了的最近一句在的，只撤它和她听到它以后的那一截；没有的撤还在有效历史里的最后一轮；写 `0` 是 `bad_params` |
| `session.unrevert` | `session` | 字符串，必写 | 哪个会话 |

**回应**

| 格 | 类型 | 是什么 |
|---|---|---|
| `events` | 整数的数组 | 这一次产生的事件的序号，照先后：`turn.reverted`（恢复是 `turn.unreverted`）；重做的，最后是重发的每一句 `message.user`。施工 U-1 起不再有 `files.restored` |
| `cwd` | 字符串 | 会话的工作目录，换成了真实的位置 |
| `turns` | 整数 | `turn.reverted`（`turn.unreverted`）的 `turns` 列了几轮：撤到最近一句的是 1，那一轮只撤了一截 |
| `said` | 字符串，可能没有 | 撤掉（恢复）的那一句人话的全文，去掉前后空白，头照它放回输入框（施工 UN-2，原来是第一行）：撤整轮的是开第一轮的那一句；撤到最近一句的是 `turn.reverted` 的 `messages` 那几句，一句一行（`\n`）接起来 |
| `compactions` | 整数，只有撤销（重做）有，可能没有 | 撤掉的几轮里有几次压缩：撤掉了压缩，上下文回到了压缩前（`compaction.md` 第十一条，施工 6-9）；清空不算在里面；是 `0` 的不写这一格 |
| `clears` | 整数，只有撤销（重做）有，可能没有 | 撤掉的几轮里有几次清空：上下文回到了清空以前（`compaction.md` 第十四条，施工 6-8 补）；是 `0` 的不写这一格 |
| `jobs` | 数组，只有撤销（重做）有，可能没有 | 停掉的任务（施工 7-8）：撤掉的几轮派出去、撤销那一刻还在跑的，照编号；一项是 `job`（编号，`j1`）、`what`（`command` 或 `agent`，新版本才有的照原样）、`title`（标题），照 `job.started` 写；一个都没有的不写这一格 |
- 施工 U-1 拿掉了 `files`（每个文件怎样、差异）和 `commands`（执行过几条命令，只为说一句「命令改的文件撤不回」）：撤销不再改回文件，回执也不提文件（施工 U-1，2026-10-15 项目主人定：改回文件交给 git 这类程序，harness 做太危险）。

例子（撤销）：

```json
{"id":"undo-5c1e0a9b7d3f2468-3","jsonrpc":"2.0","result":{"cwd":"/home/me/proj","events":[14],"said":"把 README 改成中文","turns":1}}
```

### 怎么走

1. 会话接受了命令、这一次的事件都落了盘，才有回应（`kernel/history.md`）。核心接着在阻塞线程里只读地读这个会话的日志，写下面这几样。只读要的那几条（施工 V-41 中，原来整份读进内存，十万条的会话撤一次多 200 MB）：撤销（恢复）那一条、撤的第一轮的 `turn.started`、引起它的那一条照序号各读一条（`store.md` 第 7 条 `read_one`）；撤销的另从撤的第一轮的开头读到最后（`read_range_only`，只解这几样要的种类），数压缩、记任务；日志的第一条只读开头那一行。定位跳过的那一截不自检（2026-11-03 项目主人定，同 `store.md` 第 7 条 `read_range`）：坏在那里的，原来整份读报读不出来、照空的交，现在照读到的写。
2. **`turns`**：照 `events` 的第一条（`turn.reverted` 或 `turn.unreverted`）列的几轮，数有几轮。
3. **`said`**：撤到最近一句的（`from` 有，施工 UN-2），照 `messages` 一句一句读；撤整轮的，那几轮里的第一轮，找到它的 `turn.started`，再找引起它的那一条（`trigger`）。每一句要是 `message.user`、人亲口说的；命令模板展开成的是人敲的那一行（施工 X-14 上），别的是全部文字块接起来，去掉前后空白；空的不算。几句一句一行接起来；一句都没有的、不是人开的（内核、别的会话……）、找不到的，没有这一格。
5. **`compactions`**、**`clears`**：只有撤销有。数日志里 `context.compacted`，撤销管到的才算（`turn` 在那几轮里，施工 6-9；撤到最近一句的只算那一截里的，`Span::covers`，施工 UN-2）；`trigger` 是 `clear` 的数进 `clears`，别的数进 `compactions`（施工 6-8 补，2026-09-30 项目主人定撤掉清空单说一句）。是 0 的不写。
6. **`jobs`**：只有撤销有（施工 7-8，`agents.md` 第七条第 1 条）。回应不等停掉的回报落盘，所以照日志算撤销那一刻的：`turn.reverted` 以前的日志里，派它的 `job.started` 在撤掉的那几轮里（撤到最近一句的是那一截里，施工 UN-2）、还在跑的（同账本的 `running_jobs`），照编号；和内核交给执行器停的是同一批。从撤的第一轮的开头记到撤销以前就够（施工 V-41 中，内核的 `JobTally` 照账本记任务的那几条记）：撤掉的那几轮派的任务都在那以后，任务编号整份日志里不重复，一个任务的样子只随它派出去以后的事件变。日志的第一条过不了从第 1 条起的账本的（分叉出来的会话，第一条不是第 1 条），照空的交，记一行 `WARN undo report jobs not read`；后面的不再过账本：会话载入、追加时每一条都过过同一套账本（原来撤销以前的整份过一遍，过不了的照空的交，在会话写得出来的日志里只有分叉出来的这一种）。一个都没有的不写。恢复的不写：停掉的不会再起来。
7. **路径**：`cwd` 在 Windows 上去掉 `\\?\` 这个前缀；`\\?\UNC\` 开头的照原样。
8. **`cwd`**：会话表里这个会话现在实际干活的目录（`protocol.md`「会话表」），换成真实的位置（顺着链接找到本体，换不成的照原样）：效果里的路径是真实的位置，头照它写相对的路径才对得上。
9. **写不成的**：日志读不出来的（记一条运行日志）、`events` 的第一条不是撤销或恢复的，这几样照空的交：`turns` 是 `0`，没有 `said`、`compactions`、`clears`、`jobs`。撤销本身已经成了，照样是接受。写的时候崩了的，也照空的交，`cwd` 是空字符串。

### 出错

拒绝照 `protocol.md` 的写法，原因码和它们的话也在那里：

| 原因码 | 什么时候 |
|---|---|
| `bad_params` | 参数读不成；会话编号不合写法；`turn` 写了 0 |
| `session_not_found`、`session_broken`、`session_stopped` | 找会话时（`protocol.md`「会话表」） |
| `turn_running` | 撤销时有回合在进行：先打断再撤 |
| `nothing_to_revert` | 不写 `turn` 的撤销，一轮都没有：没说过话、都撤掉了 |
| `unknown_turn` | 要撤的那一轮不在有效历史里 |
| `nothing_to_unrevert` | 恢复时没有能恢复的撤销：没撤过，或者撤了以后开过回合、压缩过 |
| `restoring` | 撤销还没做完：正在读回更早的日志（兜底，照常碰不到） |

运行日志（目标 `miyu::endpoint`）：`WARN undo report not written error=…`（日志读不出来），`WARN undo report jobs not read seq=…`（日志的第一条过不了从第 1 条起的账本，施工 7-8、V-41 中），`ERROR undo report panicked panic=…`（写的时候崩了）。

### 守着它的

| 测试 | 守哪几条 |
|---|---|
| `crates/miyu-endpoint/src/undo/tests/point.rs`（施工 UN-2） | 撤到最近一句的回应：`turns` 是 1、`said` 是一起带上的两句的全文、一句一行，压缩只数那一截里的；恢复的照撤销的那一条写；接着撤整轮的 `said` 是开这一轮那一句的全文，那一截里的压缩上一次数过、不再数 |
| `crates/miyu-endpoint/tests/undo.rs` | 不写回合编号的撤最后一轮：`events`、`cwd`、`turns`、`said`、`commands`、`files`，没撤掉压缩的不写 `compactions`；恢复时不带 `commands`；改回了内容的、之后又被改过的都附差异，连同 `added`、`removed`（施工 4-7 再补）；最多 20 行、`more`；两轮的会话只算撤掉的那一轮、`said` 是那句话的全文去掉前后空白（施工 UN-2，原来只取第一行）；恢复时对照改前的；上下文 3 行、不加「没有换行」；太大的、不是文本的不附差异；工作目录是链接的写真实的位置；被打断的一轮只算跑过的命令、排在后面没派的不算；全是空白的没有 `said` |
| `crates/miyu-endpoint/src/undo/tests.rs` | 数跑过的命令：跑过的、可能跑了一半的算，没跑过的不算；数压缩：`turn` 在撤掉的几轮里的才算，一轮里压过两次的是 2（施工 6-9）；清空另数，数压缩的不算它（施工 6-8 补）；改回了内容的附差异、`added`、`removed`，恢复时反过来；新建的文件改回以前当空的算；`trash`、`untrash`、两边一样的不附差异；太大的不附；长差异 `added`、`removed` 照整份算（施工 4-7 再补） |
| `crates/miyu-endpoint/src/undo/tests/same.rs`（施工 V-41 中） | 照种子造的会话（`miyu_session::testkit::undo_log`，过得了账本：读改删文件、后台命令和子代理、留言、两种回报、撤最近一轮、几轮、很早的一轮、恢复、重做、撤回、压缩和清空、分叉出来的、撤到分叉点以前的）写成几段真文件，每一次撤销、恢复的回应和以前整份读、整份过账本的（照抄在 `tests/old.rs`）逐字一样；日志停在撤销刚落盘那一刻的也比；分叉出来的不列停掉的任务；坏一行、少一行、末尾半行：坏在撤的第一轮开头以后的同以前，坏在跳过的那一截的同以前或同没坏的。平时 100 个种子，`MIYU_UNDO_SEEDS` 改（CI 的 randomized 那一项 10000 个，同 `miyu-session` 的 `store/tests/seen.rs`，施工 CI-2） |
| `crates/miyu-endpoint/tests/redo.rs` | 重做的回应：撤销那几样照撤销写，`events` 最后是重发的那一句（施工 4-7 再补，`protocol.md`「守着它的」） |
| `crates/miyu-endpoint/tests/undo_jobs.rs`（施工 7-8） | 撤销、重做的回应列出停掉的任务（编号、种类、标题），回应之前后台命令已经杀了、随后记 `undone`；恢复的不带、停过的再撤销不列 |
| `crates/miyu-endpoint/tests/revert.rs` | 撤销、恢复的 `events`；`nothing_to_unrevert`、`unknown_turn`、`nothing_to_revert` 照头的语言；`turn` 写 0 |
| `crates/miyu-session/tests/undo_files.rs` | 文件那一半（`kernel/history.md`）：撤销、恢复不改回文件（施工 U-1），她看过的照有效历史走 |

### 出处

- `04-核心协议.md` 第九节 `session.revert`、`session.unrevert` 那几条：参数、回应的 `events`、给人看的几样、原因码。
- `01-架构.md` D1：「该显示什么」写在核心里，头只负责画。
- `10-自带软件.md` 第七节：冲突不覆盖、把差异交给人；经过 `shell` 的改动撤不回，界面上写明；改回文件的细则。
- `02-内核.md` 第六节「撤销与恢复」。

### 还没有的

- 做视图投影（M8）时，这几样挪进视图，字段只加不改（`04-核心协议.md` 第九节）；完整的差异由头经 `view.detail` 按需取（第五节）：施工 9-6 三补起照调用编号取得到一次调用的整份差异（`protocol.md`「`view.detail`」，两边同一套差异的代码，`diffs.rs`）；撤销回应里照旧一个文件最多 20 行。
- 撤销前列出撤掉的那几轮派出去的任务已经做的改动（`10-自带软件.md` 第七节）：施工 7-8 只停下它们、列出停了哪几个。
