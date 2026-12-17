## 施工单 BL-1：历史里的附件数据没了，会话照样能用

状态：做完，等验收（分支 `step/BL-1-missing-blob`）。2026-12-17 主会话派，做法是主会话定的。

### 目的

会话历史里的一条消息引用着一个 blob（人附的图、文件，工具结果里的图、文件）。这个 blob 后来没了（断电后只剩引用、人手动删了数据根里的文件），发请求时驱动报 `EncodeError::MissingBlob`，路由把它写成「编码要用的 blob … 取不出来」、分类「其他」、什么都不发。历史只追加，这个会话以后每一次请求都同样失败，只能撤销或者压缩越过那一条。

改成：发请求时 blob 在存处里**没有**的，请求里那个图、文件的位置换成一句话，照常发出去，回合不失败。blob **有、却读不了**（权限、I/O 错误、内容和名字对不上）的照旧报错、不发：可能只是一时的，悄悄瞒着模型不对。

### 照的图纸

- `internal/blueprint/session/actor.md`「8. 经路由请求」第 5 款第 1、2 点，新加第 8 款，运行日志那张表；
- `internal/blueprint/http.md`「发一次」第 2、3 条；`internal/blueprint/store.md` 第 9 条第 4 款（用的一方照缺了办），`Blobs::exists`；
- `internal/blueprint/drivers/openai-chat.md` 第 9 条、「给模型看的几句」那张表和下面一段；`anthropic.md`、`openai-responses.md` 的出错表跟着 openai-chat；
- `internal/blueprint/models.md`「怎么走」第十二条第 6 条那张表（`model_failed`）、第十三条第 7 条（替它看图）；
- `internal/blueprint/policy.md`「`CoreTexts`」的 `drivers` 一行；
- `internal/designs/05-内核接口.md` 第七节「编码要的 blob 取不出来」；
- 设计 26 第十节登记簿两行，`cargo xtask prompts` 重生成 `internal/blueprint/prompts.md`。

### 做法（技术细节，施工时定）

1. **在哪换**：不在三个驱动里各改一遍，在路由发请求的公共一步换（`crates/miyu-session/src/route/exchange/gone.rs`，`exchange.rs` 里大图换成缩好的那一步之后、照驱动的清单取 blob 之前）。请求里那一块图、文件换成一块字，驱动照字编。这样：
   - 三个内置驱动、扩展提供的驱动、主请求、摘要和起标题这类辅助请求都经这一步，一样换；
   - 主请求留着编好的历史（施工 V-42 的 `Memo`）逐条比原样的消息：换过的消息和没换的不一样，自然重编；blob 一直没有，换出来的字节每次一样；blob 又回来了，消息又变回原样，照原图编。不用给 `Memo` 另记一套「没了」；
   - 位置就是原来那一块的位置：user 消息里照字接上，工具结果里就地换（同看不了图的占位，openai-chat 不再挪到后面那条 user）。
   - 换的那一段纯逻辑在驱动 crate（`crates/miyu-drivers/src/missing.rs`：`referenced` 列出请求里 user、tool 消息引用的图片、文件的 blob；`replace_missing` 照「没了」的那一组换），路由只管查存处、记日志。
2. **怎么分「没有」和「读不了」**：存处本来就分（`BlobError::Missing`、`Corrupt`、`Io`），可现成的 `Blobs::check` 要整份算一遍哈希。另加 `Blobs::exists`：只看那个文件在不在（`metadata`），不在的是 `Ok(false)`，别的出错交 `Err`。路由在阻塞线程里对请求引用的每一个 blob 问一次：`Ok(false)` 的算没了，换；`Ok(true)` 和 `Err` 的不换，照旧去取，取不出来的照旧由编码报「取不出来」。看不了图的模型请求里的图也问：它原来不取 blob，没了的现在也写「数据没了」那一句，不写「这个模型看不了图」。请求里一个图、文件都没有的（多数请求）不问、不跳阻塞线程。
3. **两句话**：`resources/core/drivers/image-missing.txt`、`file-missing.txt`。文件那一句带名字（文件块一定有名字），图片的不带：图片块不一定有名字，带名字要另一份模板，少登记一份。路径不写：数据没了，照路径读到的也不一定是那一份。
4. **以前造的会话**（2026-12-17 主会话定）：两句随策略快照（`core.drivers.blob_missing`），新会话照快照冻住。以前造的快照里没有，退回资源目录里现在的那两句：`miyu-session` 的 `snapshot::driver_texts` 在造会话、载入、换快照时照快照造驱动的占位，快照里没有的补上资源目录里读的（阻塞线程里，一次开会话读一次，不是每次请求；`DriverTexts::or_missing`、`ResourceRoot::blob_missing`）。这是「以前造的快照里没有，读成没有」的例外（2026-12-17 主会话定）：不换的话那种请求每次都失败，没有能断的缓存；代价是以后改了那两份文件，这种老会话那个位置的字节跟着变。最容易丢 blob 的正是老会话，只管新会话等于没修。资源目录里那两份读不了、写坏了的不补，照旧报错，一个进程只记一行 `WARN blob missing texts not read`。驱动编码不用这两句，补上以后别的字节不变（留着的编好的历史照占位比一次、重编一次）。一次性入口（`model.call`、替它看图）用的是空的占位，不补：照旧报错。
5. **替它看图**：转述那一次走一次性入口，图没了照旧出错、什么都不发，内核照「没成」走（这一轮那张图写占位，下一轮再试）；主请求里那张图的位置换成「数据没了」那一句，不是「看不了图」。不让转述的请求带着那一句发出去：看图的模型会把「图没了」当转述，记进 `image.described`，以后一直用。
6. **运行日志**：每次换了的请求记一行 `WARN missing blob replaced`，`blob` 是换掉的第一个（照哈希排），`count` 是一共几个。不带内容。事件日志不变。

### 两句话

```text
An image was attached here, but its data is no longer available.
```

```text
A file was attached here ({name}), but its data is no longer available.
```

照 `image-omitted.txt`、`file-omitted.txt` 的写法：前半句一样，后半句只写事实。o200k 本机数 14、17（带行尾换行；文件名按 `报告.pdf`）。

### 不做什么

- 找回、重新取 blob；blob 回收；告诉头任何新东西；读不了的那一种怎么办（照旧报错）。
- assistant 消息里的图、文件：驱动本来就不发，不管。

### 验收

1. `crates/miyu-drivers/tests/missing.rs`：三个驱动（openai-chat 看得了图和看不了图两套、anthropic、openai-responses）照同一份请求编，人附的图、文件、工具结果里的图各没一个：那一句在原来那一块的位置，其余的字节和把那一块直接写成同一句字编出来的一样；快照里没有这两句的不换；`referenced` 只列 user、tool 里的。
2. `crates/miyu-session/src/route/exchange/tests.rs` 的 `a_blob_that_cannot_be_read_is_reported_and_nothing_is_sent` 改成只管读不了：坏了的、（Unix 上）没有读权限的照旧报「取不出来」、一个字节都不发；新加 `a_missing_blob_is_replaced_and_the_request_goes_out`：没了的图、文件照常发出去，带那一句。
3. `crates/miyu-session/tests/missing_blob.rs`（替换 `tests/http.rs` 的 `a_missing_blob_fails_without_sending`）：会话发过一张图，删掉它的 blob，下一轮照常发出去、带那一句、回合成了，再下一轮那条消息字节一样，每一次请求都成了。运行日志另在 `tests/missing_blob_log.rs`（装日志订阅者，自己一个程序）：一行 `WARN missing blob replaced blob=<哈希> count=1`，带会话编号，不带人说的话。
4. `crates/miyu-session/tests/missing_blob_old.rs`：资源目录拷一份；`an_old_session_falls_back_to_the_sentence_in_the_resources`：快照里拿掉那两句（照 `audit_old_snapshot.rs` 的办法改快照、改日志里的哈希），资源目录里那一句改成另一句，删掉图的 blob，载入以后两轮都照改过的那一句、那条消息字节一样、每次请求都成了；`a_session_with_the_sentences_keeps_its_own`：快照里有的照快照的，资源目录改了不跟着变。前一条在第一次提交（没有退回）的代码上红：后两轮什么都没发（`missing_blob_old.rs:137`）；后一条本来就绿。
5. `crates/miyu-session/tests/route_vision.rs` 的 `a_missing_picture_is_not_described_and_the_request_says_so`：看不了图、配了 `models.vision`，图从没存过：看图的服务器什么都没收到，主请求那张图的位置是「数据没了」那一句，回合成了。
6. 改前红：路由那一步（`gone::replaced`）临时一律原样交回、等于没改，跑第 2、3、5 条：`a_missing_blob_is_replaced_and_the_request_goes_out`（交回「取不出来」，`tests.rs:164`）、`missing_blob`（后两轮什么都没发，`missing_blob.rs:75`）、`missing_blob_log`（没有那一行）、`a_missing_picture_is_not_described_and_the_request_says_so`（主请求写的是「看不了图」，`route_vision.rs:198`）四条都红，改写过的 `a_blob_that_cannot_be_read_is_reported_and_nothing_is_sent` 照旧绿（读不了的本来就报错）；放回去以后全绿。第 1 条测的是新加的 `replace_missing`、`referenced`，没改的代码里没有这两个函数，编不过；其中「换以前编码报缺」那几句断言在新代码上照样查着旧行为。
7. 门禁、三平台 CI。

### 风险

- 发请求前多一次查文件：请求里有图、文件的才查，一个一次 `metadata`。
- 看不了图的模型原来遇到没了的图照样写「看不了图」、请求成功；现在写「数据没了」，字节变一次。
- 以前造的会话退回资源目录里的那两句：以后改了 `image-missing.txt`、`file-missing.txt`，这种会话里换出来的字节跟着变，缓存从那个位置起断一次。
- 以前造的会话的人格、预设改了以后不再换快照：新拼的快照多了这两句，`swappable` 照「程序升级过」不换（每加一份占位都这样，和别的几句一样）。
