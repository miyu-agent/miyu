## 施工单 SH-5：后台命令的输出是二进制时也只给一句话

状态：做完，等验收（分支 `step/SH-5-background-binary`）。2026-12-17 主会话派；回报那一截不带最后一段（下面「要拍板的」第 1 条）是主会话定的。

### 目的

SH-4 让前台命令的二进制输出只交一句 `Binary output, {bytes} bytes, not shown.`，后台的没动：后台命令的输出由 `shell/background.rs` 照 `Decoder` 边读边有损解成字写进 `jobs/<编号>.out`，`jobs output` 一页最多三万个字照原样给，回报（`job.reported`）带最后 2000 个字。`cat 某个二进制文件` 放到后台、或者到时挪到后台的，乱码字和控制字符照样经这两处进上下文。改成这两处都不让乱码字进去：`jobs output` 的一页里二进制的那一截换成 SH-4 那一句，回报里最后一段是二进制的不带。

### 照的图纸

- `internal/blueprint/tools/jobs.md`「怎么走」第 3 条（新加第 5 款）、「在哪」「守着它的」。
- `internal/blueprint/session/tools.md`「后台命令」第 1 条（等它结束的线程写的最后一段）、「守着它的」。
- `internal/blueprint/agents.md` 第八条（回报带最后一段那一款）、`internal/blueprint/kernel/events-bodies.md` 的 `tail` 一行。
- `internal/blueprint/tools/shell.md`「在哪」、「怎么走」第 7、9 条、「守着它的」。
- 设计 26 登记簿 `shell/binary.txt` 一行（用在哪多了 `jobs output`）；`cargo xtask prompts` 重生成 `internal/blueprint/prompts.md`。
- `docs/{zh,en}/guide/tools.md`「执行命令」的「二进制输出」一条。

### 要拍板的（都已定）

1. 回报里怎么说（主会话定，2026-12-17）：最后一段是二进制的不带最后一段，回报照已有的 `Output: {chars} characters, readable with jobs output.` 说，那一句只出现在 `jobs output` 的页里。不改事件格式、不加给模型看的字。没选把那一句塞进 `tail`：组装照 `tail` 的字数写 `Output, the last {shown} of {chars} characters`，塞进去的 `shown` 是那一句自己的长度，说的不是实话。`tail` 没有、`output` 和 `chars` 有，是施工 7-13 以前的日志就有的样子：组装照它写那一句，头不读 `tail`（终端只读 `job`、`reason`、退出码、信号、用时，网页的预览读 `job.output`）。
2. 在哪判（技术细节，按推荐定）：照盘上解好的字判（施工派单里的 (b)），不在读的时候照字节判再另存一份记录（(a)）。(b) 不改落盘、不改 `miyu_tool::Background`，读的两处各自判；同一份字每次判出来一样，读两次同一页结果一样。
3. 规则和 SH-4 是同一条：坏的不少于 32 个、并且占十分之一以上；照字判时「坏字」是 U+FFFD、NUL、除 `\t \n \r \x08 \x0c \x1b` 以外的 C0、`\x7f`；NUL 呈隔一个字节一个的（UTF-16 读成了字节）不算。BOM 照字已经看不出来（`FF FE` 解成了两个 U+FFFD），只认 NUL 的样子。十分之一照「原来大约多少字节」算：U+FFFD 记一个字节，别的字照 UTF-8 的长度；那一句里的 `bytes` 也是这个数（那一截末尾的换行不数：最后一行没有换行的，分页时补了一个）。一截解不开的字节有时只换成一个 U+FFFD，所以这个数只会比原来少一点。
4. 规则放哪：数、控制字符、NUL 的样子挪进 `miyu-tool` 的 `binary` 模块（新），SH-4 照字节判的 `shell/output/binary.rs` 和它的测试留在原处、改用这几样；照字判的 `binary::text` 也在那里。`miyu-session` 和 `miyu-basesystem` 都已经依赖 `miyu-tool`，不新加依赖，`miyu-session` 运行时照旧不依赖 `miyu-basesystem`。
5. 一页里怎么换：一整页判会把夹着二进制的那一页的文本也藏掉（一个日志中间夹着一截二进制，前后的字就读不到了），所以按截：挨着的、带坏字的行接成一截，夹在里面的空行也算进去，一截照上面的规则判，是二进制的整截换成那一句，不是的原样留着。不带坏字的行一个字节不动。分页（从哪行起、停在哪行、一共几行）照换以前的字算，换的只是这一页交出去的字：二进制那一页照旧接 `(Lines {from}-{to} of {total}. Next: offset={next}.)`，她照 `offset` 往下读。

### 改了什么

- `crates/miyu-tool/src/binary.rs`（新）：`FEWEST`、`WINDOW`、`too_many`、`control`、`alternating`、`bad`、`size`、`text`；测试 `binary/tests.rs`。
- `crates/miyu-basesystem/src/shell/output/binary.rs`：改用 `miyu_tool::binary` 的数和判法，判出来不变。
- `crates/miyu-basesystem/src/jobs/page.rs`：`hide` 把一页里二进制的那几截换成一句；`jobs.rs` 多载 `shell/binary.txt`，后台命令（`JobKind::Command`）的页照它换，子代理的回答不看。
- `crates/miyu-session/src/jobs/output.rs`：`stored` 算出的最后一段是二进制的不带。自己退出、被停、到时、重启停下都走这一处。
- 到时挪到后台的：挪过去以前读到的照 SH-4 由 `so_far` 换成那一句，写进输出的是一行文本；挪过去以后读到的照这一步判。一份回报里最后一段要么不带，要么是那一句接后面的文本，不会两样都说。

### 不做什么

- 监视的命令（`watch`）攒成批记 `job.lines` 的那几行：读的是另一路（`jobs/batch.rs`），不读 `jobs/<编号>.out`，这一步不改，照旧是解好的字。
- 不改一页 30000 个字、最后一段 2000 个字、盘上存法；子代理的回报不看。
- 头经协议读的（`job.output`、人用 `!` 跑的 `shell.output`）照旧给原样的字，给人看的不变。

### 验收

1. `crates/miyu-tool/src/binary/tests.rs`：PNG、随便的字节、像 ELF 的、全是 NUL 的、`bytes(range(256))` 有损解以后算二进制；31 个坏字不算、32 个算；带颜色的、带 `\r`、退格、制表符的进度条、中文、emoji、`find -print0`、夹着 latin-1 的、空的、UTF-16 读成字节的不算；大约多少字节 U+FFFD 记一个。
2. `crates/miyu-basesystem/src/jobs/page/tests.rs`：文本一个字节不动；全是 NUL 的、随便的字节换成一句；前后的文本留着、夹着的空行算进那一截；零星几个 U+FFFD、UTF-16 照旧。
3. `crates/miyu-basesystem/tests/jobs_binary.rs`：二进制的一页是一句、读两次一样；文本的一页逐字节不变；前面一百行文本、六万个字节的二进制、后面一百行文本，一页一页照 `Next: offset=` 读下去，第一页开头是前面的文本，最后一页结尾是后面的文本，都没有 U+FFFD。
4. `crates/miyu-session/src/jobs/tests/binary.rs`：二进制的输出自己退出、被停都不带最后一段，字数、blob 照旧；前面夹过二进制、最后一段是文本（带颜色、制表符、`\r`、中文、emoji）的照旧带上、一个字不改。
5. `crates/miyu-session/tests/jobs_binary.rs`（Unix）：真跑 `head -c 2000 /dev/zero` 放到后台，`job.reported` 不带 `tail`，叫醒她的请求里是 `Output: 2000 characters, readable with jobs output.`，她读 `jobs output` 得到 `Binary output, 2000 bytes, not shown.`，请求里没有 U+FFFD、没有 NUL；到时挪到后台的，挪过去以后写的二进制不带最后一段，挪过去以前写的是 `Binary output, 2000 bytes, not shown.\nafter\n`。
6. 改前红：3、4、5 的行为测试在没改的代码上跑，二进制的那几条红（交回的是乱码字、`tail` 是两千个 `\0`），文本不变的、挪过去以前的（SH-4 已经管）照旧绿。
7. 门禁、三平台 CI。

### 风险

- 一截二进制被页的边界切开时，落在另一页的那一小段不到 32 个坏字的照原样给（几十个乱码字）。
- 照字判看不出 BOM：没有 NUL 的 UTF-16（中文这类）写进后台输出时本来就是乱码字，可能被当二进制，和改以前一样读不懂。
- 正文是文本、却在最后 2000 个字里夹着一大截二进制的，回报不带最后一段，她要再读一次 `jobs output`。
