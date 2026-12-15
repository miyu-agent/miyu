# DL-4　软件包的下载次数不算收录自己的下载

设计 `54-下载量和排序.md` 第六节。

## 目的

GitHub 把收录下载包文件也算进发布资产的 `download_count`。收录每趟把每个仓库最新正式发布里的每个 `.miyu` 整个下载一遍读清单（`collect.rs` 的 `one_repo`），2026-12-11 起每十五分钟一趟，每个文件一天多出约 96 次「下载」：没人装的包下载量都在 350 上下，12-15 07:25Z 才发布的 `webui-theme-pixel` 到 10:21Z 已是 19（期间收录跑了 14 趟）。

1. 收录不再重复下载没变的文件，照上一份索引沿用。
2. 已经刷高的部分用扣减表扣掉。

## 读代码的结论

- 一趟收录对一个文件只 GET 一次：`one_repo` 逐个 `fetch.get`，`miyu_http::get` 不重试，跳转（GitHub 发到存储的那一跳）只算一次下载。
- GitHub 发布资产的 `digest` 是 `sha256:<十六进制>`，索引里每个文件的 `sha256` 是收录对下载下来的字节算的 SHA-256：同一种哈希、同一串字节。实测 `webui-theme-pixel-0.1.0.miyu` 的 `digest` 和线上索引里的 `sha256` 一字不差。2025 年以前传的资产 `digest` 是 `null`。
- 条目里只有 `origin`、`official` 照规则算，别的都只取决于包文件的字节和收录程序读清单的那一套（`read_package`、`entry_of`、`provides`、`tools`）。编号归谁、照编号拉黑在 `Tally` 里，照来源拉黑在问 Release 之前，都在下载之后、和字节无关。
- 沿用的条目带图标时，发布时要把图标字节一起发；Actions 原来只取上一份的 `index.json`、`stats.json`，图标要另取。

## 怎么做

### A. 沿用没变的文件（`crates/miyu-source/src/collect/reuse.rs`）

1. 旁路文件 `collect.json`（和 `index.json` 放在一处、一起发、不签名）：`{"version": 1, "collector": "<miyu-index 程序文件的 SHA-256>", "files": {"<下载地址>": {"id", "size", "updated_at"}}}`。不改索引的形状，老核心读索引不受影响。
2. 一个仓库最新的 Release 里的每个 `.miyu` 都在上一份索引里找得到同一个下载地址的文件（条目的来源是这个仓库）、而且没变，对上的那几条的文件也个个都还在这个 Release 里，才整个仓库沿用；差一个就照旧全下。没变：大小一样，有 `digest` 的照哈希比，没有的照 `collect.json` 记的 `id`、`size`、`updated_at` 三样比（GitHub 没回编号、时刻的不算）。
3. 沿用的条目：来源、官方照这一趟，上线时刻、下载次数空着（同现读的），再过 `Tally` 判编号、拉黑。图标照输出目录里上一份的 `logos/…` 读，哈希、大小对不上的这个仓库重下。
4. 必须重下的情形：收录程序换了（`collect.json` 的 `collector` 和这一趟的程序文件哈希不一样：换了 `miyu-rev`、缓存丢了重新编过，都可能改了读清单的规矩）、上一份索引或 `collect.json` 取不到读不懂、文件换了（哈希或标识变了、删了重传）、分系统的少了一个、图标对不上、上一趟这个文件的包没进索引（编号被别人占、照编号拉黑、读不成）。最后一种每趟都会重下：现在线上没有这种仓库，以后真出现再给 `collect.json` 记读成的编号。
5. 每次都重判、不因沿用跳过的：照来源拉黑（连 Release 都不问）、照编号拉黑、编号归谁、官方还是社区、`blocked` 写进索引。
6. `miyu-index build` 收之前先读上一份的 `index.json`、`collect.json`，收完写这一趟的 `collect.json`，印 `downloaded N files, reused M`。
7. 软件源仓库的 `collect.yml`「取上一份」多取 `collect.json` 和上一份索引里每个包的图标。

### B. 扣减表（`crates/miyu-source/src/stats/offsets.rs`）

1. 软件源仓库根目录 `download-offsets.toml`：一个来源仓库一张表（键同索引的 `origin`，不分大小写），表里是发布文件名到要减的次数。`downloads()` 先把同名的文件加起来，再照表减、减到 0 为止，表里没有的不减；没有这份文件的和原来一样。写错了的（不是表、不是非负整数）整趟报错，同另外四份规则。
2. `stats.json` 记的是减完的数，另记扣减表的指纹 `offsets`（读好的表的 SHA-256，没有表的不写这一格）。表换了的那一趟清掉旧天数从头攒，`downloads_week` 7 天以后再有。没选照新表把旧天数也减掉：旧的那天收录造成的次数比最终扣减少，减多了以后 7 天的趋势会虚高。线上 `stats.json` 现在只有 12-13 到 12-15 三天，各包本来就还没有 `downloads_week`，清掉几乎不损失。
3. 扣减表由软件源仓库的 `tools/download-offsets.py` 算：取 `collect.yml` 的全部运行记录（success 的算一趟，失败、取消、重跑过的逐次查 jobs，「收」那一步 success 的才算），每个来源仓库的全部发布；一个文件所在的发布是那一刻 GitHub 认的最新正式发布、文件已经传上去、编号已经在 `names.toml` 里（第一次出现那一提交的时刻不晚于这一趟结束）的趟数，就是它要扣的数。`--until` 算到 A 上线那一趟为止，`--extra-run` 补算本机实跑。

### C2. 下载包文件不整个读进内存（第二个提交）

项目主人问到包很大时怎么办。原来 `Fetch::get` 把整个 `.miyu`（上限 `MOST_FILE` 2 GiB）读进内存，`read_package` 再写盘、解开。

1. `Fetch` 多一个入口 `save(url, limit, to) -> Saved { sha256, size }`：边收边写进文件，顺带算 SHA-256、数字节，超过上限的当场停下、删掉半截文件、报 `over <上限> bytes`。共用的 `collect::save(from, limit, to)` 照 64 KiB 一块拷；小程序的实现接 `miyu_http::get_streamed`（边收边交给阻塞线程里读的一方，已有）。小的 JSON 回应（Release 的说明、搜索结果、发布列表）照旧走 `get`。
2. `read_package` 改成读磁盘上的文件（`collect/read.rs`，从 `collect.rs` 挪出来，原来的写法不变）。解开那一步核实过本来就是流式的：`archive::unpack` 是 `zstd::Decoder` 套 `File::open`，`tar` 一项一项读，不动。
3. 下下来的哈希和 GitHub 给的 `digest` 比，对不上的这个仓库这趟不收，记「`<文件名>: downloaded bytes do not match the release digest`」。没有 `digest` 的不比。
4. 自建软件源从文件夹收（`miyu-index folder`）原来也整个读进内存：改成照原文件边读边算哈希，直接从原文件解开，不再拷一份。

## 蓝图改哪几节

- `packages.md`「依赖」那一组的软件源索引条目后面加第 13 条「收录不重复下载、下载次数不算收录」。
- `package-pages.md`「软件源里的图标」第 1 条补一句：沿用的条目的图标照上一份取。
- 设计 54 第二节第 3、4 条、第五节加一行、新第六节。

## 不做什么

- 不改索引的形状、不升索引的 `version`。
- 不给每个丢掉的文件（编号被占、照编号拉黑）记读成的编号省下载：现在没有这种仓库。
- 不往回补 `stats.json` 的旧天数。

## 验收

1. `collect::reuse::tests`：第二趟没变的一个都不下、条目和第一趟逐字节相同、图标照发、`collect.json` 一样；同名重传（哈希变、大小没变也算）、没有 `digest` 的只换了资产编号的重下；`digest` 是别的算法的重下；收录程序换了、上一份索引是空的全下，`collect.json` 读不成、版本不认得的读成没有；图标换了一个字节、分系统少了一个的重下；后来照编号、照来源拉黑的不因沿用留下（照来源拉黑的连 Release 都不问），挪出 `official.toml`、改由话题收进来的变成社区的。
2. `stats::tests`：有表照减、同名几个发布先加再减、减不成负数、表里没有的不减、别的仓库的表不减、仓库不分大小写、写错的报错；没有表的和原来一样；表换了 `stats.json` 从头攒、`downloads_week` 没有，表没变的照旧攒。
3. `miyu_index_build::build_collects_an_official_release_into_an_index`：真跑两趟 `build`，第二趟包文件一次都不下、印 `downloaded 0 files, reused 1`、条目一样，写了 `collect.json`。
4. 手写变异 10 处全抓住；本地门禁；本机对着软件源工作树真跑两遍 `miyu-index build --github`。
5. C2：`collect::save::tests` 哈希、大小和整个读进内存算的一样，正好等于上限的收，超了的报错、半截文件删掉；`collect::tests::saved` 超上限的包不进索引、别的照收、写过的文件都删了，`digest` 对不上的不收。测试用的假网络（`test_support::Net`）的 `get` 拿 `.miyu` 报错，收录的测试全照它跑，守住「包文件走写盘的入口」。手写变异 4 处全抓住（包文件改回走 `get` 时 20 多个收录测试一起红，就是改之前的样子）。`miyu_index_build` 真跑的哈希和 `archive::pack` 算的一样。本机实跑量 cgroup 的 `memory.peak`，改前改后对照见汇报。

## 风险

- 收录程序的标识用程序文件的哈希：Actions 缓存丢了重新编，产物字节不一样也会全下一趟，只是多下一次，不会错。
- 扣减表是估的：GitHub「最新」由作者手动指定的看不出来（脚本拿现在的 `releases/latest` 核对、对不上的印出来），发布正好在一趟收录中间换版的那一趟可能算到相邻的版本上（同一个包的总数不变），本机跑过的收录要 `--extra-run` 补。

## 验收结果

见汇报。
