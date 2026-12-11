## 施工单 KB-1：知识库不卡

状态：做完待合（2026-12-11 写、施工、自己验收）。起因：有用户从旧版迁移了 11542 篇文档到知识库，之后 Miyu「卡住了」，原因没说。外部 PR #90（K-11，列库不等补）修了列库这一处，core1 审出五处问题；这一步复现、接手 #90、修掉五处，再让搜也不等补。分支 `step/KB-1-知识库不卡`，从 `pr90` 开，原作者的两个提交保留。

### 复现

**数据**：一个库 `legacy`（同迁移工具 `miyu-migrate` 的做法：旧版的文档全部拷进 `root/kb/legacy/`，紧跟着调一次 `kb.list` 数篇数），180 个子目录、三成再分一层，11542 篇：Markdown 7875、纯文本 2293（其中约 1% 是 GBK 编码）、PDF 568（每篇 1 到 300 页，中位 8 页，字抽得出来）、Word 331、网页 255、图片和表格 220。大小照对数正态，文字的文档中位 3 KiB 上下，6 篇超过 4 MiB，合计 234 MiB。认得的 10991 篇，最后进了索引 10971 篇（不是 UTF-8 的、太大的跳过），79802 块上下。Word、图片、表格不是文档，不列、不建索引。造数据的脚本固定种子。

**怎么量**：debug 版核心，沙箱数据根（`MIYU_HOME`、`HOME` 都在 `~/.cache/kb1-sandbox` 下，断开桌面的 DBus），每一项一个全新的数据根：先空着起一次核心建好骨架，停了，拷进这 11542 篇（时刻是拷的那一刻，同迁移），再起核心（放在自己的 systemd scope 里，峰值内存读这个 scope 的 `memory.peak`，含抽 PDF 的小程序）。协议照 `docs/zh/reference/connection.md` 走本机套接字和令牌，同一条连接上发请求，量回应到达的时刻。会话那一项用本机回环上的假模型（`bench/rivals/toolfake.py`，OpenAI 兼容），第一次回答调 `kb_search`，量它写完到带着结果的下一次请求读全之间多久，就是这一轮卡在工具上的时间。三个程序：`main`（#90 的基点 5edee4092）、`#90`（39c14d055）、`KB-1`（本分支）。

| 项 | main | #90 | KB-1 |
|---|---|---|---|
| a. 第一次 `kb.list` 回包 | 243 秒（补完整个库才回） | 69 毫秒（`documents: 0`、`indexing: true`） | 68 毫秒（同 #90） |
| a. 同一条连接上 50 毫秒后发的 `human.get` | 243 秒 | 30 毫秒 | 30 毫秒 |
| a'. 列完库紧跟着 `kb.search` | 0.5 秒（列库时已补完） | 227 秒（等后台那一趟补完） | 0.26 秒（等后台 250 毫秒没等到，照已建好的部分搜，`partial: true`、10 块） |
| b. 第一次 `kb.search` | 232 秒 | 231 秒 | 64 毫秒（`partial: true`，还没建好，0 块） |
| b. 同一条连接上 50 毫秒后发的 `human.get` | 232 秒 | 231 秒 | 27 毫秒 |
| c. 会话里 AI 调 `kb_search`，这一轮卡在工具上 | 250 秒 | 228 秒 | 79 毫秒（她看到「Nothing found.」和索引还在建那一句） |
| d. 第一次建完索引总共 | 243 秒 | 225 秒（后台） | 242 秒（后台） |
| d. 核心峰值内存（含抽字的小程序） | 635 MiB | 676 MiB | 680 MiB |
| 建完以后列库、搜（热的） | 列库 0.18 秒、搜 0.51 秒 | 列库 0.24 秒、搜 0.49 秒 | 列库 0.25 秒、搜 0.53 秒 |
| e. 语义向量 | 默认不补 | 默认不补 | 默认不补 |

说明：

1. 数字是 debug 版、这台机器（同时还有别的会话在编译、跑测试；main 的 a、d 那一次中途撞上自己的一次 `cargo check` 一分钟上下）上量的一次，看倍率不看绝对值；release 版建索引大约快几倍，但「一个请求卡住整条连接几分钟」的形状一样。
2. 建索引总时间三个程序一样（同一套补法），差别只在谁等它：main 的列库、搜、会话里的工具都在请求里等（列库那一次补完了，紧跟着的搜就快）；#90 只有列库不等，搜、工具照旧等，列完库紧跟着搜还要等后台那一趟补完（同一把补的锁）；KB-1 三处都不等。
3. 前一轮造的 PDF 字抽不出来（全是 `no_text`），main 建完一遍 92 秒；这一轮 PDF 的字都抽得出来，main 建完一遍要 243 秒：568 篇 PDF 一篇拉起一次 `miyu-extract`，占了一半以上。
4. e：语义向量要装内置语义模型那个包（`embed`），出厂不装（日志 `embedder unavailable reason="no embed package"`），默认不补，没量。装了的会在搜过以后在后台给这 8 万块挨个算向量，不挡请求，但会占一阵 CPU。

**卡住的原因**（按分量排）：

1. **迁移工具拷完紧跟着调 `kb.list`，核心在这一个请求里给整个库补索引**：main 上这一个请求 243 秒（补完整个库才回），迁移工具一直等着它（`miyu-migrate` 的连接没有超时）。网页、终端这时再连上来，各自的第一个 `kb.list`、`kb.search` 又在同一把补的锁上排队。
2. **端点一条连接上的请求一条一条办**：网页整页只有一条 WebSocket，列库、搜这一个慢请求把它压住，别的操作（`human.get` 这样几毫秒的）全部跟着等，界面看起来整个卡死。
3. **搜、AI 在对话里查知识库也同步补**：#90 只修了列库；AI 第一次 `kb_search` 这一轮卡 228 秒，人看到的是「她不说话了」。
4. 不是原因的：内存峰值 635 MiB 上下，没涨到压垮机器；向量默认不补；扫目录比指纹（不重建）11542 篇一次一两百毫秒，不是瓶颈。

### 定了的

1. **接手 #90 的五处**（commit 1）：
   1. `knowledge.rs` 610 行过了 500 行上限：后台补的部分拆进 `knowledge/background.rs`，搜拆进 `knowledge/search.rs`，`knowledge.rs` 回到 400 行。
   2. 「代」是死逻辑（`schedule` 永远 `or_insert(0)`）：队列改成 `BTreeSet`，正在补的也在里面、补完才拿掉；注释照实写：补的那一刻文件又变了的这一趟补不到，下一次列库扫得出来再排。
   3. 竞态：活计看空队列、锁还没放的那一刻排进来的没人补。活计在不在跑（`worker`）和队列放进同一把锁，起不起、退不退和看空一起判；一趟里补过、补完以后又排进来的，等这一轮别的库补过再补；panic 了也放下 `worker`。端点没有要补的不起活计。
   4. 日志：后台补不了的原来记 `format!("{id}: {error}")`，带库名、带路径。改成 `run_running` 交回原因码（`unavailable`、`db`、`io`、`unknown_base`、`other`），端点、会话都记 `WARN knowledge background catch-up failed reason=…`。
   5. 同步那一路补完以后照排队标记报在建：`caught` 补完拿出队列，`caught_scanned` 的 `indexing` 写 `false`。
2. **命令行补完再显示**（commit 2）：#90 让命令行建完库紧跟着 `miyu kb` 列出来是 0 篇，门禁 `miyu-cli` 两条红。协议 `kb.list`、`kb.documents`、`kb.search` 加参数 `wait`（布尔，不写 `false`），写 `true` 的走同步那一路；命令行三处都带。命令行一次一条连接，等补不压别人。
3. **搜不等补**（commit 3）：`kb.search` 和她的 `kb_search` 走 `Knowledge::search_pending`：别处在补的等最多 250 毫秒（小库补完、后台收尾就几毫秒；不等的话刚列完库紧跟着搜，小库也会搜个空，`knowledge_package` 的测试就是这么偶发红的），还在补的照现有的索引搜；拿到锁的扫一遍，要补的不超过 16 篇当场补完再搜，多的照现有的索引搜、排后台。没补完的：协议回应多 `partial: true`；`kb_search` 末尾空一行接一句「The index is still being built, so results may be incomplete.」（`software/knowledge/kb_search/partial.txt`，13 token，进了登记簿；不说的话她拿到 `Nothing found.` 会当库里没有），给头看的 `detail` 多 `partial: true`。
4. **照旧同步的**：测评（`kb_eval` 用 `Knowledge::search`，搜之前补齐分数才准）、自动想起（`sections`）、重建、挂载、`wait: true`。

### 不做什么

- 不在这一步改端点「一条连接上的请求一条条办」：方案在最后一节，等项目主人定。
- 不改迁移工具（另一个仓库）：它紧跟着的 `kb.list` 现在立刻回，报告里「索引里有几篇」会是补之前的 0；报告的另一句「第一次列出、搜这个库之前新版会先建索引，篇数多要等一会儿，不是卡住了」（`miyu-migrate` 的 `words.indexing`）也不对了，该改成「新版在后台建索引，建完以前搜到的可能不全」。这两处要 `miyu-migrate` 那边跟着改，等定。
- 不改自动想起：开了 `auto` 的库每轮开头照旧先补。迁移建的库不开 `auto`；人给一个刚拷进几千篇的库开 `auto`，第一轮会等它补完。

### 验收

1. 测试先写、退回修复前全红（证据见「施工结果」第 2 条）：
   - `crates/miyu-store/tests/knowledge_queue.rs`：`a_base_queued_as_the_worker_winds_down_still_gets_caught_up`（问题 3）、`a_sync_catch_up_of_a_queued_base_no_longer_says_indexing`（问题 5）、`a_failed_background_catch_up_names_no_base_and_no_path`（问题 4）。
   - `crates/miyu-endpoint/tests/knowledge_pending.rs` 的 `a_search_on_a_stale_base_answers_from_the_index_and_says_partial`、`crates/miyu-session/tests/knowledge_partial.rs` 的 `her_search_on_a_base_still_being_built_says_so_instead_of_waiting`（搜不等补）。
   - `crates/miyu-store/tests/knowledge_search_pending.rs` 两条（要补的少当场补、多的不等、排着的不重复排、补完再搜就全）。
   - 问题 1 由门禁的行数一项守着（#90 原样红：610 行）；问题 2 是把死逻辑拿掉，行为不变，没有能红的测试，#90 原有的 `knowledge_pending` 七条照旧绿。命令行那一处由 `miyu-cli` 的 `kb::building_a_base_from_the_shell`、`kb::a_base_from_a_package_from_the_shell` 守着（#90 原样红）。
2. 门禁 `cargo xtask check` 全过，结果表见「施工结果」。
3. 实测：上面「复现」的表。

### 施工结果（2026-12-11）

1. **提交**：见交回的说明（三个代码提交加一个文档提交）。
2. **先红**：退回 #90 原样（只放进新测试）跑：
   - `knowledge_queue` 三条全红：收尾时排进来的 `aaa` 一直 `indexing: true`；同步补完的 `notes` 还 `indexing: true`；问题是 `"secret-base-name: mounted folder /tmp/…/private-folder-name: No such file or directory (os error 2)"`。
   - 协议那条：回应里没有 `partial`（`left: Null, right: Bool(true)`），3000 篇当场补完才回、搜到 10 块。
   - 会话那条：搜到 5 块、没有那一句。
3. **门禁**：`cargo xtask check` 在最后一个提交上跑，结果表原文见交给 core1 的说明。
4. **留给以后**：搜不等补的门槛（16 篇、250 毫秒）是估的，没有按真机器调；连接被慢请求压住的通用办法见下一节。

### 待主人定：一条连接被一个慢请求堵住

现状：端点一条连接上的请求一条一条办（协议参考 `connection.md`「先后」第 1 条），只有登记过的少数几种（`model.call`、`memory.dream`、`package.install` 等，`methods/later.rs` 的 `answered_later`）交给这条连接自己的一组后台任务，接着读下一行，回应照 `id` 对上。网页整页一条 WebSocket，所以任何一个没登记的慢请求都会压住整个界面。KB-1 让知识库这几种不慢了，但别的慢请求（读大文件、建大清单）照样会压住。

**方案 A（推荐）：慢的照名单在后台答，名单补全。** 沿用现有机制，把还可能慢的几种加进 `answered_later`：知识库的 `kb.reindex`、`kb.mount`、带 `wait: true` 的 `kb.list`/`kb.documents`/`kb.search`，以及排查一遍现有方法里会碰大量磁盘、网络的（加一个门禁：`connection` 测试里给每个方法量一次，超过 100 毫秒的要么进名单、要么写明为什么不进）。顺序语义和参考文档一字不改：「少数需要等很久的请求在后台回答，不会挡住后面的请求，回应按 `id` 对应」，名单写在参考里。好处：改动小、风险低、头不用改；坏处：名单要人维护，漏了的照样堵。

**方案 B：只读的查询都并发办，命令照旧按顺序。** 方法表里类型是「查询」的（`kb.list`、`human.get`、`config.get`……）一律交后台任务并发办（每条连接限 4 个在跑），「命令」照旧一条条办、并且等它前面还没回的查询都回了再办。参考文档的「先后」第 1 条要改成「查询可能不按发出的先后回应」。好处：不用维护名单，查询再慢也不堵；坏处：头如果靠「先发的先回」（例如先 `config.set` 再 `config.get` 期望读到新值，`set` 是命令所以没问题，但两个查询之间的先后会变），要逐个头核对；「先看到结果，后收到回应」那条对查询照样成立。

**方案 C：超时自动转后台。** 每个请求先在读的那一路办，办了 200 毫秒还没完的转成后台任务，接着读下一行。好处：什么都不用登记；坏处：同一个方法有时按顺序、有时不按顺序回，头没法依赖任何先后，参考文档只能写「可能乱序」，比 B 更难推理；而且要求每个方法的 future 能中途挪走（现在有的方法借着连接的状态，挪不走），改动最大。

推荐 A：现有机制、语义不变、风险最低；等出现第二个「名单漏了」的慢请求再考虑 B。
