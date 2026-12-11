## 施工单 CB-1：慢请求不压连接

状态：做完待合（2026-12-11 写、施工、自己验收）。起因：KB-1 末节「待主人定：一条连接被一个慢请求堵住」，项目主人选了方案 A（慢的照名单在后台答，名单补全）。分支 `step/CB-1-慢请求不压连接`，从 main 开。

### 目的

端点一条连接上的请求照顺序答，网页整页只有一条 WebSocket，一个没登记的慢请求压住整个界面。这一步把可能慢的方法补进在后台答的名单，再加一道门禁：代码里分发的每个方法都要有归属，要么在后台答，要么登记成照顺序答、写明为什么不会压住连接；新方法两边都没写的，门禁报红。

### 蓝图改哪几节

- `protocol.md`「在哪」加 `methods/later.rs`、`methods/pace.toml` 一行；「一个连接」第 1 条补上新进名单的方法和登记表、门禁；`kb.*` 一节写明哪几种在后台答；测试表加一行。
- 协议参考 `docs/{zh,en}/reference/connection.md`「先后」第 1 条：语义那一句一字不改，只把名单补全（原来就漏了 `package.call`、`bus.call`、装卸软件包的几种，一起补上）。

### 定了的

1. **补进名单的**（`crates/miyu-endpoint/src/methods/later.rs` 的 `answered_later`；只在后台答的方法从 `methods.rs` 的分发里拿掉，搬到 `call_later`，同 `model.call`）：
   - 知识库：`kb.reindex`、`kb.mount`（当场补完整个库）、`kb.delete`（要等这个库后台那一趟补完：同一把补的锁）、`kb.read`（PDF、网页要拉起抽字的小程序）一律在后台答；`kb.list`、`kb.documents`、`kb.search` 只有参数 `wait` 是 `true` 的在后台答，不带的不等补，照顺序答。照参数分沿用 `fs.find`、`job.output` 的写法：`answered_later` 本来就拿到整条请求。
   - 连网的：`model.list`、`provider.detect`、`provider.catalog`（模型目录头一回最多等 20 秒，`model.list` 带 `refresh` 的挨家拉模型列表）、`provider.test`（真发一句）、`session.quota`（最多等 10 秒；蓝图原来就写着「在后台答」，代码没跟上）、`session.recap`（叫一次模型）、`model.embed`（每条最多等 30 秒）、`driver.check`（重启那个扩展）、`usage.query`、`usage.convert`（先补没记进去的日志，缺的汇率最多等 2 秒）、`mcp.login`、`mcp.login_finish`（找授权服务器、动态注册、换令牌）。
   - 软件源和大量磁盘：`package.info`、`package.search`、`package.sync`、`package.upgrades`（索引超过 24 小时要先拿）、`package.check`（一个个比哈希）、`package.clean`（和装包同一把锁，装着包的时候要等）；`session.export`、`session.import`（整个会话连后代的日志和附件）。
   - 都不是 `outlives_connection`：连接断了跟着停，同 `model.call`。
2. **门禁**：登记表 `crates/miyu-endpoint/src/methods/pace.toml`，`[[quick]]` 一组一个 `why`、一串 `methods`。`xtask/src/pace.rs` 照协议参考那一套找代码里分发的方法（同 `rights.rs`），每个都要在 `later.rs` 里（测试以外样子是方法名的字面量）或者登记表的某一组里；两边都没有、登记了两遍、两边都写、登记了代码里没有的、一组没写 `why` 的都报，算在「文档」一项里。没照 KB-1 末节写的「给每个方法量一次耗时」：一百七十个方法各要造合适的数据才量得出真实的慢，量不准的数比写明的理由更误导；改成每组写明为什么快，没把握的单列一组。
3. **没把握、照旧照顺序答的**（登记表最后一组「待定」，`why` 写明了为什么可能慢）：开、关、重启扩展和 MCP 服务（`extension.*` 除 `status`、`package.enable`、`package.disable`、`package.restart`、`mcp.restart`、`mcp.set`、`mcp.remove`、`mcp.logout`，要等进程退出再起，一两秒）、`package.page`（头一回起本机服务）、`blob.put`（读一个本机文件，没有大小上限）、`memory.import`（一批没有条数上限）。开关之后头多半紧跟着读状态，在后台答会让读到的先于改完的，要先核对各个头再定。

### 不做什么

- 不改「一条连接上照顺序答」本身（方案 B、C），不改协议参考的语义那一句。
- 不改头：在后台答的回应照 `id` 对上，头本来就这样收。
- 待定那一组不动。

### 验收

1. 先红后绿：`crates/miyu-endpoint/tests/slow_first.rs` 两条，同一条连接上先发带 `wait: true` 的 `kb.list`、`kb.reindex`（1500 篇没建过索引的库），紧跟着发 `secret.list`，断言 `secret.list` 先回、慢的补完再回（篇数 1500、不在建）。修之前两条都红（`left: ["slow", "quick"]`），修之后绿，一条 0.4 秒上下。
2. `src/methods/later/tests.rs` 的 `slow_knowledge_and_network_methods_are_answered_in_the_background`：补进去的每个都在后台答、连接断了跟着停；`kb.list`、`kb.documents`、`kb.search` 不带 `wait`、`wait: false` 的照顺序答；`kb.add` 照顺序答。
3. 门禁：`xtask/src/pace/tests.rs` 四条；把 `secret.list` 从登记表里拿掉，「文档」一项报「代码里分发的 secret.list 没有归属」。
4. `cargo xtask check` 全过。

### 风险

- 在后台答的方法和后面照顺序答的请求可能同时在办：补进去的除了 `kb.*` 的管理几种、`session.import`、`package.clean`，都是只读的；`kb.reindex`、`kb.mount`、`kb.delete` 和别的知识库请求本来就由补的锁排着，`package.clean` 和装卸由 `Core::packaging` 排着。头要「先改完再读」的，照旧等回应再发下一条。
- 登记表的理由是人写的，写错了门禁看不出：改一个方法的做法（加了连网、加了等锁）时要回头看它在哪一组。
