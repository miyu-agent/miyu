## 施工单 RW-1：运行状态行的词归核心，包能带词

状态：做完，等合。

### 目的

回答时输入框上面那一行轮换的词，以前终端、网页各存一份词库、各有一份自定义词（`tui.status_words*`、`web.status_words*`，2026-12-10）。项目主人 2026-12-12 定：两个头必须从核心读同一份。做完以后，词由核心合好交给头；软件包能用清单的 `[status_words]` 带词，出厂词本身就是一个能停用的出厂词包；设置页「通用 → 运行状态行」只有「自定义词」一项；网页给网页包公开运行状态（网页仓库那一半）。

### 蓝图改哪几节

- 新的一页 `status-words.md`：是什么、在哪、对外的样子（清单、配置、方法、推送）、怎么走（合起来、语言、开着的包、推送、并进旧键）、守着它的、施工时照推荐定的。`README.md` 的分页表加一行。
- `config.md`：配置项表加 `ui.status_words`。
- `packages.md`：加「带的词」一节，问题码表加 `bad_status_words`。
- `methods-v1.txt`：加 `status.words`、`status.words.changed`。
- `view.md`「还没有的」那一条注明词库不挂人格。
- 作者文档：`docs/{zh,en}/dev/manifest.md`「`[status_words]`」、`docs/{zh,en}/dev/web-packages.md`「运行状态」（`status.changed` 的形状和例子）、`docs/{zh,en}/reference/misc.md`「`status.words`」、`pushes.md`、`reference/README.md`、`guide/config-keys.md`「运行状态行」。

### 项目主人定的（2026-12-12，经主会话转达）

1. 词库归核心，资源里放，不写死；自定义词是核心的一项配置，两个头都画在通用页的「运行状态行」组。
2. 清单加 `[status_words]`：按语言，分档或每一档都加；只有清单的包也能装。停用、卸掉的不算。
3. 核心合好交头，变了推。
4. 网页给网页包公开运行状态（`ctx.on('status.changed', fn)`），出厂的运行状态行也只用它。
5. 不做示范词包（只做机制，测试用夹具）；出厂词里去掉「Ciallo～(∠・ω< )⌒☆」。
6. 出厂词做成出厂词包，能在软件包页停用；去掉「只用自定义词」，以前打开过的升级时停用出厂词包；都停用、没有自定义词时只画点、用时、重试。
7. 以前的两项并进来：两份自定义词取并集（去重、照先后）。

### 施工时照推荐定的

- 节奏（`dwell_ms`、`quiet_ms`、`idle_ms`）和档的秒数（0、30、90）放核心的资源 `resources/core/status-line.json`，词包只给词；分档的词照秒数落到那一秒用的那一档。理由写在蓝图「施工时照推荐定的」。
- 推送 `status.words.changed` 挂在 `config` 流，带整份词、照连接的语言，变了才推。
- 以前开着「只用自定义词」却一个词都没有的，不停出厂词包：以前那样照旧显示出厂词，停了反而变成空的。
- 旧键的名字、出厂词包的编号放 `resources/core/status-line-moved.json`。
- 词包的词不退回别的语言。

### 补：软件包列表标出词包（2026-12-12）

- 项目主人验收时看到网页把只带词的包标成「技能包」，定名「词包」。
- 核心在 `provides` 里加一种 `status_words`，名字是带了词的语言；网页照它标「词包」。
- 验收：`cargo test -p miyu-endpoint --test all packages_provides`，退回实现报红。

### 不做什么

- 不做示范词包。
- 头那一半（终端去掉自己的词库、从核心取；网页的 `status.changed`）在两个头的仓库里做，头的钉这一步不换。
- 不给词包加开关以外的设置（例如权重、只在某个人格下用）。

### 验收

- `cargo test -p miyu-config --lib -- status_words fields::`：读法、种类、每种写错的代码，作者文档写全了。
- `cargo test -p miyu-endpoint --lib -- status_words`：合词、出厂资源、并进旧键。
- `cargo test -p miyu-endpoint --test all -- status_words`：真核心走一遍（出厂词、自定义词、语言、只带词的包接上、停用卸掉没了、推的和问的一样、都关了是空的、不相干的不推、起来时并进旧键）。
- 退回实现（`of` 不接包、推送不比上一次），对应的测试红。
- `cargo xtask check` 全过。
- 真机：沙箱里起核心、网页、终端，假模型慢回答时两边看到同一份词；装一个只带词的夹具包看到它的词，停用就没了；停用出厂词包、清空自定义词只剩点和用时；旧配置里的 `web.status_words`、`tui.status_words` 起来后并进 `ui.status_words`。

### 风险

- 升级时并旧键会改人的配置文件：只在写着旧键时改，一次写完、走 `config.set` 那一条，注释、排版照留；没有旧键的不动。
- 扩展状态的广播很频繁，每一下都会重算一次词：要读的只有一个小文件和内存里的清单，没变的不推。
- 词包写的 `[package] miyu` 写的是下一版的号（2026.12.1），发版号变了要跟着改作者文档。
