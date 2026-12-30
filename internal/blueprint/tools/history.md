## `history`

### 是什么

翻这个会话自己的日志：按关键词找，按序号读，也能按时间、谁说的筛。压缩换出去的旧内容都还在日志里，她用它取回（`09-压缩.md` Z1）。只读这个会话自己的日志，不碰文件，不报效果。多一格 `session`（施工 C-4）：写了的读别的会话的日志，和读自己的日志走同一条路。认得出的只有 `sessions` 列得出的本机会话，场所会话读不到（施工 O-3）。

状态：6-4 做好了（2026-09-29）：关键词加筛选，读会话自己的整份日志，压缩换出去的找得回。V-45（2026-11-04）边读边算、边挑边扔：交回的字一个字节没变，内存不随日志长。V-49（2026-11-05）每一行只解要的种类：交回的字一个字节没变，只有不要的种类的正文合 JSON、不合写法的不再报读不了（2026-11-05 项目主人批，同判官的口径）。2-7 补（2026-10-01）列出人切权限级别。C-4（2026-10-01）加 `session`：认出这个会话看得到的别的会话，只读地开它的日志；找不到、对得上不止一个、这个会话没有列会话的端口各拒一句。施工定下的技术细节写在各节里；向量一路、索引见「还没有的」。

### 在哪

施工时照这个放：

| 代码 | 管什么 |
|---|---|
| `crates/miyu-basesystem/src/history.rs` | 参数、读日志、筛；`session` 认出来的不是她自己的，只读地开那个会话的日志再读（施工 C-4） |
| `crates/miyu-basesystem/src/history/collect.rs`（施工 V-45） | 边读边挑：日志一块块交给 `miyu_store::sweep`，定下来的那一截挑出算一条、筛得进的，「读」只留从头一页放得下的几条，「找」只留最新一页放得下的几条和摘出来的一段；她自己翻记录的调用照定下来的回复记；别的会话照读到的每一条记的任务读完再认；放早了的再读一遍，骨架认不得、调用编号对不上规矩的整份读（「怎么走」第 3 条）；每一行只解要的种类（`ONLY`，施工 V-49） |
| `crates/miyu-basesystem/src/history/entry.rs` | 一条事件算不算一条、一条的原文怎么写、「谁」那一格（别的 harness 发来的写名字，施工 7-10；别的会话发来的写短编号，施工 C-2；场所里的人写发的人，施工 O-42）；人切权限级别的那一条（施工 2-7 补） |
| `crates/miyu-basesystem/src/history/page.rs` | 找、读：一页怎么写、往下翻、整页上限、摘一段 |
| `crates/miyu-basesystem/src/history/time.rs` | `since`、`until` 的写法 |
| `crates/miyu-kernel/src/history.rs` | `History::whole()`：留着压缩替代掉的，撤销、恢复、撤回照有效历史的规矩算（`kernel/history.md`）；`History::note` 只记派出去的任务（认别的会话） |
| `crates/miyu-store/src/sweep.rs`、`sweep/bones.rs` | 读一遍、边读边过有效历史，谁都撤不到的那一截交给调的一方就放（施工 V-45 从端点挪来，`store.md` 第 7 条 `sweep`） |
| `crates/miyu-kernel/src/time.rs` | 照时区写到分钟、照时区的日期和钟点换回时刻 |
| `crates/miyu-tool/src/log.rs` | 这个会话日志的只读入口：`ReadLog`，`Call.log` 带着；`read_range_only` 只解要的种类（施工 V-49） |
| `crates/miyu-kernel/src/event/only.rs` | 只解要的种类读一行（`Event::from_line_only`，施工 V-39 上补）：有效历史照种类认的全解，`model.called` 只解撤销看的几格（施工 V-49 `history` 也用） |
| `crates/miyu-tool/src/sessions.rs` | `SessionsPort::open`（施工 C-4）：只读地开别的会话的日志，交回 `Log`；`find_session` 认 `session` 写的是哪一个（C-3 做好） |
| `crates/miyu-store/src/log/open.rs` | `read_range_only`：只读地从第一条起一块块读，只解要的种类（施工 V-49；V-45 是全解的 `read_range`，以前是 `read_segments` 一段段读） |
| `crates/miyu-session/src/tools.rs` | 执行器把这个会话日志的只读入口、会话的时区、列会话的端口交给这次调用（`sessions`、`history` 共用的 `Call.sessions`） |
| `crates/miyu-session/src/sessions.rs` | `Lister::open`（施工 C-4）：转给会话表的 `SessionPort::read_log` |
| `crates/miyu-session/src/spawn.rs`、`crates/miyu-endpoint/src/spawn.rs` | `SessionPort::read_log`（施工 C-4）：会话表这一头只算出会话的真实目录，不读盘，`Log` 包着它，`read_range_only` 照序号一块块读、只解要的种类（施工 V-45、V-49，同这个会话自己那份）；`miyu-endpoint` 已经直接依赖 `miyu-store`（`peek` 先例），不必把 `miyu-session` 里自己那份 `LogDir` 公开出来 |
| `resources/software/basesystem/tools/history.json` | 说明和参数格式 |
| `resources/software/basesystem/history/*.txt` | 输出里给她看的几句；`agent.txt` 是别的 harness 发来的那一条的「谁」（施工 7-10）；`session.txt` 是别的会话发来的那一条的「谁」（施工 C-2）；`permission.txt` 是人切权限级别的那一条的原文（施工 2-7 补） |
| `resources/software/basesystem/human/{zh,en}.json` | 显示名、结果那一句 |

**交给工具的**（施工 6-4，C-4 多一格）：一次调用的 `Call` 多三格，别的工具不看（`sessions` 那格和 `sessions` 工具共用）。

- `log`：这个会话日志的只读入口（`ReadLog`）。一块块交出事件，交给的函数交回「不读了」就停；最后一段末尾没写完的半行跳过，一个字节都不写：会话正在往里写。执行器照会话的目录造，`history` 用它的 `read_range_only` 从第一条读、只解要的种类（底下是存储的 `read_range_only`，从第一条读的照整份自检，施工 V-45、V-49；默认的照 `read_range` 全解，测试里的假日志用）。测试里的假调用没有，`history` 照「读不了日志」出错。
- `offset`：会话的时区，执行器照会话现在的环境交（`kernel/facts` 的 `Environment`，头报上来换了跟着换）。没有环境的测试照 UTC。读别的会话时这一格不变：时刻照这个会话自己的时区写，和读的是哪一份日志无关（施工 C-4）。
- `sessions`（施工 C-3，C-4 多用一个方法）：列会话的端口（`SessionsPort`）。`session` 参数写了的，先经它的 `list` 列出这个会话看得到的主会话、和 `find_session` 一起认出是哪一个，再经它的 `open` 只读地开那个会话的日志。没有这个端口的（子会话、场所会话、测试里的假调用）写了 `session` 直接拒（`not-here.txt`）。

### 对外的样子

访问类别 `read`。不报要碰的路径：读的是会话自己的日志，不经过文件工具的边界，哪一级都能用，只读时也能用。

例子（说明和参数的原文施工时定，量 token、进登记簿，受工具面的预算管，`10-自带软件.md` 第九节）：

```json
{
  "description": "Search or read back earlier parts of this conversation, including what compaction moved out of context. Entries are numbered like the checkpoint says.",
  "parameters": {"type":"object","properties":{"query":{"type":"string","description":"Without it, entries are listed in order."},"from":{"type":"integer"},"to":{"type":"integer"},"since":{"type":"string","description":"Like 2026-09-29 14:00."},"until":{"type":"string"},"by":{"type":"string","enum":["user","assistant","tool"]},"limit":{"type":"integer","description":"Default 20."},"session":{"type":"string","description":"Another session's id to read."}}}
}
```

`session` 的原文施工 C-4 时定，待量 token（`cross-session.md`「样子」）。

| 参数 | 必填 | 怎么认 |
|---|---|---|
| `query` | 否 | 要找的词，空格隔开。有它是「找」，没有是「读」 |
| `from`、`to` | 否 | 序号的范围，两头都算。没给的是从头、到尾 |
| `since`、`until` | 否 | 时刻的范围，两头都算，照这个会话的时区：`2026-09-29 14:00`。只写日期的，`since` 是那一天的 0 点，`until` 是那一天的 24 点 |
| `by` | 否 | 谁说的：`user` 人说的话（人切权限级别也算，施工 2-7 补），`assistant` 她的回复，`tool` 工具结果 |
| `limit` | 否 | 这一页最多几条，默认 20 |
| `session` | 否 | 另一个会话的编号，读那个会话的日志，不是这次调用自己的（施工 C-4，`cross-session.md` 第二条）。写了自己的编号，照没写；找不到、对得上不止一个、这个会话不能读别的会话（没有列会话的端口）各拒一句 |

- 参数照两路检索定下来（2026-09-29 项目主人定）：M6 只有关键词一路；以后接上向量一路，`query` 还是它，只是排名变了（`17-记忆.md` 第四节）。混合召回以关键词匹配为主、向量为辅（2026-09-29 项目主人定）；向量那一路怎么做、开关放哪，做记忆、知识库时再定。
- 别的参数不认，也不报错。

**哪些算一条**：序号就是日志的序号，和检查点里「被替代的是第 1 到 N 条」说的是同一个数。

| 事件 | 算不算 | `by` |
|---|---|---|
| `message.user` | 算。`by` 是 `harness` 的（别的 harness 发来的话，施工 7-10），「谁」那一格照 `history/agent.txt` 写成 `agent "<名字>"`，名字照模板的规矩转义，和请求里那块标签是同一个名字（`kernel/request.md`「别的 harness 发来的话」）；筛的时候照样算 `user`。`by` 是别的会话的（既不是父会话、也不是这个会话派的子代理，照 `History::whole()` 记着的认，施工 C-2），「谁」那一格照 `history/session.txt` 写成 `session <短编号>`，和请求里那块标签是同一个编号（`kernel/request.md`「别的会话发来的话」）；筛的时候照样算 `user`。父会话的交代、留言，子代理的留言照旧写 `user` | `user`。场所会话里人说的话（带 `venue` 的，施工 O-42，通讯平台的会话 2026-10-21 实测查出：她查「刚才谁推荐了 bitwarden」只看得到 `user`）：「谁」写发的人，同群里那一行（`chat.md`）：名字，没有的写平台身份；这一条 `show_ids` 又有名字的带 `id=`；对应表里有的标 `owner`、桥报的管理员标 `manager`；名字、平台身份照模板的规矩转义成一行。筛的时候照样算 `user` |
| `message.assistant` | 算：正文和工具调用；思考不给 | `assistant` |
| `tool.result` | 算 | `tool` |
| `context.compacted` | 算：以前的摘要，以前压缩掉的也找得到。清空的摘要是空的，一个字都没有，不算（施工 6-8 补）；清空以前的照样找得到 | `assistant` |
| 带 `permission` 的 `session.policy_changed`：人切了权限级别（施工 2-7 补） | 算。「谁」那一格写 `user`，原文照 `history/permission.txt` 写切成了哪一级（`Changed the permission level to <级别>`，级别的写法和事实里的一样：只读开着是 `read_only`，不认识的级别是 `read_only`，`kernel/request.md` 的 `effective_level`）。撤掉的回合里切的也算：撤销不改现在的权限（`kernel/session.md`「切权限级别」第 7 条，施工 2-7 补照内核的算法核对过：载入时照整份日志算，活着时撤销不动它）。只换了策略快照、没带 `permission` 的不算 | `user` |
| 撤掉的回合里的（里面的压缩也是，施工 6-9）、撤回的消息 | 不算：撤了就跟没说过一样。人切权限级别的除外（上一行） | |
| 她自己翻记录的那几步：`history` 的调用、结果 | 不算（施工 6-4）：找的时候会找到自己这一次调用（参数里就有要找的词），翻出来的旧结果又和原文重复。回复里别的正文、别的工具调用照算 | |
| 事实注入、`model.called`、回合和会话的事件（上面切权限的除外） | 不算 | |

### 怎么走

1. 读参数，读不懂的：参数不对。时刻写法不对：时刻写得不对，带上正确的写法。
2. 认 `session`（施工 C-4，`cross-session.md` 第二条）：没写的读这次调用自己的日志。写了的，先照 `find_session` 在这个会话看得到的主会话（含她自己）里对：认成她自己的，照没写；找不到（`no-session.txt`）、对得上不止一个（`ambiguous.txt`）：各一句，出错，一条日志都不读。没有列会话的端口的（子会话、场所会话）：写了 `session` 直接拒（`not-here.txt`），不去找。认出来的，经会话表只读地开那个会话的日志（`ReadLog`），不载入它；在跑的也读得到。
3. 从头到尾一块块读这份日志，照撤销、恢复、撤回算出哪些不算：交给内核的 `History::whole()`，和有效历史同一套规矩，只是压缩替代掉的留着，`context.compacted` 自己也算一条。人切权限级别的那几条不经它，照读来的原样挑出来，和别的照序号排在一起（施工 2-7 补）。读不了的：`Could not read the log: <原因>`，算出错——列会话、开日志失败的也照这一句（施工 C-4）。
   边读边算、边挑边扔（施工 V-45，`collect.rs`）：事件照先后交给 `miyu_store::sweep`（同判官、问话列表），有效历史里谁都撤不到了的那一截定下来，就挑出算一条、筛得进的，交给这一页，事件放掉；有效历史只留还可能被撤到的最后一截。「读」只留从头起这一页可能放得下的几条（`limit` 条，或者不算「谁」那一格的字数已经超过一页），满了以后只看还有没有下一条；「找」每一条照样比，命中的只留最新的、这一页可能放得下的几条和摘出来的一段，一共命中几条数着。交回的字和整份算、整份挑的一个字节都不差：
   - 她自己翻记录的调用编号照定下来的回复记：调用编号带着回复的序号（`kernel/ids.md`），回复总在它的结果前面定下来；对不上这条规矩的日志（回复里的编号不是它自己的序号、结果的编号不在它前面，账本过不了）整份读；
   - 别的会话（「谁」那一格，施工 C-2）照整份日志记着的派出去的任务认：读到的每一条都记一遍任务（`History::note`，不留事件），这一页的几条读完再认；
   - 撤销、撤回比放掉的还早的，照骨架算的下界再读一遍（读到头一遍读到的那一条）；骨架认不得的整份读，同以前。
   读到的照旧整份自检，只有一处：段名是 `000000000000.jsonl` 的段（序号从 1 数，内核写不出这个名字）不读、不查（同 `store.md` 第 7 条 `read_range` 从第一条读起）。
   每一行只解要的种类（施工 V-49，`collect.rs` 的 `ONLY`；2026-11-05 项目主人批，同判官的口径，`store.md` 第 7 条 `read_range_only`）：`message.assistant`、`tool.result`（算一条、写原文，认她自己翻记录的调用，工具结果派出去的任务认别的会话）、`session.created`（父会话，认别的会话）、`session.policy_changed`（人切权限级别）全解；人话、以前的摘要、撤销、恢复、撤回、回合的开头结尾、回报这些有效历史照种类认的本来就全解（`kernel/events.md` 的 `Event::from_line_only`）；`model.called` 只解撤销看的几格；别的种类（注入的事实、会话的标题、命令、审批……）不解正文，读成不认识的种类、照先后留在有效历史里。交回的字一个字节没变；只有一处不一样：不要的种类的正文合 JSON、只是不合那一种的写法的（外人改过的日志才有），以前报读不了，现在照读、交回的同那一行没坏时；外壳坏了、不是合法 JSON、要的种类坏了的照报，报的一字不差。一条算不算、「谁」那一格、认别的会话多看了别的种类，`ONLY` 要跟着加；有效历史多认了种类改内核那边。
4. 照 `from`、`to`、`since`、`until`、`by` 筛。
5. **找**（有 `query`）：
   1. 每个词都出现的算命中，不分大小写，照原样比，中文不分词。
   2. 新的在前。一条一行：`#<序号> <时刻> <谁>: <摘出来的一段>`（`<谁>` 是 `by` 的那三种写法，别的 harness 发来的是 `agent "<名字>"`，别的会话发来的是 `session <短编号>`，场所里的人是发的人，同群里那一行：`小林`、`老王 (id=qq:20018, manager)`），摘第一处命中前后。若最长查询词的最后一次命中在这段之外，而且两个命中各能放进半段，就从两个命中前后各摘一段（施工 LL-6）。查询词等长时取靠前的词。整条摘录最多带出 200 个原文字；连着的空白（换行也算）换成一个空格，截掉的地方写 `…`。比的是「读」时这一条下面的原文。
   3. 还有更早的：末尾接 `({n} of {total} results. Older: to={next}.)`，`next` 是这一页最早那一条的序号减一。
6. **读**（没有 `query`）：
   1. 照先后，从范围的第一条起。每条头一行 `#<序号> <时刻> <谁>`（`<谁>` 同第 5 条），下面是原文：工具调用写成 `→ <工具名> <参数原文>`；图片、文件写占位。
   2. 整页最多 30000 个字，和 `shell` 一样；一条就超过的，截到上限，写明这一条一共多少字。
   3. 还有：末尾接 `(Entries {first}-{last}. Next: from={next}.)`。
7. 什么都没有：`No entries found`，不算出错。
8. 叫停：读下一块日志之前看一眼（施工 V-45 以前是下一段）；认 `session` 时列会话也照它（施工 C-4）。
9. 时刻照这个会话的时区写，到分钟：`2026-09-29 14:03`。场所的消息带了平台给的时刻（`venue.sent`，补拉回来的比记下的早，施工 O-40）照它写、照它筛；先后照旧是序号。`until` 写到分钟的，那一分钟里的都算。读别的会话时也是这个会话自己的时区，和目标会话无关（施工 C-4）。
10. `limit` 不是正整数的：参数不对。`from` 比 `to` 大、范围里一条都没有的：`No entries found`。

**一条的原文**：

- 人说的话、工具结果：正文照原样；图片写 `[image]`，文件写 `[file <名字>]`（`history/image.txt`、`history/file.txt`）。
- 她的回复：正文照原样，每个工具调用一行 `→ <工具名> <参数原文>`；思考不给。
- 以前的摘要：摘要正文。
- 人切了权限级别：`Changed the permission level to <级别>`（施工 2-7 补）。

- M6 不建索引，每次从头读：会话再长，日志也就几十兆，先量；慢了再建。全文索引随记忆、知识库那一套一起做（`07-存储.md` 第七节、`19-知识库.md`）。施工 V-45 量过：从头读、解析还在，内存不再随日志长（第 3 条）；关键词走回合检索库要改找的口径，没做，要项目主人拍板。施工 V-49 每一行只解要的种类（第 3 条），省了 `model.called` 那两成的解析（一页「读」28.7 → 26.5 亿指令）；回复、工具结果照旧全解。
- 日志里的原文是别人写的（工具输出、网页），当数据给她看，和当时她看到的是同一份。

### 样子

找：

```text
#230 2026-09-29 15:10 agent "claude-code": …迁移脚本写好了，按会话分区…
#212 2026-09-29 14:05 user: …数据库那张表改成按会话分区，别再用一张大表…
#87 2026-09-29 11:40 assistant: …按会话分区的话，迁移要…
(3 of 5 results. Older: to=86.)
```

别的会话发来的一条（施工 C-2），「谁」写它的短编号：

```text
#231 2026-09-29 15:12 session 22334455: …迁移写完了，按会话分区…
```

读别的会话（`session` 写它的编号，施工 C-4）：

```text
#88 2026-10-01 14:10 session 22334455: …迁移写完了，按会话分区…
#61 2026-10-01 13:02 user: …先把 CI 修好再说…
```

找不到、对得上不止一个、这个会话不能读别的会话（施工 C-4）：

```text
No session has the id "9f03b21c".
```

```text
"9f03b21c" matches more than one session. Use the full id.
```

```text
This session cannot read other sessions.
```

读：

```text
#211 2026-09-29 14:04 assistant
→ read {"file_path":"src/db.rs"}

#212 2026-09-29 14:05 user
数据库那张表改成按会话分区，别再用一张大表
(Entries 211-212. Next: from=213.)
```

### 给人看的字

| 什么时候 | 中文 | 英文 |
|---|---|---|
| 显示名 | 翻记录 | History |
| 找到了 | 找到 <n> 条 | Found <n> entries |
| 读了 | 读了第 <a>–<b> 条 | Read entries <a>–<b> |
| 什么都没有 | 未找到 | Nothing found |
| 读不了日志 | 读不了记录：<原因> | Could not read the history: <reason> |
| 找不到会话（施工 C-4） | 没有会话 <session> | No session <session> |
| 对得上不止一个（施工 C-4） | <session> 对得上不止一个会话 | <session> matches more than one session |
| 这个会话不能读别的会话（施工 C-4） | 这里不能读取其他会话 | Cannot read other sessions here |

显示名那一格照别的工具：图标 `✱`，参数里挑 `query` 写在后面，没有 `query` 的只写名字。

### 守着它的

施工时照这个写：

| 测试 | 守哪几条 |
|---|---|
| `crates/miyu-basesystem/src/history/tests/same.rs`（施工 V-45，V-49 新的每一行只解要的种类） | 边读边挑和以前整份读、整份挑的（照抄在 `tests/same/old.rs`，两种读法各照现在的规则摘录）逐字节一样：照种子造的会话（`tests/same/script.rs`：撤销、恢复、重做、撤回、压缩、分叉、子会话、别的来路、派子代理、翻记录的调用、人切权限级别、超长的条目、转小写会变长的字），读、找、翻页、范围、时刻、谁说的、一页几条、越界，放法调小的和出厂的，切成几段交的和写成真段文件经存储读的（坏一行的报的错也比）；再读一遍、骨架认不得、调用编号对不上三条退路都走到 |
| `crates/miyu-basesystem/src/history/tests/same/only.rs`（施工 V-49） | 只解要的种类：生成器造的不认识的种类多半换成不要的各种（会话的标题、命令、审批、目标、待办、包的状态、暂停着没发出去的请求……），对照测试照它比；真段文件写坏一行：不要的种类正文合 JSON、不合写法的照读、交回的同没坏时（以前的读法报读不了），外壳坏了、要的种类（含请求撤销看的 `seen`）坏了的交回的一字不差，存储报的错连为什么也一样 |
| `crates/miyu-session/src/store/tests/only.rs`、`crates/miyu-endpoint/src/spawn/tests.rs`（施工 V-49） | 这个会话自己的、读别的会话的只读入口：`read_range_only` 照存储的只解要的种类读，不要的种类坏了的照读、`read_range` 报坏了，要的种类、外壳坏了的两样报的一样 |
| `crates/miyu-basesystem/src/history/tests.rs` | 哪些算一条；撤掉的、撤回的、她自己翻记录的不算；四种筛；找：每个词都要、不分大小写、新的在前、摘录带头尾两处相隔很远的命中（施工 LL-6）、往前翻；读：先后、工具调用的写法、整页上限、一条太长；时刻的写法和时区；参数不对；读不了日志；叫停 |
| `crates/miyu-kernel/src/history/tests.rs` | `History::whole()`：压缩替代掉的留着，摘要也是一条；撤销、恢复、撤回和有效历史一样；撤掉压缩所在的那一轮，摘要跟着不算（施工 6-9） |
| `crates/miyu-store/src/log/tests.rs` | `read_segments`：一段一段交、叫停就不读下去、半行跳过不截 |
| `crates/miyu-session/tests/history.rs` | 真的会话：压缩以后 `history` 找得到压缩以前的话，时刻照会话的时区 |
| `crates/miyu-basesystem/src/history/tests/permission.rs`（施工 2-7 补） | 人切权限级别：找、读都列出，「谁」是 `user`、原文写切成的那一级；筛 `user` 时在里面，筛 `assistant`、`tool` 时不在；撤掉的回合里切的照样列，只读开着写只读，只换了策略快照的不算。样本会话里的 52、63 两条跟着出现在 `tests.rs`、`read.rs` 的清单里 |
| `crates/miyu-basesystem/src/history/tests/harness.rs`（施工 7-10） | 别的 harness 发来的话：找、读的「谁」那一格写名字、名字照规矩转义；筛 `user` 时在里面，筛 `assistant`、`tool` 时不在 |
| `crates/miyu-basesystem/src/history/tests/peers.rs`（施工 C-2） | 别的会话发来的话：找、读的「谁」那一格写 `session <短编号>`，父会话的话照旧是 `user`；筛 `user` 时在里面，筛 `assistant`、`tool` 时不在 |
| `crates/miyu-basesystem/src/history/tests/venue.rs` 的 `a_venue_message_names_who_said_it`（施工 O-42） | 场所会话里人说的话：「谁」写名字、`show_ids` 的带 `id=`、主人和管理员标出来、没名字的写平台身份、名字转义；筛 `user` 时都在 |
| `crates/miyu-basesystem/src/history/tests/other.rs`（施工 C-4） | 读别的会话：`session` 认出来的读的是那个会话的日志，不是这次调用自己的；认成她自己的照没写、不开任何别的日志；找不到、对得上不止一个、没有列会话的端口各拒一句，一条日志都不读；列会话、开日志失败都照「读不了日志」；时刻照这个会话自己的时区，和读的是哪一份日志无关 |
| `crates/miyu-session/tests/history_other.rs`（施工 C-4） | 真的会话 actor：读别的会话磁盘上真实的日志、不载入它、在跑的也读得到；子会话、场所会话（群）写了 `session` 都拒 |
| `crates/miyu-basesystem/tests/human_history.rs` | 每一种结果的说法，两种语言都换得出字，显示名也有；C-4 的三种拒绝也在内 |
| 真模型实测（M6 验收） | 压缩以后问她压缩前的细节，她会用 `history` 取回 |
| 真模型实测（C-7，跨会话验收） | 两个主会话，一个里说过一件事，另一个先 `sessions` 再 `history` 带 `session` 翻得到 |

### 出处

- `10-自带软件.md` 第三节、B10：独立成 `history`，不藏进 `read` 的路径前缀。
- `09-压缩.md` Z1：压缩是换出，不是删除。
- 2026-09-29 项目主人定：M6 先做关键词加筛选（时间、谁说的、序号范围），参数照两路检索定好，向量那一路随记忆做。
- `26-提示词.md` 附录：说明的草稿。

### 还没有的

- 人附的图片带名字（施工 3-9 四补）以后，这里的图片还写 `[image]`，不像文件那样写上名字：要另加一句带名字的，量 token、登记，以后顺手做。
- 向量一路、两路合并排名：随记忆（`17-记忆.md` 第四节）。
- 全文索引：同上。
- 群聊里按人名筛：随通讯平台。
