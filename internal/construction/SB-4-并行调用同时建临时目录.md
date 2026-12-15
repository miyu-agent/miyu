## 施工单 SB-4：并行调用同时建临时目录

状态：做了（2026-12-16），等合。只有技术细节，按推荐定。

### 现象

开着沙盒的会话里，模型一次回复并行调了两个工具（`memory_search` 和 `history`），第二个的结果是内部错误，核心日志写 `sandbox not set up`、`File exists (os error 17)`。只在某个工作目录的 `.tmp` 第一次建的那一刻撞上。

### 根因

`sandbox/confined.rs` 的 `fresh_dir`（施工 AU-001）先看 `.tmp` 在不在，不在再建。同一批并行的调用各自在阻塞线程里走到这里，`.tmp` 还没建时都看到没有、都去建，后建的拿到 `AlreadyExists`，`tools/sandboxed.rs` 的 `confine` 照沙盒没建成报错。`.tmp` 被命令换成链接、文件时同理：几个调用一齐去删，后删的拿到 `NotFound`，或者删到了别人刚建好的真目录上（`IsADirectory`）。

### 改了什么

1. `fresh_dir`：建的时候撞上 `AlreadyExists`，再看一眼，本身是真目录（不是链接）就算建成；删的时候没删成，可它已经不在了、或者已经是真目录了，算删成。撞上的是链接、文件照原错误报，不顺着链接走，AU-001 的防护不变。
2. 删链接退到删目录的那一步只留给 Windows：别的平台上它会把并行调用刚建好的真目录删掉。
3. 蓝图 `session/tools.md` 第 82 行 AU-001 那一句补上并行的规矩。

### 验收

1. `sandbox/confined/tests.rs` 新两条：16 个线程用 `Barrier` 一齐对同一个路径调 `fresh_dir`，200 轮、每轮换新路径，断言每个都成、最后是真目录；一条从没有开始，一条（只在 Unix 上）从链接开始。
2. 先红：修前两条第 0 轮就红（`AlreadyExists`）；只修建的那一半时链接那条红在 `NotFound`；删目录的退路留着时红在 `IsADirectory`。
3. AU-001 原有两条（`.tmp` 是链接、是文件）照旧过。
4. `cargo xtask check` 全过。
