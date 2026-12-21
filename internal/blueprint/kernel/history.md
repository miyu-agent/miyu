## 账本、有效历史、撤销和恢复

### 是什么

日志只追加。每一条事件追加之前，先交给账本照规矩查一遍：新写的和从磁盘载入的走同一条路，违反的不追加。查过的交给有效历史：投影要用的那一段，从最近一次压缩算起，去掉撤销掉的回合、撤回的消息，照每次请求当时看到的样子排好。

撤销、恢复也是追加一条事件。文件不改回（施工 U-1，2026-10-15 项目主人定：改回文件交给 git 这类程序，harness 做太危险）。以前记改回文件结局的 `files.restored` 不再是内核认识的种类（施工 AUD-2，2026-11-13 项目主人定：还没发版，不留只为读以前日志的类型）：真碰上了同别的不认识的种类，原样留着、投影跳过。撤掉的那几轮派出去、还在跑的任务，内核交给执行器停下，回报记 `undone`（施工 7-8）。

撤销能撤掉压缩：压缩跟着它所在的回合撤掉，有效历史回到前一次还算数的压缩。更早的那一段不在内存里，内核叫执行器从磁盘读回来，照它重建有效历史；恢复把撤掉的压缩放回来，不读磁盘（施工 6-9，`compaction.md` 第十一条）。

重做是一个命令做完的撤销加重发（施工 4-7 再补）：照撤销的规矩撤掉最后一轮，再把开它的那几句人的话原样（或者开这一轮的那一句换成改过的）追加成新的消息，开新的一轮（下面「重做」）。

不写回合编号的撤销、重做撤到你最近说的那一句（施工 UN-2，2026-12-03 项目主人定）：最后一轮里你中途说的、她已经听到的最近一句话，撤它和她听到它以后的那一截，这一轮开头那句、它前面的调用和结果留着；连着撤一句一句往前，没有这样的话时照旧撤整轮（下面「撤到最近一句」）。

### 在哪

| 代码 | 管什么 |
|---|---|
| `crates/miyu-kernel/src/ledger.rs` | 账本：查规矩、记下变化 |
| `crates/miyu-kernel/src/ledger/queue.rs` | 账本里还退得回的话：排着的、带上了还没回复听到的（施工 WD-10） |
| `crates/miyu-kernel/src/ledger/undo.rs` | 账本里撤销、恢复的几条：撤的是哪几轮、能不能恢复 |
| `crates/miyu-kernel/src/ledger/nested.rs` | 账本里嵌套调用的几条：还活着的父级下面了结过的序号，父级结束清掉（施工 M-1） |
| `crates/miyu-kernel/src/ledger/jobs.rs` | 账本里任务的几条：编号不重复、回报对得上派出去的任务、子会话的 `parent`、`depth`（施工 7-1）；从账本读任务的几样（`last_job_number`、`running_jobs` 这些，施工 C-1 从 `ledger.rs` 挪来）；只记任务的那一份账 `JobTally`（施工 V-41 中：撤销的回应从撤的第一轮开头记起，同账本记任务的那几条） |
| `crates/miyu-kernel/src/ledger/peers.rs` | 账本里跨会话的几条：在等哪几个会话的通知、订的不是自己、`peer.idle` 只认在等的（施工 C-1，`cross-session.md`）；最近收下的别的会话的话、还没听到的（施工 C-2） |
| `crates/miyu-kernel/src/history.rs` | 有效历史：收事件、压缩、撤回、排先后、落到检查点上 |
| `crates/miyu-kernel/src/history/undo.rs` | 撤掉的拿走、放回；跟着撤的话 |
| `crates/miyu-kernel/src/history/point.rs` | 撤到最近一句（施工 UN-2）：最后一轮里撤到哪一条、跟着撤哪几句 |
| `crates/miyu-kernel/src/history/mark.rs` | 另记的几张表（派出去过的任务、待办、包的状态）里一项被几次撤销盖着（施工 UN-2） |
| `crates/miyu-kernel/src/event/turn.rs` 的 `Span` | 一次撤销、恢复管到的范围：读撤销的各处照 `covers` 认哪些事件跟着撤（施工 UN-2） |
| `crates/miyu-kernel/src/history/thinking.rs` | 不再回传的思考（施工 AN-1）：每一家驱动记到第几条为止，组装照它去掉思考的私有数据 |
| `crates/miyu-kernel/src/history/kept.rs` | 常驻的事实（施工 KF-1）：每一种（`by` 加 `kind`）最近一块没撤掉的带不带 `keep`，压缩不丢、撤销恢复跟着标 |
| `crates/miyu-kernel/src/history/jobs.rs` | 派出去过的任务：标题、种类、派它的那一轮撤掉了没有（施工 7-2）；在哪几轮里派的（施工 7-8） |
| `crates/miyu-kernel/src/session/jobs.rs` 的 `stop_undone` | 撤销时停哪几个（施工 7-8）：撤掉的那几轮里派的、还在跑的 |
| `crates/miyu-kernel/src/session/revert.rs` | 撤销、恢复两个命令，撤掉压缩时读回日志的来回，取回重读的原文 |
| `crates/miyu-kernel/src/session/redo.rs` | 重做（施工 4-7 再补）：能不能重做，撤销记下以后重发开那一轮的话、开新的一轮 |
| `crates/miyu-kernel/src/session/load.rs`、`session/load/loader.rs` | 载入：一块块过账本，有效历史只留还算数的最近一次压缩起的，挪过去的当场只记、放掉；压缩被撤到放掉的前面的照整份重建（施工 V-15，`kernel/session.md`） |
| `crates/miyu-kernel/src/history/shelf.rs`、`session/shelve.rs` | 闲下来收成槽（施工 LW-10 下）：整条事件放掉、只记序号，要用时照执行器读回的日志原样放回 |

### 对外的样子

**账本**（`Ledger`）：`Ledger::default()` 是一个还没有事件的会话。只记查规矩要用的几样，不留事件本身：下一条的序号、正在进行的回合、上一条回复的序号、这一轮还没有结果的调用和其中在等确认的、在等回答的、排着队的消息、开过还没撤掉的回合（压缩以前的也在）、还算数的几次压缩各在哪一轮、替代到哪、还能恢复的几次撤销各撤了哪几轮和跟着撤掉的压缩、派出去过的任务（施工 7-1：编号，是后台命令还是子代理，子代理的会话，后台命令结束了没有，子代理还会不会再报；撤掉的回合里派的也在）、在等别的会话的通知（施工 C-1：每个被等的会话，上一次收到它的通知以后订的几次，各在哪一轮、从哪一刻算起）、还活着的父级下面了结过的嵌套调用的序号（施工 M-1：父级结束就清掉，只随在跑的调用、任务数长）、收下的别的会话的话和还没听到的（施工 C-2：父会话是哪个，每个发话方照先后记时刻和字的哈希，还没听到的序号）。

- 知道自己是哪个会话的账本（施工 C-1）：`Ledger::for_session(会话)`，和 `Ledger::default()` 一样是空的，只是查 `peer.watch` 订的不是自己。内核造会话、载入都用它；只拿账本数东西的读者（撤销的回应算停掉的任务，`crates/miyu-endpoint/src/undo/jobs.rs`）用 `default`，不查这一条。
- 从账本读的两样（施工 7-3）：`last_job()` 派出去过的任务编号最后一段最大的数（施工 7-1 补：子会话的编号带着前缀，以前的日志里又有不带的，照整个编号排最大的那个不一定数得最大，`j5.8` 排在 `j7` 前面），撤掉的回合里派的也算，没派过的是 0（`Session::last_job_number` 交给执行器往后数）；`running_commands()` 还没报过结束的后台命令，照编号（载入时补 `aborted`，`kernel/session.md`「载入和崩溃」第 9 条）。施工 7-7 多三样：`waiting_children()` 欠着一份回报的子代理的子会话（一次都没报过的，留了言还没报的）；`subagent_in(会话)` 在那个会话里跑的子代理的编号（认子代理发来的留言，被停掉的、撤掉的回合里派的也认）；`subagents()` 派出去过的子代理：编号、子会话、被停掉了没有。施工 7-8 多一样：`running_jobs()` 还在跑的任务，照编号：还没报过结束的后台命令，没被停掉、欠着一份回报的子代理（一次都没报过的，报过以后又被留了言的）；撤掉的回合里派的也在。撤销停哪几个、撤销的回应列哪几个都照它。施工 C-1 多一样：`watching()` 在等哪几个会话的通知、各从哪一刻算起，照编号（下面「在等的通知」）；施工 C-6 的执行器照它去订、计时。施工 C-2 多三样（下面「最近收下的别的会话的话」）：`is_peer(会话)` 那个会话发来的是不是别的会话的话；`peer_said(会话, 毫秒)` 那个发话方收下的话里时刻不早于它的那几句的哈希；`unheard_from_peers()` 还没听到的别的会话的话有几句。
- 回合的编号一轮一个（8 个字节），压缩一次一项：撤销能撤掉压缩、撤到压缩以前的回合，压缩以前的回合也要记着（施工 6-9）。任务一个一项：编号不回收要看整份日志（施工 7-1）。账本只随回合数、任务数和场所里旁听的消息条数长，不随日志的字节长：十万轮约 0.8 MB，一个活动会话的预算是 5 MB（`23-性能预算.md`，2026-09-29 项目主人定）。旁听的消息每条记一个序号（`Triggers.overheard`，账本照它查 `turn.started`、`turn.joined` 的触发是不是旁听的），压缩、撤销都不去掉它，所以群会话的账本随旁听的条数长（施工 LW-36 核对时补上这一句）。旁听的、当过触发的序号各记成从小到大排好、不重的一整块（施工 LW-37）：序号照先后分配，记的几乎都接在最后，不是的二分找到位置插进去，查用二分。不用 `BTreeSet`：大群载入时它每五六条分配一个小节点，和载入的事件穿插着分配，事件放掉以后这些小节点把内存页钉住、还不回系统（21.9 万条事件的大群，核心空闲时的匿名内存因此多 54 MB）。载入完不收多出来的容量：长的一串单独映射，没用上的那一半不占常驻内存。
- 还没撤掉的回合照先后排：撤销从某一轮起拿走后面的全部，恢复原样放回，开一轮接在最后。

| 方法 | 交回什么 |
|---|---|
| `append(&event)` | 查过、记下；违反的交回 `LedgerError { seq, why }`，账本不变 |
| `next_seq()` | 下一条该是几号，从 1 起 |
| `open_turn()` | 正在进行的回合，没有就是空闲 |
| `pending_calls()` | 正在进行的回合里还没有结果的调用，照编号的先后 |
| `queued()` | 正在进行的回合里排着队的消息，照先后 |
| `turns_from(turn)` | 还没撤掉的 `turn`，和它以后还没撤掉的每一轮，照先后，压缩以前的也算；`turn` 撤掉了、不是一轮的开头的，没有 |
| `last_turn()` | 还没撤掉的最后一轮 |
| `compacted()` | 还算数的最近一次压缩替代到哪；没有还算数的压缩就没有 |
| `read_back_from(turn)` | 从 `turn` 起撤，会撤掉还算数的压缩（它所在的那一轮不早于 `turn`）的：要从第几条读回，是撤完以后还算数的最近一次压缩替代到的下一条，一次都没有的是第 1 条。撤不到压缩的，没有（施工 6-9） |
| `last_reverted()` | 最近一次还能恢复的撤销撤了哪几轮 |
| `last_undo()` | 最近一次还能恢复的撤销，恢复它的那一条照原样写的样子：`turns`、`from`、`messages`（施工 UN-2） |

**有效历史**（`History`）：

| 方法 | 交回什么 |
|---|---|
| `append(event)` | 收一条账本查过的事件 |
| `checkpoint()` | 最近一次压缩的那一条 `context.compacted`；投影里排在最前 |
| `events()` | 检查点之后还有效的事件，照日志的先后 |
| `ordered()` | 同一些事件，照每次请求看到的范围排好 |
| `last_undone()` | 最近一次还能恢复的撤销拿走的事件，照日志的先后 |
| `until(upto)` | 截到第 `upto` 条的有效历史：检查点照留，之后的事件只留第 `upto` 条及以前的，放在一边的撤销不要。压缩的摘要请求照它组装（施工 6-2 上） |
| `recall(texts)`、`recalled(blob)` | 现在这个检查点里重读的文件的原文，照 blob 找：压完时内核照执行器交回的放进来，别的时候照 `Input::Recalled` 放进来（下面「重读的原文」）；换了检查点就清掉。组装时照它取（施工 6-5，`compaction.md` 第九条） |
| `dispatched_in(span)` | 这次撤销管到的范围里派出去过的任务的编号，照编号（施工 7-8：撤销这几轮时停掉还在跑的；只撤一截的只算那一截里派的，施工 UN-2） |
| `point(turn)` | 回合 `turn` 里撤到最近一句的那一截 `Point { from, messages }`；没有中途说的、她听到了的话的没有（施工 UN-2，下面「撤到最近一句」） |
| `dispatched(job)` | 派出去过的任务（`Dispatched`）：`what` 种类、`title` 标题、`session` 子代理的会话（施工 7-7）、`undone` 派它的那一轮撤掉了（下面「派出去过的任务」，施工 7-2）；没派过的没有 |
| `subagent(会话)` | 在那个会话里跑的子代理：编号和它的 `Dispatched`（施工 7-7）。组装照它认出子代理发来的留言；不是这个会话派的子代理的没有 |
| `overheard(序号)`、`answered(序号)` | 账本答的（施工 O-14 上，`ledger/triggers.rs`）：那一条是不是旁听的 `message.user`、是不是当过触发 |
| `is_peer(会话)` | 那个会话发来的是不是别的会话的话：它不是父会话，也不是派的子代理（施工 C-2，上面「父会话」） |
| `owned_by(会话)`、`own()` | 这是哪个会话的有效历史（施工 O-13 下）：内核造会话、载入、撤销后重建时设上，截出来的那一份照带；测试里自己拼的、`history` 读的没有。组装照它认出别的线替她发进群里的话（`kernel/request.md`「群聊近况」） |
| `note(event)` | 只记派出去的任务，不留这一条：载入时重建的那一段以前的事件照它过（施工 7-2） |
| `jobs_from(before)` | 派出去过的任务照 `before` 那一份的：撤掉压缩时换了一份有效历史（施工 7-2）；待办、包的状态、不再回传的思考、常驻的事实一样 |
| `standing()` | 常驻的事实（施工 KF-1，下面「常驻的事实」）：每一种一块，照它的序号排，交回序号、`by` 和那一块 |
| `whole()` | 一份留着一切的：压缩替代掉的不丢，`context.compacted` 自己也照先后留在 `events()` 里，没有检查点；撤销、恢复、撤回照同一套规矩算，撤掉的回合里的压缩跟着拿走。`history` 照它算哪些还算数（施工 6-4，`tools/history.md`）；从日志的一段重建也从它起（施工 6-9） |
| `settle()` | 落到检查点上（下面「落到检查点上」），交回检查点换了没有。留着一切的那一份调过它，就成了平时那一份（施工 6-9） |

**命令**：`Revert { turn }`（`session.revert`，从哪一轮起，`None` 是撤到最近一句，没有的撤最后一轮）记 `turn.reverted { turns, from?, messages? }`；`Unrevert`（`session.unrevert`）记 `turn.unreverted { turns }`；`Redo { text, attachments }`（`session.redo`，施工 4-7 再补；开这一轮的那一句里的字、附件各换成的块，`None` 是照原来的，两样都是 `None` 的原样重发）记 `turn.reverted { turns }`，再记重发的几句 `message.user` 和新的一轮的开头。拒绝的原因码见下面「撤销」「恢复」「重做」。

**改回文件**：施工 U-1 拿掉了（动作 `Restore`、输入 `Restored`、算几步的 `restore.rs`）；`files.restored` 的类型原来留着读以前的日志，施工 AUD-2 也拿掉了。

**账本查的规矩**：只看这一条和它之前的日志，不看策略，不看时钟：时刻的先后不查。照下表的先后查，第一条违反的报出来。

| 规矩 | 违反时说的（`why`） |
|---|---|
| 序号是下一个 | seq should be <下一个> |
| 第 1 条是 `session.created` | the first event should be session.created |
| `session.created` 只能是第 1 条；分叉出来的会话（施工 C-8 上）日志从分叉点的下一条起，第一条照样是 `session.created`，写着分叉点 | session.created can only be the first event |
| 分叉出来的会话的第一条正好是它写的分叉点的下一条，没分叉的是第 1 条（施工 C-8 上） | a forked session starts right after its fork point |
| `turn.started` 的 `turn` 是它自己的序号 | turn.started should have its own seq as turn |
| `turn.started` 时没有别的回合在进行 | turn <编号> has not ended |
| `session.sealed` 只记一次（施工 C-8 下，`ledger/seal.rs`） | the session is already sealed |
| `session.sealed` 只在两轮之间记 | turn <编号> is still running; a session is sealed only between turns |
| 封存了的不再开一轮 | a sealed session starts no turn |
| `turn.started` 有 `trigger` 的，`trigger` 在它之前；没有的不查（手动压缩单开的那一轮，施工 6-8） | trigger should be an event before the turn started |
| `turn.started` 带 `triggers` 的，最后一条是 `trigger`（施工 O-14 上） | trigger should be the last of triggers |
| `triggers` 照序号排好、不重 | triggers should be in order, each once |
| `triggers` 每一条都是旁听的 `message.user`（`turn.joined` 的也照这三条查、记下以后算当过，施工 O-14 下；它的可以是空的，施工 O-64） | trigger <n> is not an overheard message.user |
| `triggers` 每一条都没当过触发（撤掉的回合当过的也算） | trigger <n> has already opened a turn |
| 带 `turn` 的，是正在进行的那个回合 | turn <编号> is not the running turn |
| `message.assistant`、`tool.result`、`tool.approval_requested`、`tool.approval_decided`、`question.asked`、`question.answered`、`message.withdrawn`、`turn.ended`、`context.compacted` 必须带 `turn`（`context.compacted` 施工 6-9 起：压缩跟着它所在的回合撤） | <种类> happens only in a turn and needs turn |
| `message.assistant` 的 `seen` 在它之前 | seen <n> should come before this reply |
| `seen` 不早于上一条回复 | seen <n> is before the previous reply <n>: a later request always sees the earlier reply |
| 回复里第 k 个工具调用编号是 `call_<这一条的序号>_<k>`，k 从 1 起 | tool call <k> should have id call_<序号>_<k>, got <编号> |
| 供应商侧工具（施工 HT-1）不和工具调用混着数：这一条有 m 个工具调用，第 j 个供应商侧工具编号是 `call_<这一条的序号>_<m+j>`（`kernel/ids.md`）；它不欠结果，不进 `pending_calls()` | hosted tool <m+j> should have id call_<序号>_<m+j>, got <编号> |
| `tool.result`、`tool.approval_requested`、`question.asked` 对得上这一轮还没有结果的调用 | <编号> is not a call waiting for a result: no such call, or it already has a result |
| `tool.approval_requested` 的调用没有在等的请求 | <编号> already has a pending approval request |
| `tool.approval_decided` 对得上一个在等的请求 | <编号> is not waiting for approval: never asked, already decided, or it already has a result |
| `question.asked` 的调用没有在等的题 | <编号> already has pending questions |
| `question.answered` 对得上一组在等的题 | <编号> is not waiting for answers: never asked, already answered, or it already has a result |
| `turn.ended` 时这一轮的调用都有了结果 | call <编号最小的那个> has no result when the turn ends |
| `context.compacted` 的 `upto` 在它之前 | upto <n> should come before this event |
| `upto` 不早于还算数的最近一次压缩的：撤掉的压缩不算，撤掉以后再压可以比它早 | upto <n> is before the last compaction's <n>; compaction only moves forward |
| `summary` 是空的，`trigger` 得是 `clear`：别的压缩取不到摘要算失败，写不成检查点（施工 6-8 补，`compaction.md` 第十四条） | the summary is empty; only a clear has an empty summary |
| `model.called` 的 `seen` 在它之前 | seen <n> should come before this event |
| `session.recapped` 的 `upto` 在它之前（施工 3-8 四补） | upto <n> should come before this event |
| `session.policy_changed` 的 `replaced` 只和 `model` 一起出现（施工 8-10，`models.md`「事件」） | replaced comes only with model |
| `session.policy_changed` 的 `from` 只和 `permission` 一起出现（施工 PL-1，`kernel/events-bodies.md`） | from comes only with permission |
| `message.withdrawn` 的列表不是空的 | the list of withdrawn messages is empty |
| 撤回的每一条都是这一轮里还退得回的消息（排着队的，或者带上它的请求都出错、被撤掉重发了，没有回复、说完了或者被打断的请求、压缩听到过它，施工 WD-10），不重复 | event <n> is not a withdrawable message of the running turn: not a message, already heard by a reply or a finished request, not in this turn, or already withdrawn |
| `turn.reverted` 时没有回合在进行 | turn <编号> is still running; nothing can be undone |
| 撤销的列表不是空的 | the list of undone turns is empty |
| 撤的每一轮都还没撤掉，压缩以前的也算 | turn <编号> is not in the current history: no such turn, or already undone |
| 撤的正好是第一轮和它以后还在的每一轮，照先后 | undo every turn from <编号> on, in order: <几个编号，用 `, ` 连> |
| 写了 `messages` 的也写了 `from`（施工 UN-2） | messages come only with from |
| `from` 在第一轮的开头以后、那一轮还没撤掉的那一段里：早于下一轮的开头（没有下一轮的早于下一条），也早于那一轮撤过的那一截 | the cut <from> is not inside turn <编号> |
| `messages` 每一句都在第一轮的开头和 `from` 之间 | message <n> is not in turn <编号> before the cut <from> |
| `turn.unreverted` 时有能恢复的撤销 | nothing to redo: no undo yet, or a turn or a compaction came after it |
| 恢复的正好是最近一次撤销的那几轮，`from`、`messages` 也一样 | redo the turns of the latest undo: <几个编号> |
| `session.created` 的 `depth` 至少是 1（施工 7-1） | depth should be at least 1 |
| `session.created` 的 `parent`、`depth` 同有同无：子会话两格都有，主会话都没有 | parent and depth go together: a child session has both, the main session neither |
| `tool.result` 效果里的 `job.messaged` 对得上一个 `agent` 的 `job.started`（施工 7-7）：留言只能给这个会话派的子代理 | job <编号> was messaged but is not a subagent: no such job, or it is not an agent |
| `tool.result` 效果里 `job.started` 的编号整份日志里没用过：撤掉的回合里的也算，同一条结果里也不重复（编号不回收）；照整个编号比，`j2` 和 `j2.1` 是两个（施工 7-1 补） | job <编号> is already taken: job ids are never reused, even after an undo |
| `job.started` 的 `agent` 带 `session` | job <编号> is an agent and needs session |
| `job.started` 的 `command` 不带 `session` | job <编号> is a command and has no session |
| `job.reported` 对得上一个 `command` 的 `job.started` | job <编号> is not a background command: no such job, or it is not a command |
| 这个后台命令还没报过结束 | job <编号> has already ended |
| `child.reported` 对得上一个 `agent` 的 `job.started` | job <编号> is not a subagent: no such job, or it is not an agent |
| `child.reported` 的 `session` 和那条 `job.started` 记的一样 | job <编号> runs in session <记的>, not <这一条写的> |
| `child.reported` 的 `by` 是那个子会话 | child.reported for job <编号> should be by session <记的> |
| 以 `stopped`、`undone` 报过的不再报：被停掉的不会再起来。别的（`done`、`aborted`、不认识的）报过以后还能再报：留言叫醒它，它会再报 | job <编号> was stopped or undone and cannot report again |
| `tool.result` 效果里的 `peer.watch` 订的不是这个会话自己（施工 C-1）：照效果的先后，一个是自己的整条不收。不知道自己是谁的账本不查 | session <编号> is this session: a session cannot watch itself |
| `peer.idle` 的会话这时在等（施工 C-1，下面「在等的通知」）：没订过、订它的那一轮撤掉了、已经等到过的都不收 | session <编号> is not being watched: never watched, the watching turn was undone, or its notice already came |
| `peer.idle` 的 `by`：`idle` 的是那个会话，`expired`、`gone` 的是内核；不认识的原因不查（新版本才有的，谁记的由新版本定，旧核心照样载入得了） | peer.idle for session <编号> with reason <原因> should be by <session <编号> 或 the kernel> |
| `tool.nested` 挂在调用下面的（施工 M-1）：那次调用是这一轮还没有结果的调用，要带 `turn` | <编号> is not a call waiting for a result: no such call, or it already has a result；没带的「a nested call under a call happens only in its turn and needs turn」 |
| `tool.nested` 挂在任务下面的：那个任务是还没报过结束的后台命令，不带 `turn`（和 `job.reported` 一样，撤销照任务算） | job <编号> is not a running background command；带了的「a nested call under a job has no turn」 |
| `tool.nested` 的编号在这个父级下面没记过 | nested call <编号> is already settled |

- 嵌套调用没有「开始」的事件，账本只看得到了结的那一条：「父级结束之前挂在下面的都已了结」由内核在记父级的结果、报告之前收齐（`kernel/session.md`「嵌套调用」），账本守的是父级结束以后不再收（施工 M-1）。
- 不认识的种类（例如模块的 `ext.*`）只查序号和 `turn`。报错的全文是「event <序号> cannot be appended: <why>」。
- `job.started` 只出现在 `tool.result` 的效果里：效果只有工具结果有，写法本身就保证了，不另查。工具结果照上面先查调用对不对得上，再查它的效果。
- 两种回报带不带 `turn` 不另立规矩：带的要是正在进行的那个回合，照上面那一条；它们不在「必须带 `turn`」的那几种里。内核记的一律不带（2026-09-30 定，`kernel/session.md`「回报」第 3 条）。`peer.idle` 也一样（施工 C-1）。
- `peer.watch` 的会话合不合编号的写法，读的时候就查了（`kernel/ids.md`）。工具结果先查调用、再查任务，最后查订的。

**账本记下的变化**：

| 事件 | 记下 |
|---|---|
| 每一条 | 下一条的序号加一 |
| `turn.started` | 它是正在进行的回合，也是还没撤掉的一轮，接在最后；还能恢复的撤销、排着队的、带上了还退得回的都清掉 |
| `message.user`，带着正在进行的回合 | 排进队 |
| `model.called`、`message.assistant` | 序号不大于它的 `seen` 的出队。结果是 `error`、`superseded` 的 `model.called` 出队的记成「带上了还退得回」：她一个字都没回应过（出错前回了半截的，半截回复先落了盘，已经听到了），施工 WD-10；回复、别的结果的 `model.called` 连「带上了还退得回」里不大于 `seen` 的一起去掉。回复还记下它是上一条回复，里面的工具调用都等结果。带 `purpose` 的 `model.called`（回顾这类辅助请求，施工 3-8 四补）不出队：它不是这一轮的请求，她没在里面听到排着的话，打断时照样撤得回 |
| `tool.result` | 这个调用有了结果，在等的请求、题跟着了结 |
| `tool.approval_requested`、`tool.approval_decided` | 这个调用开始、不再等确认 |
| `question.asked`、`question.answered` | 这个调用开始、不再等回答 |
| `message.withdrawn` | 撤回的出队，也不再算带上了还退得回 |
| `turn.ended` | 没有回合在进行，队和带上了还退得回的清空 |
| `context.compacted` | 记下这一次压缩：在哪一轮、替代到哪，它是还算数的最近一次；还能恢复的撤销清掉。压缩以前的回合照旧能撤（施工 6-9）。带回合编号的，替代到的「带上了还退得回」去掉：摘要里有它们（施工 WD-10）；排着的照旧不动 |
| `turn.reverted` | 撤的几轮撤掉了；在这几轮里的压缩不再算数；记下这一次撤销，连同跟着撤掉的那几次压缩。只撤一截的（施工 UN-2）：那一轮还在，只撤它序号不小于 `from` 的压缩，另记下那一轮从第几条起撤掉了（一直记着，开了下一轮也不去掉：那一截里订的通知照它不再算） |
| `turn.unreverted` | 最近一次撤销去掉，那几轮和跟着撤掉的压缩回来；只撤了一截的，那一截回来 |
| `tool.result` 效果里的 `job.started` | 记下这个任务：编号，是后台命令还是子代理，子代理的会话（施工 7-1）。撤销、恢复、压缩都不动它 |
| `job.reported` | 这个后台命令结束了，不管 `reason` 是哪一种 |
| `tool.result` 效果里的 `job.messaged` | 这个子代理欠一份回报（施工 7-7）。留言那次调用发出以后（序号大于那次调用所在的回复）已经到了回报的，算回了，不欠：送到了，它手快、先报上来了，不能让父会话一直等一份不再来的回报 |
| `child.reported` | 记下这是它最近一次回报（命令编号、序号），留过言的不再欠（施工 7-6、7-7） |
| `child.reported`，`reason` 是 `stopped`、`undone` | 这个子代理不会再报 |
| `tool.result` 效果里的 `peer.watch` | 记下订了那个会话一次：在这条结果的回合里，从带着这次调用的那条回复（`message.assistant`）的时刻算起（施工 FX-6，原来是这条结果的时刻）（施工 C-1）。账本为此记着最近一条回复的时刻 |
| `peer.idle` | 那个会话以前订的几次都了结、清掉，不管 `reason` 是哪一种 |
| `tool.nested` | 记下这个父级下面这个序号了结过（施工 M-1） |
| `tool.result`、`job.reported` | 挂在这次调用、这个任务下面记过的序号清掉：父级结束了，不会再有 |
| `session.created` | 记下父会话（`parent`，主会话没有；施工 C-2） |
| `message.user`，`by` 是别的会话 | 记下这个发话方收下的这一句：时刻、字的哈希；算没听到（施工 C-2） |
| 主对话的 `model.called`、`message.assistant` | 看到的（`seen` 及以前的）别的会话的话算听到了（施工 C-2）。回顾这类辅助请求、压缩的摘要请求、暂停着没发出去的那一条不算 |

**在等的通知**（施工 C-1，`cross-session.md` 第六条、第七条第 3 款）：

1. 订的记录是工具结果的效果 `peer.watch`，一次订记一项：在哪一轮、这条结果的序号、从这条结果的 `at` 算起、这条结果的 `cause`（施工 C-6：作废、不在了的 `peer.idle` 照它记 `cause`，查询 `watch_of(会话)` 交回起算时刻和它）。序号是这一次订的身份（施工 FX-3）：查询 `watching()` 交回每个在等的会话的 `PeerWatching`（序号、起算时刻），执行器照序号认新多出来的，通知的编号带它（`cross-session.md` 第 67 条）；时钟停住时两次订的起算时刻一样，序号不一样。撤销、恢复、压缩都不动这些记录。
2. 在等一个会话：上一次收到它的通知以后订过它，订它的那一轮还没撤掉（压缩以前的回合也算），订它的那条结果也不在撤掉的那一截里（施工 UN-2）。从哪一刻算起：这样的几次里最近订的那一次。
3. 所以撤掉订它的那一轮，就不在等了，之后到的通知不收；恢复了，又在等，从原来的时刻算起；撤了以后开了新的一轮、恢复不了了，就一直不算。
4. 又订了一次（`cross-session.md` 第六条第 2 款），从新的时刻算；撤掉又订的那一轮，回到前一次的时刻。
5. 收到 `peer.idle`，那个会话以前订的都了结：再订从新的算起，撤掉再订的那一轮就不在等了。
6. 账本随订的次数长，收到通知时清掉那个会话的：一次订一项，和任务一样随调用数长，不随日志的字节长。

**最近收下的别的会话的话**（施工 C-2，`cross-session.md` 第五条第 5 款）：防刷屏照它数，纯逻辑，载入时照日志算得回来。

1. 别的会话：`by` 是一个会话，它不是这个会话的父会话（`session.created` 的 `parent`），也不是这个会话派的子代理（`subagent_in`，被停掉的、撤掉的回合里派的也认）。还不知道父会话的账本（第 1 条以前），哪个会话都算。
2. 收下它的一句 `message.user`：这个发话方记一项，时刻（这一条的 `at`）和字的哈希（内容块照日志里的写法写成 JSON，取 SHA-256：一个字节都不差的才算一样）。
3. 还没听到：收下的这一句的序号，主对话的请求、回复看到了（`seen` 不小于它）就不算。只数主对话的：回顾这类辅助请求、压缩的摘要请求、暂停着没发出去的那一条（分类 `compaction_paused`）不算她听到了，照回报的规矩（`kernel/session.md`「回报」）。
4. 账本不知道窗口多长：时刻、哈希都记着，由内核照策略的数去数（`kernel/session.md`「别的会话发来的话」第 2 条）。随收下的句数长，一句一个时刻、一个哈希；限速管着每个发话方的句数。撤销、压缩都不动它：它们是别处来的，撤哪一轮都不拿走。

**有效历史收事件**：

1. `context.compacted`：它换成检查点，旧的检查点和序号不大于 `upto` 的事件丢掉；放在一边的撤销丢掉。被动压缩保下来的尾巴（`upto` 之后的）留着。
2. `turn.reverted`：撤掉的几轮拿走，放在一边（下面「拿走什么」）；只撤一截的那一轮只拿走那一截（`Span::covers`，施工 UN-2）。这一条本身不留。
3. `turn.unreverted`：最近一次放在一边的放回，照序号排；放回的里面有 `context.compacted` 的（撤掉压缩的撤销放在一边的），再落到检查点上。这一条本身不留。
4. `message.withdrawn`：列出的那几条 `message.user` 去掉；这一条本身不留。
5. `turn.started`：放在一边的撤销丢掉，这一条照留。
6. 别的照先后留着，`model.called`、确认、提问也在里面：进不进请求是组装的事。
7. 内存里只留这一段：压缩一次，丢掉更早的；撤掉的下一轮开始、压缩了才丢。撤掉压缩的撤销、载入，照下面「从日志的一段重建」。压缩以后、落到检查点上以后，多出来的地方放掉：一半以上空着、空着的不止 256 条的，缩到条数的一倍半（施工 V-37 上：原来压缩以前长到多少条就一直占着多少条的地方，一条 512 字节；四万条的大会话手动压缩以后 525 条占着 2,048 条的地方）。会话闲下来以后连这一段的正文也不留，只记序号（下面「闲下来收成槽」，施工 LW-10 下）。
8. 每一条先记派出去的任务（下面「派出去过的任务」），再照上面收。
9. `tool.result` 里 `file.changed` 的 `before_text`、`after_text`（改了的文件的小内容，施工 V-18，`kernel/events-bodies.md`）收下时去掉，只留哈希：内核不读它们，也不发给模型；留着就是内存随改动的次数涨，不随上下文窗口走。写盘、推送用的是内核另拿着的那一份（`kernel/session.md` 第 7、8 条：进有效历史的同时另拿一份等落盘），带着它们。留着一切的那一份（`History::whole`，`history`、看差异时读日志用）照原样留。

**父会话**（施工 C-2）：有效历史跟着「派出去过的任务」那张表记下 `session.created` 的 `parent`，`is_peer(会话)` 照它和那张表认别的会话，和账本同一个认法。组装照它给别的会话的话包标签，`history` 照它写「谁」。压缩、截出来的那一份、撤掉压缩换的那一份都带着它，载入时照 `note` 过一遍。

**派出去过的任务**（施工 7-2）：渲染回报要标题、种类；派它的那一轮撤掉了的，回报不渲染、不叫醒她（`agents.md` 第七条第 2 条）。这些在派它的那条 `tool.result` 里，那一条会被压缩换掉、被撤销拿走，回报却可能在那以后才到，所以另记一张表：

1. `tool.result` 效果里的 `job.started`：记下编号、种类、标题、子代理的会话（施工 7-7：认它发来的留言、标签里写它的编号标题，`subagent(会话)`）、那条结果所在的回合。
2. `turn.reverted`：在撤的那几轮里派的，标成撤掉了；`turn.unreverted`：在恢复的那几轮里派的，去掉这个标。撤销恢复不了了也照样标着。只撤一截的照那一截认（施工 UN-2）；一项记被几次撤销盖着、不记撤没撤（`history/mark.rs`）：先撤一截、再撤整轮，恢复整轮时那一截里派的照旧撤着。待办、包的状态两张表同样。
3. 压缩、落到检查点上不动它；`until`、`after` 截出来的那一份带着它。一个任务一项，随任务数长。
4. 载入时重建的那一段以前的事件照 `note` 过一遍，表才是全的；撤掉压缩时换的那一份照原来的（`jobs_from`），读回的那一段再收一遍，结果一样。

**常驻的事实**（施工 KF-1，`history/kept.rs`，`kernel/request.md`「事实」第 8 条）：带 `keep` 的 `context.injected` 压缩、清空以后内核要再注入一次，可压缩会换掉那一条，所以另记一张表：

1. 一种是同一个 `by`、同一个 `kind`（和内核比自己的边界事实一样）。带 `keep` 的记下这一块；不带的，这一种记过才记下（是撤回），没记过的不记：表只随带 `keep` 的块数长。
2. 常驻的是每一种最近一块没撤掉的带 `keep` 的那几块；最近一块不带的，这一种不常驻。照它们的序号排。
3. 撤销、恢复只改撤掉了没有（`history/mark.rs`，同待办）；压缩、清空、落到检查点上不动它；`until`、`after`、撤掉压缩换的那一份（`jobs_from`）带着它；载入、分叉照 `note` 过一遍底子，所以重启、分叉以后照样。

**不再回传的思考**（施工 AN-1，`history/thinking.rs`，`kernel/session.md`「思考被拒，去掉重发」）：供应商拒过发回去的思考，以后这个会话再也不发那些，前缀才和重发的那一次一样。

1. 带 `thinking_dropped` 的 `model.called`：那一家驱动记下它的 `seen`；记过的照大的，只往前走。
2. 组装照它（`History::replayable`）：序号不大于那一家记下的 `seen` 的回复里，私有数据是这一家的思考块去掉私有数据，字留着；别家的、更晚的回复里的照旧。思考块的 `summary`（施工 THS-1，`kernel/blocks.md`）在这里一律去掉，不管哪一条回复：它只给头看，去掉以后统一的请求和没有它的时候一字不差，交给扩展驱动的 `request`、请求的哈希和指纹也不变。日志、有效历史里的块不动。
3. 撤销、恢复、压缩、落到检查点上都不动它：去掉了的不再放回去，撤掉记下它的那一轮也一样。`until`、`after` 截出来的那一份、撤掉压缩换的那一份（`jobs_from`）带着它；载入、分叉时重建的那一段以前的事件照 `note` 过一遍，所以重启、分叉以后照样。一家驱动一项。

**落到检查点上**（`settle`，施工 6-9）：

1. 事件里有 `context.compacted` 的：最近的那一条当检查点，换掉原来的；事件只留序号大于它的 `upto`、不是 `context.compacted` 的；重读的原文清掉。交回换了。
2. 没有的，什么都不动，交回没换。平时那一份的事件里不会有压缩（收到压缩时已经换成检查点），只有恢复放回来的、重建时留着一切收进来的才有。
3. 放在一边的不动：里面的压缩，等恢复放回来再落。

**从日志的一段重建**（施工 6-9：撤掉压缩的撤销、载入）：

1. 这一段从还算数的最近一次压缩替代到的下一条起，一次都没有的从第 1 条起，到日志的最后一条。撤销时照撤完以后算（账本的 `read_back_from`），载入时照整份日志过完账本以后算（`compacted()`）。
2. 从 `whole()` 起，一条条收：撤销、恢复、撤回照同一套规矩，撤掉的回合里的压缩跟着拿走，放在一边。撤掉压缩的那一次撤销，它的 `turn.reverted` 也这样收。派出去过的任务照「派出去过的任务」第 4 条。
3. 收完落到检查点上：还算数的最近一次压缩当检查点。这一段里比它还早的压缩（上一次留下的尾巴里，序号比它的 `upto` 大的）一起丢掉。
4. 为什么从那一条起就够：检查点一换，它替代到的以前的就都丢了；这一段里的撤销、恢复、撤回，碰到那以前的也只是碰到早晚要丢的。算「上一轮还排着的」看的是那一轮的请求看到了哪里，看到它们的请求都在它们后面，也在这一段里。所以没有撤掉过压缩的日志，重建出来的检查点、事件、放在一边的，和一条条收过来的一样。

**拿走什么**：撤掉的几轮里带着它们回合编号的事件，加上这几轮接过去的、人亲口说的话（`message.user`，`by` 是人；`by` 是 `schedule`、写了 `person: true`、带 `command` 的也算：那是人敲 `/loop` 当场开的第一轮，施工 FX-15，2026-11-22 主会话定，同 FX-14「敲 /loop 算人开口」。重做照它重发，到点的别的定时消息照第 3 条留着）：

1. 每一轮的触发，还在有效历史里、是人亲口说的，拿走。
2. 触发它的是上一轮排着的消息（它带着上一轮的编号），或者上一轮里到的回报、子代理的留言、别的 harness 发来的话、别的会话发来的话、空了的通知（它们不带回合编号，上一轮就是紧挨着这一轮开头结束的那一轮：它的 `turn.ended` 正好是前一条，施工 7-2、7-7、7-10、C-2、C-6），上一轮又不在这次撤的里面：上一轮结束时还排着的、人亲口说的，也拿走。回报、子代理的留言、别的 harness 发来的话、别的会话发来的话、空了的通知自己是别处来的，留着（第 3 条）。「还排着的」是带着上一轮编号、序号大于上一轮的请求看到过的最后一条的 `message.user`；请求看到哪里，看上一轮的 `model.called` 和回复的 `seen`，取最大的；自动压缩暂停着、明知放不下没发出去的那一条 `model.called`（分类 `compaction_paused`）不算，排着的话她没听到，由下一轮接过去（施工 6-8 随机长跑撞到，和 6-6 上排队的规矩对齐）；上一轮一次都没请求过的，它里面的 `message.user` 都算。
3. 别处来的留着：子代理、后台命令、定时触发、群里别人说的、另一个会话发来的（施工 C-2）、空了的通知（`peer.idle`，施工 C-6）、别的 harness 发来的（施工 7-10）。后台任务下面的嵌套调用（`tool.nested`，施工 M-1）也不带回合编号、留在有效历史里，和那个任务的 `job.reported` 一样跟着「派出去过的任务」：派它的那一轮撤掉了，就算撤掉了（不渲染，本来也不进上下文）；前台调用下面的带着那一轮的编号，随那一轮拿走。触发不是 `message.user` 的（例如重启以后接着干的那一轮，由 `turn.ended` 触发）、没有触发的（手动压缩、清空单开的那一轮，施工 6-8、6-8 补）不拿别的。
4. 崩了的那一轮留下的排着的消息，归那一轮：后来人开口开的一轮是由新消息触发的，撤它不带走它们。
5. 触发它的是没有回合编号的 `message.user`（空闲时说的、重做重发的）：和它同一个 `cause`、也没有回合编号的、人亲口说的 `message.user` 也拿走（施工 4-7 再补）。重做一次重发几句，它们的 `cause` 都是重做的命令，只有最后一句开了这一轮；不拿走，撤这一轮会留下前面几句，再重做也只重发最后一句。空闲时说的一句话自己就开一轮，同一个 `cause` 的只有它。

**照请求看到的范围排**（`ordered`）：

1. 每条回复记着它的请求看到了第几条为止（`seen`），账本保证一次比一次大。以回复为界切段：第 0 段是第一条回复看到的那些，第 k 段是第 k 条回复看到的之后、第 k+1 条看到的为止，最后一段到末尾。
2. 每一段里，先是这一段开头的那条回复，接着是它的工具结果，照调用的先后；然后是这一段里别的事件，照日志的先后。第 0 段照日志的先后。
3. 请求在路上时到的事件（例如人又说了一句），因此排在这次请求的回复和它的结果后面。

**撤到最近一句**（施工 UN-2，2026-12-03 项目主人定，同 LiteMiyu 的 UN-1 口径；`history/point.rs`）：不写回合编号的撤销、重做撤到哪。

1. 只看还没撤掉的最后一轮 T，照有效历史认。T 里带着 T 的编号、人亲口说的 `message.user`（同「拿走什么」认人的话）是你中途说的；开这一轮的那一句不带（空闲时说的）或者带上一轮的（排着接过来的），不算。别的会话、后台任务、定时触发、别的 harness 交来的不当边界。
2. 听到了：T 里有一次请求、一条回复看到了它（`model.called`、`message.assistant` 的 `seen` 不小于它的序号，暂停着没发出去的那一次不算，同「拿走什么」第 2 条），或者 T 里有一次压缩替代到了它（摘要里有它）。没人听到的（崩了留下的排着的话）不当边界。
3. 最近那一句 L：听到了的里面序号最大的。一句都没有的，照旧撤整轮，写出来的 `turn.reverted` 和以前一个字节不差。
4. 一起带上的几句算一句：第一次听到 L 的那一条（请求、回复、压缩）以前，T 里这几样听到第几条为止，那以后到 L 之间你说的都跟着撤，第一句是 F。
5. 从哪一条起撤（`from`）：T 里序号大于 F、看到了 F 的第一条：请求（暂停着没发出去的那一次也算，它是为了带上那几句才发的）、回复、压缩（替代到的不早于 F）。它和它以后 T 的事件都撤，连同这一轮的收尾、她听到以后压的压缩。
6. F 和 `from` 之间留着：工具结果答的是留着的回复里的调用（内核等齐了结果才发下一次请求，所以留着的回复的结果都在 `from` 以前）；回复是那几句以前发出去的请求的（她正出字时你说的那一句，正在出的那次回答留着，下一次的撤掉）；别的会话发来的话。跟着撤的是这一段里你说的话（`messages`）。只跳整条事件，思考不会被切开。
7. 撤到一轮中间以后，发给模型的和那几句从没说过时一样：这一轮的收尾也撤了，请求里没有「回合没走完」那一句，不另画「已中断」。
8. T 的检查点在 T 里（T 中途压过）：有效历史里看不到压掉的那几句，先读回日志（「撤掉压缩」），照留着一切的那一份找，再记。撤到的那一截没碰到压缩的，读回来落到同一个检查点上。

**撤销**（`Revert`）：

1. 有回合在进行：拒绝，`turn_running`。头先打断再撤。
2. 不写回合编号的，撤到最近一句（上面「撤到最近一句」），没有的撤还没撤掉的最后一轮；一轮都没有（没说过话、都撤掉了）：拒绝，`nothing_to_revert`。写了回合编号的照旧整轮撤。
3. 没有那一轮、它已经撤掉了：拒绝，`unknown_turn`。写的序号不是一轮的开头也照这一条判。压缩以前的回合照样能撤（施工 6-9，`compaction.md` 第十一条）。
4. 撤的几轮里有还算数的压缩的（账本的 `read_back_from` 有）：先读回更早的日志，读回来了再记（下面「撤掉压缩」）。没有的，当场记。
5. 记一条 `turn.reverted`：`turns` 是那一轮和它以后还没撤掉的每一轮，照先后；撤到最近一句的，`turns` 只有最后一轮，另写 `from`、`messages`（施工 UN-2）；`by` 是撤销的人，`cause` 是这个命令，不带回合编号。
   - 撤掉的那几轮（撤到最近一句的是那一截）里派出去、还在跑的任务（账本的 `running_jobs` 里，有效历史照回合认出是这几轮派的，施工 7-8）：同时出 `StopJobs { jobs, by, cause }`，照编号，`by`、`cause` 是撤销的人和命令，排在 `Append` 后面；读回日志的，排在 `Recall` 后面。一个都没有的不出。执行器停好了交回报：后台命令的是 `JobEnded`（`undone`），子代理的是子会话交来的 `Report`（`undone`），都照「回报」只记下、不叫醒（`kernel/session.md`）。撤销不等它们，照第 6 条回应（`agents.md` 第七条第 1 条）。
6. 它落了盘就回应，附上它的序号。文件不改回（施工 U-1）。
9. 撤了就跟没说过一样：请求里不写撤销过什么。
10. 撤销不改现在的权限：撤掉的回合里切的级别照样算（`kernel/session.md`「切权限级别」第 7 条）。跟着撤掉的只是她看到过的那几块权限，下一个边界照有效历史里还剩的最近一块比，级别不一样的用切换那一份告诉她（`kernel/request.md`「事实」第 2 条，施工 2-7 补）。

**重做**（`Redo { text, attachments }`，施工 4-7 再补，2026-09-30 项目主人定：一个命令，只重做最后一轮）：

1. 有回合在进行：拒绝，`turn_running`。
2. 撤到最近一句的（施工 UN-2，上面「撤到最近一句」）：只撤那一截，重发跟着撤的那几句，换的是它们里的最后一句，由它开新的一轮；那几句都是人的话，照第 3 条看换过以后剩不剩东西。没有的照下面整轮重做。最后一轮里有还算数的压缩的，一律先读回再判（第 4 条）。
   最后一轮（账本的 `last_turn`）是人说的话开的才能重做：它的 `turn.started` 有 `trigger`，触发的那一条是人亲口说的 `message.user`（`by` 是人）。一轮都没有（没说过话、都撤掉了），或者最后一轮是回报叫醒的、另一个会话的话开的（施工 C-2）、空了的通知开的（施工 C-6）、别的 harness 发来的话开的（施工 7-10）、手动压缩、清空单开的、重启以后接着干的：拒绝，`not_redoable`，什么都不记。
3. 开这一轮的那一句照第 6 条换过以后一块都不剩（例如原来只有字，字换成空的）：拒绝，`empty_message`，什么都不记。
4. 第 2、3 条照有效历史看。那一轮中途压过的（撤它要读回日志），读回来以后照重建的那一份找最近那一句、再看；那时不能的，照样拒绝 `not_redoable`、`empty_message`，读回来的不用、有效历史不换。
5. 撤销那一半照「撤销」：记一条 `turn.reverted`，`turns` 只有最后一轮，`by` 是重做的人，`cause` 是这个命令；撤到还算数的压缩的先读回（「撤掉压缩」）；那一轮派出去、还在跑的任务一起停（撤销第 5 条的 `StopJobs`，施工 7-8）。读回的时候照撤销拒绝别的命令，`restoring`。文件不改回（施工 U-1）。
6. 重发：撤掉拿走的（「拿走什么」）里人亲口说的 `message.user`，除了带着那一轮编号的（那一轮中途来的话），照日志的先后，一句一条追加：就是排着接过来的几句和开这一轮的那一句（开这一轮的在最后）。内容块、`by` 照原来的，附件跟着；`cause` 是这个命令；不带回合编号。开这一轮的那一句照 `text`、`attachments` 换：两样都没有的原样；有的，字是 `text`（没有的照原来那一句的文字块），后面接附件 `attachments`（没有的照原来那一句里文字以外的块，照原来的先后），空的就是不要，和 `session.send` 写的一样字在前、附件在后。排着接过来的几句照原样。
7. 由开这一轮的那一句的新的那一条开新的一轮（「回合」第 1 条，`kernel/session.md`）：`cause` 是这个命令，事实照常比着注入。
8. `turn.reverted`、重发的几句、新的一轮的开头同一批追加。
9. 都落了盘才回应，附上 `turn.reverted`、重发的每一句的序号，照先后；新的一轮的开头不在里面，和发消息一样（`kernel/session.md`「命令和回应」第 3 条）。
10. 新的一轮开了，撤销恢复不了（「恢复」第 1 条，`02-内核.md` 第六节「撤销与恢复」第 4 条）。它的请求和撤掉的那一轮的第一次请求一字不差：撤掉的那一轮的事实跟着撤了，新的一轮照同样的比法注入；开这一轮的那一句照样挪到回合开始的地方，排着接过来的几句照样在前面（`kernel/request.md`「组装」第 6 条）。上一轮是打断、出错结束的，它结束的那一句在重发的几句前面，这时不完全一样；隔了一个整点、中间切过权限、换过工作目录的，事实跟着变。
11. 读回日志做到一半崩了的：撤销是读回来以后才记的，日志里还没有它，载入以后和没重做过一样，不补、不重做。

**撤掉压缩**（施工 6-9，`compaction.md` 第十一条；照压完重读那一对的样子，内核不碰磁盘）：

1. 出「读回日志」`ReadBack { from }`：`from` 是账本的 `read_back_from`。会话进入读回：这时来的命令，接受过的照上一次回应，别的拒绝，`restoring`；这个撤销命令的编号这时还没记下，它再来也是 `restoring`。会话不算空闲。
2. 执行器只读地读日志，从第 `from` 条到最后一条，送回 `ReadBack { at, from, events }`。
3. 对得上的才收：在读回、`from` 一样、`events` 从第 `from` 条起一条接一条，连到追加过的最后一条。对不上的当过时的不理，接着等。
4. 收了：有效历史照「从日志的一段重建」换掉，`turn.reverted` 在落到检查点上之前收进去。它照撤销的第 5 条记，时刻是 `ReadBack` 到的时刻。
5. 接着照撤销的第 6 条回应。
6. 新的检查点重读过文件的，同时出 `Recall`（下面「重读的原文」），排在 `Append` 后面。
7. 执行器读不了日志的（磁盘出错、日志坏了），会话停下（`session/actor.md`）：这个撤销收到「会话停了」，下次用到时从磁盘重新载入，坏了的日志在那时报出来。

**恢复**（`Unrevert`）：

1. 没有能恢复的撤销（没撤过，或者撤了以后开过回合、压缩过）：拒绝，`nothing_to_unrevert`。有回合在进行时一定是这一种：那一轮是撤销以后开的。
2. 连着撤了几次的，一次恢复一次，从最近的往前。
3. 记一条 `turn.unreverted`：`turns` 照那一次撤销原样写，`by` 是恢复的人，`cause` 是这个命令。之后和撤销的第 6 条一样。撤销停掉的任务不再起来，也不交停任务的动作（施工 7-8）。
4. 恢复只在下一轮开始之前，中间没发过请求：撤掉的回到原来的位置，下一次请求接着撤销前的那一次往下长。
5. 那一次撤销撤掉了压缩的：撤掉的压缩跟着回来，不读磁盘、不请求模型。放回来的里面有压缩，有效历史落到最近的那一次上（「有效历史收事件」第 3 条），它重读过文件的，同时出 `Recall`（施工 6-9）。

**重读的原文**（施工 6-9，`compaction.md` 第九条「内核和执行器怎么交接」第 5 条）：

1. 检查点换了、原文不在内存里的时候，内核出「取回原文」`Recall { blobs }`：新检查点 `restored` 里每一份的 blob，照先后。有三种时候：载入以后、撤掉压缩的撤销、恢复了压缩。新检查点没有重读过文件的（没有检查点的也是），不出。
2. 压缩的时候不出：原文照 `Reread` 交回的记下。
3. 执行器照 blob 读出原文，送回 `Recalled { texts }`，读不出来的、不是 UTF-8 的不交；做完才收收件箱，所以这之后的请求照原文组装。
4. `Recalled` 什么都不出，原文放进有效历史（`recall`）。晚到的、不是现在这个检查点的，照 blob 找不到它，渲染不用；下一次换检查点时清掉。没交回的那一份，渲染时整块不写。

**载入**（施工 6-9 改成两遍）：

1. 整份日志一条条过账本：坏日志在这里拦下；过完，账本认出哪几次压缩还算数。
2. 有效历史照「从日志的一段重建」：从还算数的最近一次压缩替代到的下一条起。撤销、恢复、撤回、压缩照样做一遍：载入以后照样能恢复，撤掉了压缩的那一次也能。
3. 那个检查点重读过文件的，载入交回的动作里第一个是 `Recall`。

**闲下来收成槽**（施工 LW-10 下。2026-11-22 项目主人定：没有回合在运行的会话占用的堆不超过 150 kB，并且和历史的长短无关；再说话时第一次请求多十几毫秒可以接受）：

1. 收：会话歇着的时候（`kernel/session.md`「闲下来收成槽」第 1 条），执行器让内核把有效历史收起来。内核把有效历史里的检查点、检查点之后仍然有效的事件、撤销以后放在一边的几截事件整条取出来，交还给执行器，自己只记下它们的序号。序号按照原来的先后记录，连续的序号记成一段，因此一千条的有效历史只占几十字节。派出去过的任务、待办、包的状态、重读的原文、这个会话的编号这几样记录仍然保留，因为它们不随上下文增长，而且重读的原文不在日志里，无法读回。留着一切的那一份历史（`History::whole`）不会被收起来。
2. 从哪里读回：从记下的序号里最小的那一条开始，一直读到日志末尾。分叉出来的会话记下的序号可能早于它自己的第一条事件，因为它的底子在父会话的日志里；此时执行器会连同底子一起读（`session/actor.md`「闲下来收成槽」第 3 条）。
3. 放回：内核按照记下的序号，从读回的事件里逐条查找并取出。取出的事件是拷贝出来的一份，读回的那一份仍然由执行器释放。内核按照「有效历史收事件」第 9 条去掉改动过的文件的原文，然后把事件原样放回原来的位置。因为读回的事件和追加时写下的是同一行日志，所以放回的内容和收起来以前完全相同，投影出的请求逐字节一样。
4. 读回的事件里缺少要放回的那一条（日志被截短、读的时候被改短，或者那一行被换掉）：内核不做任何修改，有效历史仍然保持收起来的状态，并且报出缺少的是第几条（`the log has no event <序号> to put back`）。之后读回的事件齐全时，内核可以正常放回。
5. 收着的时候又追加了事件：任务、待办正常记录，整条事件另外存放。有两种情况会这样：一种是群里旁听的话、`events.append` 记的事件，它们不看历史，收着时直接送进内核（`kernel/session.md`「闲下来收成槽」第 5 条，施工 LW-36）；另一种是历史读不回来，但是执行器仍然送进了输入，此时投影看到的是空的历史。放回时，内核先按照槽里的序号放回，再把另外存放的事件按先后接在后面，结果和一直没有收起来时相同。
6. 从日志的一段重建的历史（载入、撤掉压缩）落到检查点上时，也去掉改动过的文件的原文（同第 9 条）。这样，重建的历史、一路追加的历史、放回来的历史三者完全相同。
7. 落了盘的并进槽里（施工 LW-36，`landed(落到第几条)`）：一直有人说话的群会话收着时，另外存放的事件会一直增长，内存照样随条数长。所以「落了盘」以后，内核从另外存放的那一份的最前面起，把已经落盘、并且只是照先后接在后面的事件并进槽里，只记序号（连续的序号接在最后一段上），碰到还没落盘的、或者不是只接在后面的那一种就停下。不是只接在后面的是压缩、撤销、恢复、撤回和 `turn.started`（它会清掉放在一边的撤销）；判断用的是「有效历史收事件」里收事件的同一个函数（`history.rs` 的 `follows`）。这几种事件的输入本来就要先放回，只有读不回来、执行器仍然送进输入时才会留在另外存放的那一份里；它们和它们后面的事件都仍然另外存放，放回时照先后接上，所以先后不乱。必须等落盘以后才并：放回时这些事件要从日志读回，还没落盘的事件日志里没有，读回时会缺少那一条（第 4 条）。并进槽以后，放回的历史和一直没有收起来时逐字段相同，包括夹在旁听消息中间的 `ext.*` 事件。

### 出错

账本拦下的是内核的 bug 或者坏了的日志，报错是英文，给查问题的人看，写进运行日志（施工 4-9 再补四中：原来是中文）：「event <序号> cannot be appended: <why>」，`why` 见上面的表。内核自己造的过不了，内核当场停下；载入时过不了，载入不了（`session.md`「出错」）。

命令的拒绝：

| 原因码 | 中文 | 英文 |
|---|---|---|
| `turn_running` | 回合进行中。 | A turn is in progress. |
| `unknown_turn` | 回合不存在。 | Turn not found. |
| `nothing_to_unrevert` | 没有可恢复的撤回。 | Nothing to restore. |
| `restoring` | 正在撤回或恢复。 | Undo or restore in progress. |
| `nothing_to_revert` | 没有可撤回的回合。 | Nothing to undo. |
| `not_redoable` | 无法重做。 | Cannot redo. |

给人看的话由核心照头的语言配（`crates/miyu-endpoint/src/refusal.rs`）。`not_redoable` 一个原因码管两种（最后一轮不是人的话开的、一轮都没有），说法 2026-09-30 项目主人定，头当一条提示通知显示。

### 守着它的

| 测试 | 守哪几条 |
|---|---|
| `crates/miyu-kernel/src/ledger/tests.rs` | 一整个会话追加得进；序号；只有第 1 条是会话创建；回合开始；`turn` 是正在进行的；调用编号；结果要有在等的调用；回合结束时调用都有结果；压缩只前进，撤掉的压缩不算；不带 `turn` 的压缩不收；回复、`model.called` 的 `seen`；只能撤回排着的；请求和决定、题和回答跟着调用 |
| `crates/miyu-kernel/src/history/thinking/tests.rs`（施工 AN-1） | 不再回传的思考：记下的 `seen` 只往前走；序号不大于它的回复里这一家的思考去掉私有数据，别家的、更晚的照留；撤掉记下它的那一轮不放回去；`until`、`after`、载入照 `note`、撤掉压缩换的那一份一样 |
| `crates/miyu-kernel/src/ledger/tests/hosted.rs`（施工 HT-1） | 供应商侧工具的编号接在工具调用后面的收、混着数的拒（`hosted_tools_are_numbered_after_the_tool_calls`）；它不欠结果，回合不用等它（`a_hosted_tool_is_not_waiting_for_a_result`）；旧版本只数工具调用也读得进（`an_old_version_still_reads_the_tool_call_ids`） |
| `crates/miyu-kernel/src/ledger/tests/manual.rs` | 没有 `trigger` 的回合开始也收，别的回合的规矩照查（施工 6-8）；摘要是空的只许清空，没写原因、别的几种、不认识的都拦下（施工 6-8 补） |
| `crates/miyu-kernel/src/ledger/tests/model.rs`（施工 3-8 四补从 `tests.rs` 分出来） | `model.called` 的 `seen`；回顾的两条不带回合编号，有回合在进行时也收；`session.recapped` 照到的在它之前；回顾的 `model.called` 照到了排着的那句，那句照样撤得回，主请求的照到了就撤不回；`replaced` 只和 `model` 一起出现，空闲时、回合里都收（施工 8-10）；`from` 只和 `permission` 一起出现，以前只有 `permission` 的照收（施工 PL-1） |
| `crates/miyu-kernel/src/ledger/tests/jobs.rs`、`jobs/reports.rs`、`jobs/numbers.rs` | 施工 7-1 的每一条各一个被拦下的例子、一个放行的例子：编号不重复（同一条里、后来的、撤掉的回合里的；照整个编号比、用过的最大编号照最后一段数，`jobs/numbers.rs` 的 `prefixed_job_ids_count_by_their_last_part`，施工 7-1 补）；`agent` 带会话、`command` 不带、不认识的种类不管；后台命令只报一次结束、回报对不上的；子代理的回报对得上会话和 `by`、报好几次、停了的不再报、`aborted` 以后还能报；两种回报带 `turn` 的要是正在进行的那一轮；子会话的 `depth`、`parent` |
| `crates/miyu-kernel/src/ledger/tests/jobs.rs` 的 `a_message_to_a_subagent_makes_it_owe_a_report`、`a_report_that_arrives_while_the_message_is_on_its_way_answers_it`（施工 7-7） | `job.messaged` 只能给这个会话派的子代理（后台命令、不认识的种类、没派过的拦下）；留了言欠一份回报、报了不欠；调用发出以后到的回报算回了；`subagent_in`、`subagents` |
| `crates/miyu-kernel/src/ledger/tests/peers.rs`（施工 C-1） | 订的是自己的拒、同一条结果里有一个是自己的整条不收、不知道自己是谁的账本不查（`a_session_cannot_watch_itself`）；`peer.idle` 只认在等的：没订过的、订了别的、等到过的都拒，订它的那一轮还在进行时到的照收（`a_notice_is_taken_only_while_watching`）；`by` 对得上原因、不认识的原因不查、哪一种都算等到了头（`a_notice_is_by_the_session_or_by_the_kernel`）；撤掉订它的那一轮不算在等、恢复了照原来的时刻又算、恢复不了了一直不算（`undoing_the_watching_turn_stops_the_watch`）；又订从新的时刻算、撤掉又订的回到前一次、等到过以后再订的撤掉就不在等（`watching_again_counts_from_the_new_moment`）；每一次订带着订的那条结果的序号，时钟停住时同一个时刻又订，序号不一样（`a_watch_at_the_same_moment_is_told_apart_by_its_seq`，施工 FX-3） |
| `crates/miyu-kernel/src/ledger/tests/said.rs`（施工 C-2） | 别的会话不是父会话、不是派的子代理，还不知道父会话的哪个都算；只有别的会话的话记下、照时刻数（含正好那一刻）、哈希一字不差；还没听到的：回顾的请求不算听到，主请求看到哪里算到哪里，回复看到了也算 |
| `crates/miyu-kernel/src/ledger/tests/seal.rs`（施工 C-8 下） | 封存只在两轮之间、只记一次；封存以后照记别的、不再开一轮 |
| `crates/miyu-kernel/src/ledger/tests/triggers.rs`（施工 O-14 上） | `triggers` 最后一条要是 `trigger`、排好不重、都是旁听的、都没当过触发；撤掉的回合当过的照样算；`overheard`、`answered` 答得对；人说的照旧能开 |
| `crates/miyu-kernel/src/session/tests/peers.rs`（施工 C-1） | 会话知道自己是谁：造的会话订自己当场停下，载入的日志订自己拒绝，订别的会话的照收、载入以后照样在等 |
| `crates/miyu-kernel/src/session/tests/scenario/undo_point.rs`（施工 UN-2） | 撤到最近一句：工具跑着时说的那句被听到，第一次 `/undo` 只撤它和听到它以后的（`from`、`messages`），重新载入以后再撤是整轮（和以前逐字节一样），恢复一次一次地放回；撤完接着说，请求和从没说过那一句时一样（少的只是那一轮的第二条回答和收尾）；一次请求一起带上的两句一次撤；那一句以后压过的先读回、压缩跟着撤；没有中途的话照旧整轮；以前的 `turn.reverted` 照整轮读 |
| `crates/miyu-kernel/src/history/tests/point.rs`（施工 UN-2） | 撤到哪：工具跑着时说的（结果留着）、她正出字时说的（那条回复留着）、一次请求一起带上的两句、别的会话的话不当边界、听到那一句的压缩跟着撤（账本里那次压缩不再算数、那一轮还在）、没人听到的和只有开轮的话的撤整轮；撤一截、恢复、再撤整轮的有效历史；账本查 `from`、`messages` 落在哪 |
| `crates/miyu-assemble/tests/undo_point.rs`（施工 UN-2） | 撤到一轮中间以后接着说，请求和那一句从没说过、直接说新的一句时一字不差：规范字节、三家接口的字节 |
| `crates/miyu-kernel/src/ledger/tests/undo.rs` | 压缩以前的也能撤，撤的范围里的压缩不再算数，恢复了跟着回来；`read_back_from` 从哪一条起、撤不到压缩的没有；撤一轮和它以后的全部；回合进行中不能撤；只恢复最近一次；下一轮开始、压缩以后不能恢复；以前的 `files.restored` 现在只是不认识的种类，账本不另拦（施工 AUD-2） |
| `crates/miyu-kernel/src/history/tests.rs` | 压缩重开有效历史；被动压缩的尾巴；最新的检查点换掉旧的；照请求看到的范围排（图上那一轮、请求在路上时来的话、压缩以后的尾巴）；撤回的和撤回本身都不留 |
| `crates/miyu-kernel/src/history/tests/undo.rs` | 撤掉回合和触发它的话；重做一起重发的几句一起撤、别的命令的不撤（施工 4-7 再补）；没有触发的那一轮不拿别的（施工 6-8）；暂停着没发出去的请求不算听到过（施工 6-8）；撤以后的几轮；别处来的留着；接过去的排着的一起撤；上一轮听到过的留着；出错的请求也算听到过；崩了的排着的归那一轮；恢复放回原处、一次一次地恢复；下一轮、压缩丢掉放在一边的 |
| `crates/miyu-kernel/src/session/tests/scenario/undo_jobs.rs`、`random/watch/jobs.rs` 的 `stop_checked`（施工 7-8） | 撤销停掉那几轮派出去、还在跑的：`StopJobs` 的编号、`by`、`cause`；结束了的、别的回合派的不停，报过以后又被留了言的照停；`undone` 只记下；恢复不停也不起；重做一样；随机测试里停的正好是那几个（`agents.md`「守着它的」） |
| `crates/miyu-kernel/src/history/tests/jobs.rs`（施工 7-2） | 派出去过的任务：标题、种类压缩掉派它的那一条也在；撤掉派它的那一轮标上、恢复去掉、恢复不了了照样标着；只记任务不留事件，换一份照原来的；由上一轮里到的回报接着开的一轮撤掉，带走上一轮排着的话、回报留着；闲着时由回报开的一轮撤掉，不拿别的 |
| `crates/miyu-kernel/src/history/tests/texts.rs`（施工 V-18） | 有效历史收下工具结果时去掉改了的文件的原文、哈希和别的效果照留；留着一切的那一份照原样留着（「有效历史收事件」第 9 条） |
| `crates/miyu-kernel/src/history/tests/fit.rs`（施工 V-37 上） | 压缩以后缩容：内容、先后不变，空着一大半的缩到一倍半，空着的不多的不动，留着一切的那一份落到检查点上一样缩 |
| `crates/miyu-kernel/src/history/tests/shelf.rs`（施工 LW-10 下） | 放回的和收起来以前一样（检查点、之后的、放在一边的撤销）；读回的少一条、缺一条的不放、照旧收着，齐了照常放回；收着时追加的放回以后和一直没收一样；留着一切的不收；改了的文件的原文放回时也去掉，从日志重建的放回也一样；收着时追加的旁听的话、`events.append` 记的落了盘并进槽里，放回时从日志读、和一直没收的逐字段一样，还没落盘的不并，夹着不能并的那一种时它和后面的照旧另放、先后不乱（施工 LW-36）（「闲下来收成槽」） |
| `crates/miyu-kernel/src/history/tests/settle.rs`（施工 6-9） | 落到检查点上：最近的压缩当检查点、比它早的一起丢、原文清掉、没有压缩的不动；从日志的一段重建：撤掉的回合里的压缩放在一边，恢复放回来换检查点；没有撤掉过压缩的日志，重建的和一条条收的一样；留着一切的那一份恢复了压缩照先后留成一条 |
| `crates/miyu-kernel/src/session/tests/revert.rs` | 撤最后一轮、从前面的一轮撤；回合进行中拒绝；没有、撤掉了的拒绝；恢复以后请求接着往下长；两次撤销一次一次恢复；下一轮以后没得恢复；载入以后一样；撤过的重启轮不接 |
| `crates/miyu-kernel/src/session/tests/edits.rs`（施工 U-1） | 撤掉的那一轮改过文件的，撤销照样只记那一条、落了盘就回应，不交出别的动作、不挡紧跟着来的命令 |
| `crates/miyu-kernel/src/session/tests/redo.rs`、`scenario/redo.rs`（施工 4-7 再补） | 重做最后一轮：一批里撤掉、原话再发、新开一轮，落了盘才回应、附撤销和重发的几句；换了话的只换开这一轮的那一句、附件照带；只换附件的字照原来的、不要附件的只剩字、字和附件都换的；换过一块都不剩的拒 `empty_message`（原来只有字换成空的、原来只有图不要附件）；排着接过来的几句一起重发、照先后；重做过的再重做、再撤销都带着全部几句；改过文件的先改回再发；撤掉压缩的先读回再发，读回以后才看得出不能重做的照样拒绝；回报叫醒的、手动压缩、清空、重启接着干的、没说过话、都撤掉了的拒 `not_redoable`，有回合在进行的拒 `turn_running`；重做以后不能恢复；同一个编号再来照上一次回应；载入以后一样 |
| `crates/miyu-assemble/tests/redo.rs`（施工 4-7 再补） | 重做以后新的一轮的第一次请求和撤掉的那一轮的第一次请求一字不差（统一的请求、编码成线上的字节都比）：空闲时说的一句、排着接过来的几句 |
| `crates/miyu-kernel/src/session/tests/revert/compaction.rs`（施工 6-9） | 撤掉压缩：先读回、读回的时候拒绝命令、不算空闲；读回来的对不上的（少一条、起点不对、中间断了）不理；撤销记在读回来的那一刻；回到前一个检查点、一次都没有的从头；撤不到压缩的不读；恢复不读磁盘、不请求模型、放回压缩；一次撤掉几次压缩；载入时认出哪次还算数，载入以后照样能恢复；不带回合的压缩载入不了 |
| `crates/miyu-kernel/src/session/tests/scenario/rebuild.rs` | 检查点换了取回重读的原文：撤到没有检查点的不取，恢复了、载入以后、撤掉后来的一次回到它的，都取回它那几份（施工 6-9） |
| `crates/miyu-kernel/src/session/tests/scenario.rs` | 撤销、恢复、再说一句；压缩以后事实重新注入（替身的压缩单开一轮，施工 6-9） |
| `crates/miyu-kernel/src/session/tests/random/watch/undo.rs`、`watch/redo.rs`、`watch/reading.rs`、`watch/effects.rs`、`random/undoing.rs`（施工 6-9；重做施工 4-7 再补；施工 U-1 拿掉了改回文件那两份） | 随机输入里撤销、恢复、重做照规矩接受或拒绝，读回日志时来的命令一律 `restoring`，工具报的效果照样记（不占随机数）；不写回合编号的撤销、重做撤到最近一句，看守照整份日志另写一份找法（`watch/undo.rs` 的 `point_of`）对 `from`、`messages`，要走到撤到最近一句、它先读回、一起带上的几句、重做撤到最近一句（施工 UN-2）；重做重发的正好是撤掉的人的话、由最后一句开一轮；撤销、恢复、压缩随机交错：撤掉压缩的先读回、恢复不读、换回来的检查点取回原文；请求照撤销、恢复以后的历史；过时的、对不上的读回不理 |
| `crates/miyu-kernel/src/session/tests/random/watch/jobs.rs`（施工 7-1） | 执行器替身在工具结果里派任务，后台命令和子代理轮着来，编号接着用过的最大的往下数，每隔两个接在前缀 `j9` 后面（带前缀的和不带的混在一份日志里，施工 7-1 补）：随机的撤销、恢复、压缩、崩了载入里账本照收（载入时整份日志再过一遍）。两种回报施工 7-2 接上（`watch/reports.rs`，`kernel/session.md`「守着它的」） |
| `crates/miyu-kernel/src/facts/tests.rs`、`crates/miyu-kernel/tests/sample_facts.rs` | 事实照有效历史比：压缩、撤销以后重新注入 |
| `crates/miyu-kernel/src/history/tests/kept.rs`（施工 KF-1） | 常驻的事实：最近一块定、改了原文换成新的、不带 `keep` 撤回、两个 `by` 同一个类别名各算各的；压缩以后还在；撤掉记它的那一轮没了、恢复回来；没用过 `keep` 的不记 |

### 出处

- `02-内核.md` 第九节「日志追加时查的规矩」、第六节「撤销与恢复」「排队的消息」。
- `03-事件模型.md` 第六节「照每次请求看到的范围排」、第七节「压缩、撤销、分叉」「有效历史」。
- `07-存储.md` 第七节：内存里的东西随上下文窗口走，不随日志走；撤销撤掉压缩时临时从磁盘读回。
- `09-压缩.md` 第九节、Z10：压缩能撤销，撤掉压缩时读回更早的一段（施工 6-9；蓝图 `compaction.md` 第十一条）。
- `10-自带软件.md` 第七节「撤销」「改回文件的细则」、B7。
- `04-核心协议.md` 第九节：`session.revert`、`session.unrevert`、`session.redo` 的参数、回应、原因码。
- `agents.md`「对外的样子」：任务的几条规矩（施工 7-1）。
- `cross-session.md`「效果 peer.watch」「事件 peer.idle」第六条、第七条第 3 款：在等的通知（施工 C-1）。

### 还没有的

- 分叉（`03-事件模型.md` 第七节）：想回到压缩以前、又想留着后来的几轮，要从那里分叉，现在没有分叉。
- 隐私抹除（`03-事件模型.md` 第七节）：存储层的事，不是事件。
