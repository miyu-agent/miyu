## `read`

### 是什么

读一份文本文件，按行分页、带行号；读到图片（PNG、JPEG、GIF、WebP）时交回图片本身（施工 4-13）；读到目录时照名字列出里面的每一项，一样分页。读到文本文件、图片、二进制文件时报 `file.read`：读了第几行到第几行、整份文件的内容哈希，写的工具改之前照它核对。

### 在哪

| 代码 | 管什么 |
|---|---|
| `crates/miyu-basesystem/src/read.rs` | 参数、要碰的路径、读文件还是列目录、结果和效果 |
| `crates/miyu-basesystem/src/read/lines.rs` | 按行读：编码、二进制、分页、行号、截长行、整份的哈希 |
| `crates/miyu-basesystem/src/read/dir.rs` | 列目录 |
| `crates/miyu-basesystem/src/read/image.rs` | 读图片：太大、太宽太高、量不出的各说什么（施工 4-13） |
| `crates/miyu-tool/src/picture.rs` | 认图片、量宽高、上限：和人附的附件共用一份（施工 3-9 三补挪过去，`protocol.md` 的 `blob.put`） |
| `crates/miyu-basesystem/src/common.rs` | 几件共用的几句：没有这个文件、读的时候出错、参数不对 |
| `crates/miyu-basesystem/src/common/shown.rs`、`similar.rs` | 路径怎么写给她看；相近的名字 |
| `crates/miyu-basesystem/src/load.rs` | 从资源目录读说明、参数格式和几句字 |
| `resources/software/basesystem/tools/read.json` | 说明和参数格式 |
| `resources/software/basesystem/read/*.txt`、`common/*.txt` | 输出里给她看的几句 |
| `resources/software/basesystem/human/{zh,en}.json` | 显示名、结果那一句 |

### 对外的样子

访问类别 `read`。说明和参数的原文如下。

样本 `resources/software/basesystem/tools/read.json`：

```json
{
  "description": "Read a text file or an image, or list a directory. Text comes back as numbered lines, at most 2000 per call.",
  "parameters": {"type":"object","properties":{"file_path":{"type":"string"},"offset":{"type":"integer","description":"First line to read, from 1."},"limit":{"type":"integer"}},"required":["file_path"]},
  "role": "read_file"
}
```

`description` 原样进 tools 数组，`parameters` 那一行一个字节不改。

| 参数 | 必填 | 怎么认 |
|---|---|---|
| `file_path` | 是 | 绝对路径、相对这一轮工作目录的路径、`~` 开头的路径（`fs.md` 第二节）。写成 `path`、`filePath` 的也认，参数格式里不写；写了两种的，参数不对。空串就是工作目录本身 |
| `offset` | 否 | 从第几行（目录：第几项）起，从 1 数起。没给、给了 0 或者负数，从第 1 行起 |
| `limit` | 否 | 最多几行（几项）。没给、给了 0 或者负数，照 2000；大过 2000 的也照 2000 |

- `offset`、`limit` 要是整数；写成字符串的，内核先修正（`tools/interface.md` 第二节）；写成小数的，参数不对。
- 别的参数不认，也不报错。
- 报给权限策略的路径：一条，`file_path` 原样，读。

### 怎么走

1. 读参数。读不懂的（没写 `file_path`、类型不对）：参数不对。
2. 换成真实的位置（`fs.md` 第二节），照调用的工作目录、家目录。换不成：读的时候出错了，原因是换不成的那一句。
3. 安全地打开（`fs.md` 第四节）：
   - 是目录：列目录（第 7 条）。
   - 没有：没有这个文件，带上相近的名字（第 9 条）。
   - 不是普通文件、也不是目录（FIFO、设备、套接字这类）：说一句，出错。
   - 别的错（例如没有权限）：读的时候出错了，系统的原话。
4. 开头的字节是图片的，走下面的「读图片」；别的认编码，看前 8 KiB（8192 字节）：
   1. 开头是 `FF FE` 或 `FE FF`：带 BOM 的 UTF-16（小端、大端）。边读边解成 UTF-8，再照第 3 款分行（2026-10-30 发布前审计 E-3：以前整份读进来再解，读一份 64 MiB 的要多分 159 MiB）；BOM 不显示；落单的代理换成 `�`；落单的最后一个字节不算。
   2. 别的，前 8 KiB 里有 NUL 字节：二进制文件，不读内容，出错；照样过一遍整份算哈希，报 `file.read`，没有 `lines`（施工 4-9 再补二）：她知道它在、是二进制，`write` 盖它之前照它核对（`tools/write.md`）。
   3. 别的当 UTF-8：开头的 BOM（`EF BB BF`）不显示；每一行里解不开的字节换成 `�`。边读边分行，不把整份读进内存；一行只留开头 8004 个字节（`(2000 + 1) × 4`，审计 E-3：以前整行留下，一份 64 MiB 没有换行的文本要多分 133 MiB）：比它长的一行，留下的这一截解出来至少 2001 个字，前 2000 个和整行解出来的一样，第 4 款截出来一字不差；行尾的 `\r` 也只在整行都留下了时才去掉。不在这一页的行只往后数到换行，不拷、不解字（施工 V-31：以前每一行都解成一个新的字串，读 8 MB 文件的末尾，这一项约占四成）；找换行一次比一整段（`memchr`）。叫停了不往下读，跳过的那一段里也一样。
5. 分行、挑出这一页：
   1. 照 `\n` 分行，行尾的 `\r` 去掉：CRLF 的文件读出来和 LF 的一样。单独的 `\r` 不算换行。以换行结尾的，最后那一段空的不算一行。
   2. 一直读到结尾，数出一共几行。
   3. 从第 `offset` 行起，最多 `limit` 行，每行写成 `<行号>\t<原文>\n`：行号前不补空格，行号后一个制表符。
   4. 一行最长 2000 个字，多的截掉，补一个 `…`。
   5. 这一页最多 64 KiB（65536 字节）：写上这一行就超过的，停在前一行。这一页的第一行照写。接在后面说没读完的那一句不算在里面。
6. 结果（都不算出错）：
   - 一行都没有（空文件、只有 BOM 的）：`(It is empty.)`
   - `offset` 过了结尾：`(offset {offset} is past the file's {total} lines.)`，`{offset}` 是她给的那个数。
   - 有行：那几行；最后写到的一行不是最后一行的（`limit` 到了，或者 64 KiB 到了），接上 `(Lines {from}-{to} of {total}. Next: offset={next}.)`，`next` 是 `to + 1`。
   - 读的同一遍里算出整份文件的内容哈希，BOM 也算在里面；读了一段的、空的、过了结尾的，也是整份的。报 `file.read`：`path` 是真实的位置；`lines` 是 `[from, to]`，空的、过了结尾的、二进制的没有这一格；`hash` 是整份的。
7. 列目录：
   1. 读不了目录：读的时候出错了。
   2. 每一项写它的名字（解不开的字节换成 `�`），是目录的（不跟链接看）后面加 `/`。读不出来的那一项跳过。隐藏的照列，只列名字，不往下走。
   3. 一项都没有：`(It is empty.)`
   4. 照写出来的样子排（按字节比，目录带着那个 `/` 比）。`offset` 过了一共几项：`(offset {offset} is past the directory's {total} entries.)`
   5. 从第 `offset` 项起，最多 `limit` 项，一项一行；最多 64 KiB（接在后面的那一句不算），第一项照写。
   6. 没列完的，接上 `(Entries {from}-{to} of {total}. Next: offset={next}.)`
   7. 列目录不报效果。
8. 换进这些句子的字段照模板的规矩转义（`kernel/request.md`）：`\` 写成 `\\`，`"`、`&`、`<`、`>` 写成 `\u0022` 这样，换行写成 `\n`。句子里的 `{path}` 是她给的原样。
9. 没有这个文件时的相近的名字（`glob`、`grep`、`edit`、`trash` 同一套）：
   1. 在换成的真实位置所在的那个目录里找；那个目录读不了的，一个都不列。
   2. 名字都换成小写再比，照这个算有多近，越小越近：只差大小写的是 0；主名一样的是 1（主名是最后一个 `.` 前面那一截；最后一个 `.` 就是打头那个的，例如 `.gitignore`，整个都是主名）；别的，两个名字都至少 4 个字、至多 128 个字，改 2 个字以内（增、删、换各算一个）就一样的，是 1 加改的字数。
   3. 最多列 3 个，越近的越前，一样近的照名字排。每个一行：`Did you mean "{path}"?`
   4. 那里的路径照结果的规矩写：在这一轮的工作目录里的写相对的（目录本身写 `.`），在外面的写绝对的；分隔符照平台原生的；Windows 上不写 `\\?\`（`\\?\UNC\host\share` 写成 `\\host\share`）。
10. 叫停：读在阻塞线程里做，叫停了照样读完，结果没人要。没有超时。

### 样子

读文件（`notes.txt` 有 5 行，`offset` 2、`limit` 2；行号后面是一个制表符）：

```text
2	line 2
3	line 3
(Lines 2-3 of 5. Next: offset=4.)
```

读目录：

```text
a/
b.txt
c.rs
```

没有这个文件、有相近的名字：

```text
There is no file or directory at "note.txt".
Did you mean "notes.txt"?
```

给她的字都在 `resources/software/basesystem/` 下，每一份以一个换行结尾，登记在 `26-提示词.md` 第十节：

| 什么时候 | 文件 | 原文 |
|---|---|---|
| 没读完 | `read/more.txt` | `(Lines {from}-{to} of {total}. Next: offset={next}.)` |
| 空的 | `read/empty.txt` | `(It is empty.)` |
| 过了结尾 | `read/past-end.txt` | `(offset {offset} is past the file's {total} lines.)` |
| 目录没列完 | `read/more-entries.txt` | `(Entries {from}-{to} of {total}. Next: offset={next}.)` |
| 目录过了结尾 | `read/past-end-entries.txt` | `(offset {offset} is past the directory's {total} entries.)` |

**读图片**（施工 4-13）

1. 认格式，看开头的字节，不看扩展名：PNG（`89 50 4E 47 0D 0A 1A 0A`）、JPEG（`FF D8 FF`）、GIF（`GIF87a`、`GIF89a`）、WebP（`RIFF`，第 9 到 12 个字节是 `WEBP`）。这四种是 DeepSeek 收的；别的图（BMP、TIFF、HEIC）照旧当二进制。
2. 文件大过 64 MiB 的：不读内容，出错，图的文件太大（「出错」），`size` 写成 MiB、一位小数，例如 `70.3 MiB`（施工 I-S 前是 5 MiB）。
3. 整份读进来，量宽高（`imagesize`，只看文件头，不解码）。量不出的当二进制。
4. 超了上限（大过 5 MiB，或者宽、高大过 2000 像素；施工 IMG-1 以前是 8000）的：缩到上限以内交回（施工 I-S，2026-10-22 项目主人定，`miyu_tool::picture::shrink`）：长边照比例缩到 2000（向下取整、每边至少 1，`miyu_kernel::block::scaled_size`，估用量也照它），编出来还超 5 MiB 的每次再缩到四分之三；有透明的编成 PNG，别的 JPEG（质量 85）；动图只留第一帧；解码最多分配 512 MiB。交回缩好的图，另写一句 `read/image-scaled.txt`（原来多大、缩到多大），说法 `read/image-scaled`。缩不了的（解不开、缩到最小还超）照旧出错：超 5 MiB 的说文件太大，没超的说图的边太长。
5. 不然交回一张图片：字节、媒体类型（`image/png`、`image/jpeg`、`image/gif`、`image/webp`）、宽高（`tools/interface.md`「工具交回的」），执行器存成 blob、换成图片块。不另写字：驱动在这条结果里写现成的那一句，把图挪到后面一条 `user` 消息里（`drivers/openai-chat.md` 第 7 条）。说法 `read/image`。
6. 第 2 到第 5 款都报 `file.read`：整份文件（原来那一份，缩过的也是）的哈希，没有 `lines`。`offset`、`limit` 不管。
- 上限取几家接口里最严的：Anthropic 5 MB、每边 8000 像素，一次请求里的图超过 20 张时每边 3000（实测的报错原话；官方文档写 2000），DeepSeek 每边 8192 像素、32 MiB。图跟着对话每次都发出去，张数迟早过 20，一张被供应商拒掉的图会让这个会话以后的请求都失败，所以读的时候就处理。
- 每边 2000（施工 IMG-1，2026-12-03 项目主人定）：原来每边 8000，一个会话累计 21 张以上、有一张一边在 3000 到 8000 之间的，以后每次请求、摘要请求都 400。取 2000 不取 3000：照官方文档写的那个数，留出余量。日志里已经有的大图不改，发请求时执行器换成缩好的那一份（`session/actor.md`「8. 经路由请求」第 7 款）。
- 施工 I-S 起自己缩图（推翻原来的「不自己缩图，她能用命令缩」）：项目主人要超了上限缩到上限、不报错；人附的、脚本交回的图也照同一份缩（`protocol.md` 的 `blob.put`、`skills.md`「脚本」）。

### 出错

出错的结果都标成出错，不报效果。

| 什么时候 | 给她的字 | 说法 |
|---|---|---|
| 参数不对 | `Bad arguments: {error}.`（`common/bad-args.txt`） | `common/bad-args`，字段 `error` |
| 换不成真实的位置、打开出错、读的时候出错、目录读不了 | `Could not read "{path}": {error}.`（`common/failed.txt`） | `common/failed`，字段 `path`、`error` |
| 没有这个文件或目录 | `There is no file or directory at "{path}".`（`common/missing.txt`），后面一个相近的名字一行 `Did you mean "{path}"?`（`common/similar.txt`） | `common/missing`，字段 `path`；有相近名字的是 `common/missing-similar`，字段 `path`、`similar`（第一个） |
| 不是普通文件，也不是目录 | `"{path}" is not a regular file or a directory.`（`read/not-a-file.txt`） | `read/not-a-file`，字段 `path` |
| 二进制文件 | `"{path}" is a binary file.`（`read/binary.txt`） | `read/binary`，字段 `path` |
| 图的文件太大 | `"{path}" is {size}, over the 5 MiB image limit. A smaller copy made with a command can be read.`（`read/image-too-big.txt`） | `read/image-too-big`，字段 `path`、`size` |
| 图的边太长 | `"{path}" is {width}×{height} pixels, over the 2000-pixel image side limit. A smaller copy made with a command can be read.`（`read/image-too-wide.txt`） | `read/image-too-wide`，字段 `path`、`width`、`height` |

- 参数不对的 `{error}` 是 JSON 解析的原话，例如 ``missing field `file_path` at line 1 column 12``。
- 读的时候出错的 `{error}`：换不成的那几句见 `fs.md`「出错」，别的是系统的原话。

### 给人看的字

显示名：读取（Read），后面跟 `file_path` 的值；符号 `→`。

| 说法 | 什么时候 | 中文 | 英文 |
|---|---|---|---|
| `read/lines`（`count`） | 从第 1 行读到最后一行 | `{count} 行` | `{count} lines` |
| `read/lines-part`（`from`、`to`、`total`） | 只读了一段 | `第 {from}–{to} 行，一共 {total} 行` | `lines {from}–{to} of {total}` |
| `read/entries`（`count`） | 目录从第 1 项列到最后一项 | `{count} 项` | `{count} entries` |
| `read/entries-part`（`from`、`to`、`total`） | 目录列了一段 | `第 {from}–{to} 项，一共 {total} 项` | `entries {from}–{to} of {total}` |
| `read/empty` | 空文件、空目录 | 空的 | empty |
| `read/past-end`（`total`、`offset`） | 文件过了结尾 | `超出末尾，一共 {total} 行` | `past the end, {total} lines` |
| `read/past-end-entries`（`total`、`offset`） | 目录过了结尾 | `超出末尾，一共 {total} 项` | `past the end, {total} entries` |
| `read/not-a-file`（`path`） | 不是普通文件，也不是目录 | 不是普通文件，也不是目录 | not a regular file or directory |
| `read/binary`（`path`） | 二进制 | 二进制文件，未读取 | binary file, not read |
| `read/image`（`width`、`height`） | 读了一张图 | `图片 {width}×{height}` | `image {width}×{height}` |
| `read/image-too-big`（`path`、`size`） | 图的文件太大 | `图片太大（{size}），未读取` | `image too large ({size}), not read` |
| `read/image-too-wide`（`path`、`width`、`height`） | 图的边太长 | `图片太大（{width}×{height}），未读取` | `image too large ({width}×{height}), not read` |
| `common/missing`（`path`） | 没有 | 文件不存在 | no such file |
| `common/missing-similar`（`path`、`similar`） | 没有，有相近的 | `文件不存在，相近的文件：{similar}` | `no such file, did you mean {similar}` |
| `common/failed`（`path`、`error`） | 读的时候出错 | `无法读取：{error}` | `can't read it: {error}` |
| `common/bad-args`（`error`） | 参数不对 | `参数错误：{error}` | `bad arguments: {error}` |

`miyu ask` 怎么印这一行：`cli/ask.md`「每一步那一行」。

### 三个平台

| | Linux、macOS | Windows |
|---|---|---|
| 打开 | 不跟最后一层的链接、不阻塞 | 打开链接、目录联接本身，不跟着走 |
| 不是普通文件的 | FIFO、设备、套接字都认得出 | 没有这几种 |
| 路径 | `~/` | `~/`、`~\`；两种分隔符；写给她看的不带 `\\?\` |

### 守着它的

| 测试 | 守哪几条 |
|---|---|
| `crates/miyu-basesystem/tests/read.rs` | 从资源目录造、参数格式一字不差、报的路径；资源坏了说是哪一份；行号和翻页；`path`、`filePath`；`~`、空的、二进制；列目录、翻页、过了结尾；没有的、参数不对、FIFO；相近的名字；一次最多 2000 行；`file.read` 的范围和整份的哈希，二进制的也报、没有范围，目录、没有的不报；读过的二进制 `write` 盖得了 |
| `crates/miyu-basesystem/tests/read_image.rs` | 四种格式交回图片、不另写字、扩展名不算数；说法和宽高；太大的（正好 5 MiB 的照读）、太宽太高又缩不了的（正好 2000 的照读）拦下、照样报读过、整份的哈希；3000×3000 的缩到 2000×2000、1500 的一个字节不动（施工 IMG-1）；量不出的当二进制；`offset`、`limit` 不管；说明写着图片（施工 4-13） |
| `crates/miyu-basesystem/src/read/image/tests.rs` | 开头的字节认格式，差一点的不算；大小写成 MiB 一位小数 |
| `crates/miyu-basesystem/src/read/lines/tests.rs` | 行号加制表符、CRLF、过了结尾、结尾的换行；空的、二进制、BOM；UTF-16 两种字节序；截长行；64 KiB；整份的哈希；一行只留开头、UTF-16 边读边解和整份读进来的逐字一样（截线前后、`\r` 落在截线上、截在多字节字中间、坏字节、代理对、落单代理、半个码元）；叫停了不读下去（审计 E-3）；页外的行只数不解，一批输入、一批从哪起读几行（页前、页后、最后一行、过了结尾、停在 64 KiB），和每一行都解的老读法逐字一样、哈希照旧，只跳过时叫停了也不往下读（施工 V-31） |
| `crates/miyu-basesystem/tests/read_memory.rs`（审计 E-3，只在 Linux 上） | 读 64 MiB 没换行的 UTF-8、64 MiB 的 UTF-16 的第一页，进程峰值多分的不过 16 MiB |
| `crates/miyu-basesystem/src/common/tests.rs` | Windows 的前缀怎么去；相近的名字怎么算 |
| `crates/miyu-basesystem/tests/human.rs` | 每一种结果的说法，两种语言都换得出字 |
| `crates/miyu-session/tests/read.rs` | 会话里真的调它：读得到、带行号、下一次请求里有；边界以外的也读得到（施工 5-4 上）；数据根里的也读得到（施工 RO-2） |
| `xtask/src/ledger.rs` | 这些字的指纹和登记簿对得上 |

### 出处

- `10-自带软件.md` 第三节（「`read` 输出的写法」）、第五节（`file.read`）、第八节（认 UTF-8 与 UTF-16；路径的写法）、第十节（工具的规范；兼列目录、说从哪接这两处不照 Claude Code）。
- `11-权限与沙盒.md` 第七节：安全地打开。
- `26-提示词.md` 第十节：登记簿里的 `tools/read.json`、`read/*.txt`、`common/*.txt`。

### 还没有的

- 读 PDF：DeepSeek 不收 PDF，另算（`10-自带软件.md` B11）。
- 模型看不了图时，由配置里的看图模型替它看（替看图，`10-自带软件.md` 第三节末尾）：以后。
- 读技能正文时登记「用过哪个技能」（`10-自带软件.md` 第三节说明、`09-压缩.md` 第四节）。
