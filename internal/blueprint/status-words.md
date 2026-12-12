## 运行状态行的词

### 是什么

运行状态行是她回答时输入框上面那一行：流光的词、点、用时、重试。词由核心合好交给头，终端、网页只照它画，不再各存一份词库（施工 RW-1，2026-12-12 项目主人定：两个头各存一份不合理，必须从核心读同一份）。

- 词全来自**词包**：软件包清单的 `[status_words]`。出厂的词也是一个这样的包 `status-words`（「运行状态行的词」），出厂资源里只有清单，能在软件包页停用。
- 软件包列表每一项的 `provides` 有 `status_words`（带了词的语言），网页照它把只带词的包标成「词包」（2026-12-12 项目主人定的名字，`packages.md`「provides」）。
- 词包后面接人自己加的**自定义词** `ui.status_words`（设置页「通用 → 运行状态行」只有这一项）。
- 所有词包都停用、也没有自定义词时，每一档都是空的：头这时不写词，只画点、用时、重试（同一天项目主人定，网页、终端一样）。
- 换词的**节奏**（一个词至少停多久、安静多久算一阵完、没事件时多久换）和**档**的秒数是核心的资源，词包只给词。

### 在哪

| 代码、资源 | 管什么 |
|---|---|
| `resources/core/status-line.json` | 节奏和档：`dwell_ms`、`idle_ms`（`[最短, 最长]` 毫秒）、`quiet_ms`、`tiers`（各档从这一轮跑了几秒起，从小到大，现在是 0、30、90） |
| `resources/packages/status-words/package.toml` | 出厂词包：只有 `[package]` 和 `[[status_words.tiers]]`，三档各三种语言（原来两个头各自的那一份，去掉了项目主人 2026-12-12 说不合适的一条） |
| `resources/core/status-line-moved.json` | 起来时并进来的旧键：`words`（以前的自定义词）、`only`（以前的「只用自定义词」）、`shipped`（出厂词包的编号） |
| `crates/miyu-config/src/package/status_words.rs` | 清单的 `[status_words]`：读法、上限、问题码 `bad_status_words` |
| `crates/miyu-endpoint/src/settings.rs` | `ui.status_words`（`UiSettings`） |
| `crates/miyu-endpoint/src/status_words.rs` | 节奏的读法（`Rhythm`）、合一份（`of`）、方法 `status.words` |
| `crates/miyu-endpoint/src/status_words/merge.rs` | 合词的规矩（纯的） |
| `crates/miyu-endpoint/src/status_words/push.rs` | 一个连接上一次的词，变了才推 |
| `crates/miyu-endpoint/src/subscriptions/config.rs` | 配置的订阅推 `status.words.changed` |
| `crates/miyu-endpoint/src/status_words/moved.rs` | 起来时并进旧键（`Core::move_status_words`，`miyu-core` 的 `lib.rs` 在监视配置、拉起扩展之前调） |
| `crates/miyu-endpoint/src/config/forget.rs` | `edit_system`：照一段代码改系统配置、走 `config.set` 那一条路写盘（卸包忘掉配置项也用它） |

### 对外的样子

**清单**（`docs/{zh,en}/dev/manifest.md`「`[status_words]`」）：

```toml
[status_words]
zh = ["喵", "蹲守中"]        # 每一档都加
en = ["Purring"]

[[status_words.tiers]]
after = 30                   # 只加到 30 秒那一档
zh = ["还在蹲"]
```

1. 直接写在表里的是每一档都加的，键是语言（`zh`、`en`、`ja`，同清单里给人看的字），值是字的数组。
2. `[[status_words.tiers]]` 一张一档：`after` 必写，不小于 0 的整数秒，同一个包里不重复，最多 16 张；语言同上。
3. 每个词去掉两头空白不能是空的，最多 40 个字（同自定义词）；一串最多 100 个。整张表一个词都没有、这些写错了报 `bad_status_words`；别的格 `unknown_key`；档里少了 `after` 报 `missing_key`。
4. 外观包以外都能写，不参与认种类，只带它的是 `bundle`；外观包写了 `wrong_kind`（同 `[web]`）。从 2026.12.1 起有，用到的包写 `[package] miyu`。

**配置**：`ui.status_words`，文字的列表（`texts [40]`），系统配置，当场生效，`general` 页的 `status_line` 组（「运行状态行」），控件 `list`。

**方法** `status.words {language?}`（`docs/{zh,en}/reference/misc.md`）：人和扩展都能调，照顺序答（读一个小文件和内存里的清单）。`language` 不写照这个连接的语言，写法同 `human.get`（2 到 8 个小写字母，不对的 `bad_params`）。回应：

```json
{"language":"zh","dwell_ms":[12000,20000],"quiet_ms":2000,"idle_ms":[30000,45000],"tiers":[{"after":0,"words":["思考中"]},{"after":30,"words":["抽丝剥茧"]},{"after":90,"words":["深思熟虑"]}]}
```

节奏的资源读不出来的回 `internal`、记一行 `WARN`。

**推送** `status.words.changed`（`docs/{zh,en}/reference/pushes.md`）：`config` 流，`params` 同上面的回应、照这个连接这一刻的语言。

### 怎么走

1. **合起来**（`merge.rs`）：档照节奏的 `tiers`。开着的词包照先后：出厂那一层的在前，别的照编号。一个包先接每一档都加的、再接只加到这一档的；`after` 不是节奏里有的秒数的，加到「这一秒时用的那一档」（`after` 不超过它的最后一档，比第一档还小的算第一档）。最后接自定义词（两头空白去掉、空的不算）。一档里重复的只留第一个。
2. **只挑这一种语言**：词包的词就是那种语言的内容，没写这种语言的包不加词，不退回别的语言。自定义词不分语言。
3. **开着的包**照 `Core::packages_of`：停用、卸掉的不算，出厂的停用了也不算。
4. **推送**（`push.rs`、`subscriptions/config.rs`）：订阅配置时照这一刻算一份记着。推完一条 `config.changed` 以后、收到「哪个包变了」（装卸的 `package_changes`、开关的扩展广播）时，照这一刻的配置和这个连接的语言再算一次，和上一次不一样才推。换了界面语言也是配置变了，照新语言算出来的不一样就推。读得慢漏掉的不补，算的总是这一刻的整份；`resync` 以后头重新 `status.words`。
5. **以前两个头各自的那几项**（`moved.rs`）：项目主人 2026-12-12 定，`web.status_words`、`tui.status_words` 的并集（去重、照先后，接在 `ui.status_words` 已有的后面）并进 `ui.status_words`；以前 `web.status_words_only` 或 `tui.status_words_only` 开着、并完又有词的，停用出厂词包，效果不变（开着却没有词的，以前照旧用出厂词，不停）。走 `config.set` 那一条写盘、推 `config.changed`，改的人记成主人，保留配置文件里的注释和其他键；需要停用出厂词包时，合法的 `*_only` 旧键留到停包真的生效后再删（施工 RW-2），停包失败或进程中途退出后下次启动能续上并收敛，迁移完成后用户重新打开出厂词包的不再被关掉。类型不对的旧值（词列表不是纯字符串数组、开关不是布尔值）不导入、原样留着不删，打一行不含用户内容的 `WARN` 日志。核心每次起来都看一眼，没有旧键（或只剩类型不对的旧键）的一个字节不动；资源读不出来、写不进的记一行，不拦起来。头的清单同时去掉这几项，所以并完以后配置里不再留着不认识的键。

### 守着它的

| 测试 | 守什么 |
|---|---|
| `crates/miyu-config/src/package/status_words/tests.rs` | 两种写法读成什么；外观包以外都能带、只带它的是 `bundle`；每种写错报哪个代码、哪一行、哪一格 |
| `crates/miyu-config/src/package/fields/tests.rs` | 中英作者文档里有 `[status_words]` 一节、写着每一格 |
| `crates/miyu-endpoint/src/status_words/merge/tests.rs` | 先后、去重、只挑这种语言、分档放哪一档、都没有时是空的 |
| `crates/miyu-endpoint/src/status_words/tests.rs` | 出厂的节奏读得懂；出厂词包读得成，档对得上节奏，三种语言每档都有词 |
| `crates/miyu-endpoint/src/status_words/moved/tests.rs` | 并集照先后、合法 `only` 旧键在停包生效后再清、开着「只用」又有词的才停出厂词包、类型不对的旧值原样留着并报出、没有旧键的不动、点号和行内表的写法也认 |
| `crates/miyu-endpoint/tests/status_words.rs` | 真核心：出厂词、自定义词、语言；只带词的包接在后面，停用、卸掉就没了，推的和问的一样；都关了是空的；不相干的配置不推；起来时并进旧键（双头重合保注释、单头、空词不停包、类型不对留原样且日志不含用户内容）、停包失败重启收敛且幂等、迁完重开出厂词包重启保持开启 |

### 出处

- 项目主人 2026-12-12 定（经主会话转达）：词库归核心；包提供词（`[status_words]`）；核心合好交给头、变了推；网页对网页包公开运行状态（网页仓库 `web.md`「运行状态行」）；出厂词库本身做成能停用的出厂词包；去掉「只用自定义词」；都关了只画点和用时。
- 两个头原来的做法：网页 `web.md`「运行状态行」第 1b 条、终端 `tui.md`「运行状态行和排队的消息」第 1b 条（2026-12-10）。

### 施工时照推荐定的

| 定了什么 | 为什么 | 别的选法 |
|---|---|---|
| 节奏和档的秒数放核心的资源，词包只给词 | 节奏是一行怎么动，不是词；几个包各写一份节奏没法合 | 节奏也写在出厂词包里：停用了出厂词包就没了节奏 |
| 分档的词按秒数落到「那一秒用的那一档」 | 包不用知道核心现在分几档，核心改档以后旧包照样有地方放 | 秒数对不上就报错：核心一改档，装着的包都读不成 |
| 不退回别的语言 | 词包的词就是那种语言的内容，英文界面里冒出中文词不对 | 照给人看的字的先后退回 |
| 推送带整份词，照连接的语言 | 头不用再问一次；变没变照它算，没变的不推 | 只推一声，头再问 |
| 推送挂在 `config` 流 | 两个头都已经订着它；词跟着配置和包变，和 `models.changed` 同一个道理 | 新开一条流：头要多订一条 |
| 旧键的名字、出厂词包的编号放资源 | 名单是数据 | 写在代码里 |
