## 施工单 SH-4：命令输出是二进制时只给一句话

状态：做完，等验收（分支 `step/SH-4-命令输出里的二进制`）。2026-12-17 主会话派，判定规则是主会话定的。

### 目的

她跑 `head 某个二进制文件`、`cat x.png` 这类命令时，`Capture::shown()` 把留下的字节照 UTF-8 有损解（解不开的换成 U+FFFD），再截到 30000 个字：最多三万个乱码字进了上下文，之后每个请求都要重读。改成判定为二进制的输出只交一句 `Binary output, {bytes} bytes, not shown.`，退出码那几行照旧。

### 照的图纸

- `internal/blueprint/tools/shell.md`「在哪」、「怎么走」第 7、9 条、给她的字那张表、「守着它的」；设计 26 登记簿 `shell/binary.txt` 一行；`docs/{zh,en}/guide/tools.md`「执行命令」一节。

### 判定规则（主会话定）

- 只看内存里留下的字节（头 64 KiB 加尾 64 KiB）。
- 「坏字节」：NUL、照 UTF-8 解不开的字节、除 `\t \n \r \x08 \x0c \x1b` 以外的 C0 控制字符、`\x7f`。
- 坏字节不少于 32 个、并且坏字节数乘 10 不小于留下的字节数，算二进制。
- UTF-16 的不算、照今天解：开头是 BOM（`FF FE`、`FE FF`）的；前 4096 个字节里呈「隔一个字节一个 NUL」样子的。「样子」怎么认是施工时定的技术细节：NUL 至少四分之三落在同一边（奇数位或者偶数位），那一边至少四分之一是 NUL。ELF、全是 NUL 的这类两边都有 NUL；`bytes(range(256))` 这类 NUL 只在一边却很稀，都不算 UTF-16。
- `bytes` 是这次输出一共多少字节，内存里丢掉的中间那一段也数在里面。

### 改了什么

- `crates/miyu-basesystem/src/shell/output/binary.rs`（新）：`binary(&[u8])` 照上面的规则判，`utf16` 认例外。
- `crates/miyu-basesystem/src/shell/output.rs`：`Shown` 多一种 `Binary { bytes }`，`shown()` 解成字以前先判。
- `crates/miyu-basesystem/src/shell/results.rs`：多载 `binary.txt`；`body`（给她看的）、`so_far`（到时挪到后台那一刻读到的）遇到 `Binary` 交这一句；认 chromium 原话的不看二进制。
- `crates/miyu-basesystem/src/shell/person.rs`：人用 `!` 跑的，`Binary` 截掉的字数记 0（交回的字也是这一句，同一个 `body`）。
- `resources/software/basesystem/shell/binary.txt`（新）：

  ```text
  Binary output, {bytes} bytes, not shown.
  ```

  指纹 `9710609a`，o200k 11（`bytes` 按 `2000` 填，带行尾换行）。照 J13 只写事实。`cargo xtask prompts` 重生成了 `internal/blueprint/prompts.md`。
- 用户手册「执行命令」一节加一条「二进制输出」，中英两份。

### 不做什么

- `jobs` 读后台命令的输出不是同一份代码：后台命令的输出由 `shell/background.rs` 照 `Decoder` 边读边有损解成字写进 `jobs/<编号>.out`，`jobs output` 照 `jobs/page.rs` 一页一页读那个文件，`job.reported` 的正文在 `miyu-session` 的 `jobs/output.rs`。都不走 `Capture::shown()`，这一步不改：照旧是乱码字，一页最多 30000 个字。到时挪到后台的那一条，挪过去以前读到的那一段走 `so_far`，是二进制的写成那一句，之后的照旧。
- 给人看的说法（`.said(...)`）、视图、时间线不加新东西：`shell/done` 的 `count` 照旧是换行的个数。
- 不按文件头（魔数）认格式：只数坏字节，规则简单、对所有格式一样。

### 验收

1. `crates/miyu-basesystem/src/shell/output/binary/tests.rs`：像 PNG、gzip 的高位字节，像 ELF 的大片 NUL，全是 NUL 的，`bytes(range(256))` 算二进制；31 个坏字节不算、32 个算；`find -print0`、带颜色的、带 `\r` 和退格的进度条、夹着 latin-1 的、空的、UTF-16LE 带不带 BOM、BE 的 BOM、UTF-16 后面跟着两万个乱码字节的不算。
2. `crates/miyu-basesystem/src/shell/output/tests.rs` 的 `binary_output_says_only_its_size_even_when_cut`：1 MiB 的二进制截过以后交 `Binary { bytes: 1048576 }`；`a\0b\n` 照旧整段给。
3. `crates/miyu-basesystem/tests/shell_binary.rs`：真跑 `head -c 2000 /dev/zero; exit 3` 交 `Binary output, 2000 bytes, not shown.\nExit code 3\n`、说法照旧 `shell/exited`（Unix）；Python 脚本写 2048 个字节交同一句（三个平台）。
4. 改前红：`shell_binary.rs` 两条先写、在没改的代码上跑，交回的是两千个 `\0` 和一串乱码，两条都红；改后 `cargo test -p miyu-basesystem` 全绿。
5. 门禁、三平台 CI。

### 风险

- 真是文本、却夹着成片控制字符的（某些终端程序的原始转义）可能被当二进制：只放过了常见的 `\t \n \r \x08 \x0c \x1b`，坏字节要占十分之一以上才算。
- 小端 `u16` 数组这类 NUL 都落在一边的二进制会被当 UTF-16、照今天解，和改以前一样。
