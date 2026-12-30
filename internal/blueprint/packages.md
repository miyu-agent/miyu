## 软件包清单

### 是什么

一个软件包一份清单：它是什么、哪个程序、给 `miyu` 加哪个子命令、界面认哪几页、核心怎么拉起它、`miyu check` 怎么查它自己的文件（`05-内核接口.md` 第二节、I9）。核心起来时读一次，头经 `package.list` 列得出装了哪些。之后的几步照它走：包的配置项并进配置清单（9-1 下），`miyu <名字>` 转交给包的程序（9-2），界面照清单找（9-3），核心拉起 `process` 包（9-4），预设按包开关（P-2）。

状态：图纸，施工 9-1（上）做了（2026-10-07 主会话；方向是施工方案第三节 9-1 那一行和 I9，项目主人 2026-10-07 定；清单的形状和终端界面、通讯平台的会话对过）。包的配置项施工 9-1（下）做了（2026-10-07 主会话；设置页的挂法和终端界面的会话对过），列表随 9-1（补）（2026-10-07 主会话，通讯平台的会话要的）。转交子命令、跑包的检查随 9-2，照清单找界面随 9-3，拉起 `process` 随 9-4（上）（另见 `extensions.md`）。种类多内置、小程序，功能、平台接入、依赖施工 F-1 做了（2026-10-09 主会话；方向是设计 `30-插件框架.md`，项目主人同一天定）：这一步只读、只列；内置的包照清单启用施工 F-2 做了（同一天）；预设照功能开关随 F-3。

### 在哪

| 文件 | 管什么 |
|---|---|
| `crates/miyu-config/src/package.rs`、`package/reader.rs` | 一份清单读成样子：每一格的写法，写错的报第一处，带代码、第几行（纯逻辑）；`reader.rs` 一张表一张表地读 |
| `crates/miyu-config/src/package/settings.rs` | `[settings]` 的读法；拼成配置清单的项（施工 9-1 下）。`layers`、`applies` 两格在 `settings/scope.rs`（施工 CPU-1 分出来）；`effort` 的 `model` 指哪一项在 `settings/effort.rs`（施工 PC-5） |
| `crates/miyu-config/src/package/features.rs` | `[features]` 的读法；没写的照包算一个（`Manifest::features_of`，施工 F-1） |
| `crates/miyu-config/src/package/fields.rs` | 清单格式的真相源（施工 Y-5 末上，冻结）：认的 22 张表、每张表认的格；读的各处照它挡，`fields/tests.rs` 拿中英作者文档 `docs/zh/dev/manifest*` 对它。以后只加不改不删，新格写进这里和两份作者文档，用到的包写 `[package] miyu` |
| `crates/miyu-config/src/package/links.rs` | `[connection]`、`[depends]`、`[recommends]`、`[worker]` 的读法（施工 F-1）；`[connection]` 的 `sessions`、`owner`（施工 VL-1，测试 `links/tests.rs` 的 `a_connection_names_its_session_group_and_owner`） |
| `crates/miyu-config/src/package/depend.rs` | 依赖、推荐的一项（施工 PK-2）：`<编号>` 或 `<编号>>=<版本>` 的写法，版本照 semver 比（`Dependency`）；读索引也照它 |
| `crates/miyu-config/src/package/purpose.rs` | `[[purpose]]` 的读法：扩展声明的用量用途的名字（施工 UP-3）；用途的写法 `purpose_written`（`model.call` 的 `purpose` 同一个规矩） |
| `crates/miyu-config/src/package/side.rs` | `[[side]]` 的读法：扩展登记的旁路请求（施工 Q-3），档位只认三个固定池名（`SIDE_TIERS`） |
| `crates/miyu-config/src/package/code.rs` | 读不成时的代码（施工 F-1 从 `package.rs` 挪出来） |
| `crates/miyu-config/src/phrases.rs` | 「语言到一句话」那一格的读法，和人格的名字、说明共用 |
| `crates/miyu-store/src/packages.rs` | 三层在哪（施工 SD-1 加系统加装那一层）、读出所有清单、同编号谁盖谁、子命令名撞了、功能的编号撞了（施工 F-1）；包放状态的目录；包目录（`Found::files_dir`，施工 R-5 三补） |
| `crates/miyu-store/src/packages/distro.rs` | 系统加装那几处在哪（施工 SD-1，设计 `60-系统源分包.md` 第三节第 2 条，下面「系统加装」） |
| `crates/miyu-store/src/packages/conflicts.rs` | 装之前查冲突（施工 F-8 六补，下面「冲突」）：一个包占的名字，和装着的别的包重了的那几处 |
| `crates/miyu-store/src/packages/install.rs` | 装卸时拷进、换下、删掉 `packages/` 里的包目录（施工 F-5 上） |
| `crates/miyu-config/src/package/kinds.rs` | 照带的表认种类、哪种包能写哪几张表（施工 F-8 上补） |
| `crates/miyu-endpoint/src/packages.rs` | 核心起来时读一次、记运行日志；`package.list`；照核心自己的模块认撞没撞、拼包的配置项（`settle`，施工 9-1 下） |
| `crates/miyu-core/src/settings.rs` | 起来时照清单拼好包的配置项（`Packaged`），读配置、生成 Schema 和参考文件时并进去（施工 9-1 下） |
| `crates/miyu-store/src/human.rs` | 给人看的字并进包的配置项的名字、说明和组名（`Human::with_packages`，施工 9-1 下） |
| `crates/miyu-endpoint/src/check.rs` | `miyu check` 照磁盘查清单 |
| `heads.toml` | 两个界面（终端 `tui`、网页 `webui`，设计 48）的清单不在核心仓库里，在各自的仓库（`miyu-agent/miyu-tui`、`miyu-agent/miyu-web`）里和编号同名的文件夹 `tui/`、`webui/` 下（2026-10-13 以前叫 `package/`）；核心仓库只记发版时取哪一份（施工 S-5，设计 `32-仓库拆分.md` 第六节）。发版时清单放进资源目录的 `packages/tui/`、`packages/webui/`，程序放在 `miyu` 旁边；核心仓库自己编出来的没带它们 |
| `resources/packages/onebot/`（搬走了） | 接入QQ 的清单原来在这里（施工 O-18 起）；施工 S-6 下随桥搬进 `miyu-agent/miyu-onebot` 仓库，单独发、自己装，核心的发布包不带它，也不进 `heads.toml`（设计 `32-仓库拆分.md` 第九节） |
| `resources/packages/<编号>/package.toml`、`resources/packages/groups.toml` | 出厂的内置包的清单（施工 F-2）。基础系统（施工 BS-1 上中起，设计 44）拆成十八个包：`base-read`、`base-write`、`base-edit`、`base-glob`、`base-grep`、`base-trash`、`base-shell`、`base-jobs`、`base-subagent`、`base-advisor`（施工 ADV-2，设计 69）、`base-ask-user`、`base-history`、`base-session-usage`、`base-sessions`（带 `send_message`）、`base-packages`（带 `package`）、`base-show`、`base-project-docs`、`base-clicall`，每个一个功能、写明带的工具，功能编号是改名前的短名（`read`、`ask_user`、`session_usage`……）。出厂五个组（施工 FG-1，设计 52 第一节），组表 `groups.toml` 的先后就是预设页上组的先后（`preset.get` 的 `sections`，`presets.md`「功能分组」）：基础系统 `basesystem`（读、写、改、找文件、搜内容、回收站、运行命令、后台、命令行调用工具、子代理、顾问、提问、展示、跨会话消息、翻查本会话、用量、软件包十七个包）、任务和定时 `tasks`（`base-schedule`、`base-loop`；定时、循环施工 FG-1 从基础系统挪来；待办的 `base-todowrite` 2026-12-09 撤掉了）、注入环境信息 `environment`（`base-env`、`base-project-docs`）、人格 `persona`（`base-memory`、`base-roleplay`）、查资料 `research`（`base-net`、`base-knowledge`）。包在哪个组照清单的 `groups` 写；组表给名字、说明（中英日）和 `order`：组里的包照用途的先后（施工 PG-1，`package.list` 顶上的 `groups` 照它给 `packages`，`sections` 照它排组里的功能）。写技能和包（`base-authoring`，只带技能）、画 mermaid（没有功能）不进组；出厂包里没有带人格的包（施工 PE-9 撤了软件工程师人格 `base-persona-engineer`）。组名也是预设 `[software]` 里能写的词，定了不轻易改；出厂资源的测试守着清单写的组都在组表里、`order` 不多不漏、组名不和包编号撞（`tests/package_groups.rs`）。没有哪个包是必需的。注入环境信息（`base-env`，施工 ENV-1）不是必需的，八个功能：环境那七块加「用户身份」（`presets.md`「环境那几块」）；人格记忆、知识库（施工 K-1 下）、人设遵循提醒各算一个功能；画 mermaid 不带功能，联网两个功能「网络搜索」「抓取网页」（施工 N-2 上、N-1）；人格记忆推荐小程序 `embed`（施工 R-5 三补）。出厂的包施工 PN-3 起都叫 `base-<名字>`（设计 48），清单写 `prefix = "<改名前的编号>"`，配置键、功能编号、资源目录照旧是短名；基础系统的工具归哪个包照 `miyu_basesystem::TOOLS` 对照，不再靠工具名等于包编号 |
| `miyu-agent/miyu-embed` 仓库的 `package/embed/` | 「内置语义模型」这个小程序包（施工 R-5 三补，`recall.md` 第四条；S-7 下拆进自己的仓库）：出厂不装，从软件源装（`miyu pkg install embed`，编号照设计 48；小程序照旧叫 `miyu-embed`） |
| `crates/miyu-core/src/lib.rs`、`packages.rs` | 编进来的内置包那张表（`built_in`）；起来时照清单登记工具（`tools`）、查询（`packages::register`）（施工 F-2） |

### 对外的样子

**在哪**：一个文件夹就是一个包（施工 F-8 上，设计 `31-软件包.md` 第二节）：出厂的放资源目录的 `packages/<编号>/`，你装的放数据根的 `opt/<编号>/`（`55-数据根仿FHS.md` 第二节；协议上这一层叫 `home`），清单是文件夹里的 `package.toml`，包自己的文件放在同一个文件夹里（照 `miyu_store::packages::Found::files_dir` 算，用的一方不自己拼）。包带的程序（扩展、小程序、界面）放在文件夹里的 `bin/` 下（施工 F-8 上再补，设计 `31-软件包.md` 第二节），名字照清单写的程序名，Windows 上加 `.exe`；装的时候随包拷进来，本地库记它的哈希。编号就是文件夹名，写法同人格的编号（小写字母开头，小写字母、数字、`-`、`_`，最多 64 个），不合写法的、文件夹里没有 `package.toml` 的不算。包自己在这台机器上的状态放 `<数据根>/var/lib/<编号>/`，包自己建、自己用。

纯工具扩展可在 `[process]` 写整数 `idle_seconds`（施工 LL-2，1 到 4294967295 秒）：见 [按需启动](extensions.md#按需启动施工-ll-2)。必须声明 `tools`，其余能力只允许 `tools.commands`、`network`、`fs.read`、`fs.write`，并且不得带平台接入、后台页、MCP 服务、守卫、通知或总线接口。写法和组合错误均报 `bad_process_idle`。

**格式**（TOML；只收下面这些，不认识的表、键报错）。不写种类（施工 F-8 上补，设计 `31-软件包.md` 第二节）：包带了什么看有哪几张表。程序表 `[ui]`（界面）、`[process]`（核心拉起的扩展，9-4，通讯平台的接入也是这一种）、`[builtin]`（内置，代码编在核心里，一张空表）、`[worker]`（小程序，核心按需拉起，施工 F-1）至多一张，写了两张报 `two_programs`；没有程序表、带了 MCP 服务（`[[mcp]]`）的是 `bundle`（施工 X-2，下面「MCP 服务」）；再没有、有 `[mascot]` 的是吉祥物包，有 `[theme]` 的是外观包（施工 F-16，以前叫主题包，TH-1 起能带网页主题）；都没有的也是 `bundle`：只带技能、脚本的包（施工 X-13 上，带的是包文件夹里的 `skills/`、`scripts/`，`skills.md`；人格、预设照约定带在 `personas/`、`presets/` 里，施工 P-11 上，`personas.md`「软件包带的」；知识库照约定带在 `kb/<编号>/` 里，同 `skills/`，施工 K-8，`knowledge.md`「对外的样子」软件包带来的那一节），只写一张 `[package]` 就行；只带一条子命令（`[command]`，程序放在包的 `bin/`，照「转交」第 5 条找）、不写协议版本的也是 `bundle`（施工 PK-1：迁移程序 `miyu migrate` 这种只给人在终端里跑、不做界面也不被核心拉起的）；写了协议版本、却没有程序表的报 `missing_key`（少了程序表）。吉祥物哪一种包都能带。`package.list` 的 `kind` 照这个推出来（程序表的那一种，不带程序的是 `bundle`、`mascot` 或 `theme`）。

```toml
[package]
version = "0.0.1"                # 可以不写
protocol = [1, 1]                # 说得了的协议主版本 [最低, 最高]，和握手一样
name = { en = "Terminal interface", zh = "终端界面", ja = "ターミナル画面" }
summary = { en = "…", zh = "…" } # 可以不写
needs = ["images"]               # 要这个地方有什么才有用（施工 X-25），可以不写；现在只认 images：显示不了图片的会话里整包当没开
miyu = "2026.11.0"               # 最低要哪一版 Miyu（施工 X-31）：三段数字，候选版带 -rc.N（施工 VER-1），可以不写；读清单时先比它，见「出错」的 `needs_newer_miyu`
targets = ["linux-x86_64"]       # 能装在哪几种系统上（施工 G-1，设计 37 第二节第 3 条），可以不写（哪种都能装）；只认 linux-x86_64、linux-aarch64、macos-aarch64、windows-x86_64，带了本机程序的写它能跑的几种
systems = ["linux", "macos"]     # 支持哪几种系统（施工 PL-2，项目主人 2026-11-17 定），可以不写（哪种都支持）；只认 linux、macos、windows，不重复；和 targets 都写的，targets 里每一种的系统都要在里面，不然 bad_systems。见下面「支持的系统」
author = "miyu-agent"              # 作者（施工 F-12，项目主人 2026-10-19 定每个包都写），可以不写；一行，1 到 100 个字
upstream = "https://github.com/miyu-agent/miyu"   # 上游源码仓库（施工 F-12），可以不写；https:// 开头，至多 300 个字。`package.list`、`package.info` 原样交出去，另交 `from`（shipped、official、local）
license = "AGPL-3.0-or-later"    # 许可证（施工 PV-3，项目主人 2026-11-12 定加一格、可以不写）：建议写 SPDX 表达式（MIT、MIT OR Apache-2.0），只查一行、去掉前后空白 1 到 100 个字，不查是不是合法的 SPDX；`package.info`（三条路）、`package.search`、软件源索引原样交出去，`package.list` 不带

[[command]]                      # 可以没有；一个包可以加几个（施工 F-13），只有一个的照旧写 [command]
name = "tui"                     # miyu 后面敲的那个词：小写字母开头，小写字母、数字、-，最多 32 个
program = "miyu-tui"             # 程序名，不带路径分隔符；第一个子命令的程序是这个包的程序
about = { en = "Open the terminal interface", zh = "打开终端界面" }

[[command]]                      # 第二个：同一个程序，转交时 args 加在人敲的参数前面
name = "shellhook"
program = "miyu-tui"
args = ["shellhook"]             # 可以不写；miyu shellhook install 转交成 miyu-tui shellhook install
about = { en = "Talk to Miyu from your shell", zh = "在 shell 里和她说话" }

[ui]                             # 有它的是界面
opens = ["config"]               # 界面认的页（--page），照配置清单的页名；可以是空的
pages_dir = "pages"              # 页面文件的目录，相对包文件夹（施工 G-15）；网页那种才写

[process]                        # 有它的是核心拉起的扩展，要有 [command]
args = ["serve"]                 # 拉起时带的参数，没写的是空的
start = "manual"                 # manual：开关打开才拉起（默认）；always：核心起来就拉起
capabilities = ["network"]       # 要的扩展能力（施工 9-4 下上，extensions.md「能力」）：只认 extensions.md「能力」那二十三个名字，可以不写

[check]                          # 要有 [command]
args = ["check"]                 # miyu check 跑 <program> <args…>（9-2）

[settings.port]                  # 一项一张表，见下面「配置项」
type = "int"
min = 1
max = 65535
default = 8300
layers = ["system"]
name = { en = "Web port", zh = "网页的端口" }
```

施工 F-1 加的几格（设计 `30-插件框架.md`）：

```toml
[package]
groups = ["basesystem"]          # 在哪几个组里（施工 BS-1 上中）：只有出厂的内置包能写；预设写组名就开关组里没单独写的包

[builtin]                        # 有它的是内置包：一张空表

[features.files]                 # 包带的功能，编号写法同包的编号，全局不重
name = { en = "Files", zh = "文件读写" }
summary = { en = "Read, write and search files" }   # 可以不写
tools = ["read", "write", "edit"]                    # 下面的工具，可以不写；同一个包里一件只列一次

[connection]                     # 平台接入：只有扩展包能写
platform = "qq"                  # 写法同包的编号；接几个的写列表 ["qq", "tg"]（施工 IM-3）
sessions = { en = "QQ chats", zh = "QQ 聊天" }   # 可以不写（施工 VL-1）：写了，这个包平台上的场所会话列进会话列表，这是那一组的名字（venues.md）
owner = "qq:10001"               # 可以不写（施工 VL-1）：自己平台上天然是主人的号，不用写进对应表；语音助手写 "voice:owner"（venues.md「清单声明的主人」）

[[side]]                         # 旁路请求（施工 Q-3，设计 43）：只有扩展包能写，一段一条，不另要能力
id = "judge"                     # 包里不重，写法同命令名；model.call 写 side = "judge"，model.list 里是 <包>/judge
tier = "lite"                    # 要哪一档：lite、normal、flagship（三个固定池）
name = { en = "Reply judge", zh = "判断要不要回" }
summary = { en = "Decides whether to reply in a group.", zh = "群里有人说话时判断要不要回" }

[[purpose]]                      # 用量的用途叫什么（施工 UP-3）：只有扩展包能写，一段一条，不另要能力
id = "join-approval"             # 同 model.call 的 purpose：1 到 32 个小写字母、数字、-，包里不重
name = { en = "Join review", zh = "入群审核" }   # usage.query 照 purpose 分组时的 purpose_name；软件说法的名词短语

[depends]                        # 依赖的包：缺了装不上、装着的不起；包编号，什么种类都行，不重复（施工 F-11）
packages = ["onebot>=1.2.0"]     # 可以带版本下限（施工 PK-2）：只认 >=，版本照 semver；以前只写小程序，叫 workers，照样认（只写编号）

[recommends]                     # 推荐的包：缺了照装、照起，少一部分本事
packages = ["embed"]

[worker]                         # 小程序必写，别的种类不能写
program = "miyu-embed"           # 程序名，不带路径分隔符
args = ["serve"]                 # 可以不写
```

一个小程序包的样子：内置语义模型（施工 R-5 三补，`recall.md` 第四条；2026-10-09 项目主人定做成可选的包、只放一个模型、出厂不装；放的模型 2026-10-18 换成 granite-embedding-97m-multilingual-r2，施工 R-5 七补）。人格记忆的清单写 `[recommends] workers = ["embed"]`，核心照它拉：

```toml
# packages/embed/package.toml
[package]
protocol = [1, 1]
name = { zh = "内置语义模型", en = "Built-in semantic model", ja = "内蔵の意味モデル" }

[worker]
program = "miyu-embed"
```

模型清单、模型文件放在包目录 `packages/embed/` 里：`model.toml`（这个小程序认的名字，小程序清单里不另写）、`model_quantized.onnx`、`vocab.txt`。

每种包能写的表（别的写了报 `wrong_kind`）：

| 种类 | 能写的表 |
|---|---|
| `ui` | `[package]`、`[command]`、`[ui]`、`[check]`、`[settings]`、`[depends]`、`[recommends]` |
| `process` | `[package]`、`[command]`、`[process]`、`[check]`、`[settings]`、`[features]`、`[connection]`、`[depends]`、`[recommends]`、`[page]`、`[[mcp]]`、`[[slash]]`（施工 X-14 下）、`[[widget]]`（施工 X-15 上，`widgets.md`）、`[[side]]`（施工 Q-3，`models.md`「旁路请求」）、`[[purpose]]`（施工 UP-3，`models.md`「协议」`usage.query`）、`[tray]`（施工 TR-2）、`[provider_key]`（施工 PK-1，`extensions.md`「配置」第 5 条）、`[providers.<编号>]`（施工 PV-4，下面「自带的供应商」）（施工 X-2） |
| `builtin` | `[package]`、`[features]`、`[depends]`、`[recommends]`、`[page]`、`[tray]`（施工 TR-2） |
| `worker` | `[package]`、`[worker]`、`[depends]`、`[recommends]` |
| `mascot` | `[package]`、`[mascot]`（施工 F-7）、`[depends]`、`[recommends]` |
| `theme` | `[package]`、`[theme]`（施工 F-16；TH-1 起分 `[theme.tui]`、`[theme.web]`，见「外观包」）、`[depends]`、`[recommends]` |
| `bundle` | `[package]`、`[command]`（施工 PK-1）、`[settings]`（施工 PS-1）、`[[mcp]]`、`[mascot]`（施工 X-2）、`[providers.<编号>]`（施工 PV-4）、`[depends]`、`[recommends]`；只带技能、脚本的只有 `[package]`（施工 X-13 上） |

施工 F-11 起，什么种类都能写 `[depends]`、`[recommends]`（照 pacman：依赖是包和包之间的事，不管种类）。施工 WB-2 起，外观包以外什么种类都能写 `[web]`（下面「网页部分」），表里不再逐行列；外观包写网页主题用 `[theme.web]`，写了 `[web]` 报 `wrong_kind`。

施工 F-6 上加的两格（`package-pages.md`「清单多的几格」）：`[package] icon` 是 Lucide 的图标名，哪种包都能写；`[page] dir` 是软件后台页在包目录里的子目录，入口是里面的 `index.html`，只有扩展、内置包能写。

**自带的供应商**（施工 PV-4，设计 66 第四节第 2 条，项目主人 2026-11-17 定：装上包，供应商列表就出现它，直接切换）：`[providers.<编号>]` 一张一家（`crates/miyu-config/src/package/provider.rs`，读成 `ProviderDecl`），格子同配置里的 `[providers.<编号>]`，只认 `name`（三种语言，同包的 `name`）、`driver`（必写：内置的三种，或者 `<包编号>/<驱动名>`、驱动名要在这份清单的 `[[driver]]` 里，包编号是不是自己由核心查）、`base_url`（只能写死的字）、`catalog`、`price_multiplier`、`local`、`cache`、`models`；`key` 不收（key 是人的）。编号照配置里供应商的写法（小写字母开头，小写字母、数字、`-`、`_`，最多 32 个）。写错的报 `bad_provider`，不认的格 `unknown_key`。别的格的值照配置清单读，读不过的那几格不收、`miyu check` 警告。装着、开着的进配置的包这一层（`config.md`「包这一层」），不写配置文件。

```toml
[providers.agy]
name = { en = "Antigravity", zh = "Antigravity" }
driver = "antigravity/antigravity"
local = true

[providers.agy.models."gemini-3-pro"]
window = 1000000
```

施工 TR-2 加的一张（`package-pages.md`「清单多的几格」第 4 条）：`[tray] name` 在托盘菜单（`miyu-applet`）里挂一行，点了用浏览器打开这个包自己的后台页；要先有 `[page]`。

**功能**（施工 F-1）：写了 `[features]` 的照写的先后；写了空的 `[features]` 的一个都没有；没写的内置包、扩展包整个算一个，编号、名字、说明照包的，下面的工具不列（都归它，F-3 照这一条挂）。界面、小程序没有功能。两个包的功能编号撞了：照读的先后（出厂的先于装上的，同一层照编号）先到先得，后到的那一份报 `feature_taken`、整份不收，报在那个功能那一行（照包算的那一个没有行号）。依赖的小程序装没装，这一步只读不查（F-2）。

1. `name`、`summary`、`about` 照人格的写法：只认 `zh`、`en`、`ja`，每一句去掉前后空白不能是空的。`package.list`、`package.info` 交照连接的语言挑的 `name`，连接不是英文的另交清单的英文名 `name_en`（施工 NS-1，网页 W-1206：头拿它一起搜，中文界面搜 web 搜得到「网络搜索」；没写英文的不交）、英文说明 `summary_en`（施工 PK-10，项目主人 2026-12-02 定：同 `name_en`，头在「已安装」里拿它一起搜，中文界面搜 voice 搜得到「朗读」；没写英文说明的、和挑的那一句一样的不交）。
2. `[check]` 的程序在标准输出上一行一处、每处一个 JSON，格子照 `check` 的回应（`kind`、`file`、`line`、`column`、`level`、`message`），可以多带 `key`、`rule`、`source`；`file` 照核心的写法：数据根里的写相对数据根的，资源目录里的写真的路径。只有警告时退出码 0，有错误 1（和通讯平台的会话 2026-10-07 对过）。

**配置项**（`[settings.<名字>]`，施工 9-1 下；`ui`、`process` 包，施工 PS-1 起只带脚本的 `bundle` 也能写，同一张表、同一套画法）：

| 格 | 是什么 |
|---|---|
| `type` | 必写：`bool`、`int`（可以带 `min`、`max`，不写是整数的全部范围）、`number`（小数，施工 PC-1：`min`、`max` 必写、只收整数，进配置清单是 `float`）、`option`（带 `choices`，至少两个不重复的）、`text`（可以带 `max`，最多几个字符，不写是 200；`lines = true` 是几行字，进配置清单是 `lines`、控件 `textarea`，不写 `max` 是 2000，施工 PC-1）、`name`、`model`（模型 `<供应商>/<模型>` 或池 `@<池>`，进配置清单是「引用」，施工 PC-3）、`persona`、`knowledge`、`preset`（人格、知识库、预设的编号，写法同名字，没有的 `check` 报警告，施工 PC-3、PC-3 补）、`effort`（思考强度，带 `model`，下面一行，施工 PC-5）、`url`、`secret`（`{ secret = … }` 那种引用）、`list`（带 `element`，施工 9-1 补） |
| `choices` | 字的数组；或者表的数组（施工 PC-1，设计 53 第一节）：`value` 必写（字），`name`、`description` 照项的写法、可以不写，别的格不收；两种不能混着写，`bad_choices`。存的是 `value`；名字、说明并进字表（`ItemWords` 的 `options`、`option_descriptions`），`config.schema` 的 `options` 每一个照连接的语言带 `name`（没写的是值）、`description`（没写的不带） |
| `choices_from` | 只有 `text` 写（施工 SG-2，2026-11-10 项目主人验收语音助手设置页时提的）：这个包自己用 `package.methods` 登记的一个方法的名字，写法同登记的（小写字母开头，小写字母、数字、`_`、`.`、`-`，1 到 64 个，`export::method_name`），读成 `Setting::choices_from`。几行字（`lines = true`）、列表的元素、一组字段的字段不能写，名字写法不对、不是字的，都报 `bad_choices_from`；别的类型不认这一格（`unknown_key`）。核心不查这个方法登记了没有（运行时才登记），值照旧当普通文字存、读、查，不照列表查；只原样交 `config.schema`（`config.md`「协议」），选项由头调 `package.call` 向包要 |
| `model` | 只有 `effort` 写，必写（施工 PC-5，2026-12-17 项目主人要包的判断请求的模型、思考强度分开用下拉设，档位照模型目录）：这个包自己的一项 `type = "model"`，写法同 `shown_when` 的键（不在组里的写名字，组里的写 `<组>.<名字>`，不写前缀），读成 `SettingKind::Effort { model }`，读完全部的项再查（`settings/effort.rs`，指后面写的项也行）。没写、不是字、指的不在这个包里（别的包的键、写全了前缀的、引用依赖包的设置都不算）、不是 `model`、是它自己、是列表、是一组字段里的字段的，都报 `bad_effort_model`。`effort` 不能当列表的元素（`bad_element`）、一组字段的字段（`bad_type`），别的类型的格（`max`、`lines`、`choices`、`choices_from` 这些）不认（`unknown_key`）。值是 1 到 32 个字符、没有控制字符的字（`miyu_config::effort_written`，和 `model.call` 的 `effort` 同一个检查），照写的存、照写的交给包；核心不照指的模型的档位查（MC-2：模型没有的那一档调用时照配置走，不报错；指的模型以后还会换）。拼成配置项是 `Kind::Effort`，带指的那一项的完整键；`config.schema` 带 `model`（`config.md`「协议」），头照 `model.list` 里那个模型的 `facts.reasoning` 现画下拉 |
| `step`、`slider` | `int`、`number` 才有（施工 PC-1）：`step` 正数、`int` 的是整数，核心不拿它查值；`slider = true` 要写了 `min`、`max`，控件 `slider`（`miyu_config::Control::Slider`）带一格多少，`step` 不写的 `int` 是 1、`number` 是范围的百分之一（两头先转成小数再减，写到 `i64` 两端也不溢出；`number` 两头一样又不写 `step` 的一格会是 0，照 `BadRange` 拒掉，审计 R3E-1）；`config.schema` 带 `step`。不画滑块的不带 |
| `element` | 只有列表写，必写：元素的类型，上面除 `list` 以外的一种，或者 `record`（施工 PC-2：每一项一组字段，下一行）；元素带的 `min`、`max`、`choices`、`max` 写在同一张表里，管每一个元素 |
| `fields`、`title` | `element = "record"` 才有（施工 PC-2，设计 53 第二节）：`fields` 下每个字段一张 `[settings.<名字>.fields.<字段>]`，照一项的写法读（`one()` 带「是字段」的标记），不收 `layers`、`applies`，不能是 `list`；字段名同项的名字的写法、不能叫 `fields`，至少一个（`missing_key`）。`title` 要是其中一个 `text`、`name`、`option` 字段，不然 `bad_title`。整条不能写默认值（`bad_default`）。拼成配置项是 `Kind::List(Kind::Record(…))`，字段各是一个 `Item`（键是字段名，挂在同一组）；字段的名字、说明、选项名并进字表的 `ItemWords.fields`；`config.schema` 带 `element: "record"`、`title`、`fields`（每个字段格同普通项） |
| `default` | 合这个类型的值；选项要在 `choices` 里；列表写数组、每一个照元素查，空数组也算；`secret`、元素是 `secret` 的列表不能写。没写的没有默认值 |
| `layers` | 只能写 `system`，不写也是它。项目配置不给包用 |
| `applies` | `now`、`new_session`、`next_turn`、`restart`（重启核心，施工 CPU-1）、`program_start`（这个程序下次启动时，协议上写 `head_start`）；不写是 `program_start` |
| `name`、`description` | 语言到一句话，`name` 必写 |
| `hidden` | `true` 的设置页不画：照样能写、能查、进 Schema |

1. 名字：小写字母开头，只有小写字母、数字、`_`，最多 64 个。键是 `<前缀>.<名字>`，例如 `web.port`；前缀是 `[package] prefix`，没写的是包的编号（施工 PN-1，设计 48 第二节）。可以多一层组（施工 9-1 再补，接入通讯平台要的）：`[settings.<组>.<名字>]`，键是 `<前缀>.<组>.<名字>`，例如 `im.qq.listen`；组名照名字的写法，只多一层。一张表是一项还是一组（施工 SG-1 起组也能写名字）：写了 `from` 的是引用依赖包的设置（第 6 条，施工 PK-11）；有 `type` 的、空的是一项；没有 `name` 的是一组；写了 `name` 的，底下还有别的子表（`description`、`shown_when` 不算）是一组，不然是一项（报缺 `type`）。组里的项不能叫 `type`、`name`、`shown_when`。设置页照旧在这个包那一组，组分成节（施工 SG-1，2026-11-10 项目主人经语音会话要的：say 选了一个引擎，别家的几项还摊着）：组那张表 `[settings.<组>]` 可写 `name`（语言表，写法同项的 `name`，没写的照组名画）、`shown_when`（`{ "<这个包的一项>" = "<值>" }`，值也可以是几个的列表，读成 `Section`、`ShownWhen`，`crates/miyu-config/src/package/settings/section.rs`）。`shown_when` 的键写这个包自己清单里的名字（组里的写 `<组>.<名字>`），不写前缀，`config.schema` 交出去时才接上前缀；它只能指一个 `option`（值都要是它的选项）或者带 `choices_from` 的 `text`（施工 SW-1，2026-11-17 语音会话要的：朗读引擎做成一级列表，装着的引擎包也进下拉，引擎项改成运行时给选项的文字项；值不查选项，同那一项写什么存什么），不在这一节里：指的不在这个包里（别的包的键、写全了前缀的也是）、不是选项也不是带 `choices_from` 的文字项、在这一节里、指选项的值不是它的选项、不是一项对一个值或者不空的列表的，清单读不成，报 `bad_shown_when`（读完全部的项再查，指后面写的项也行）。只限选项和运行时给选项的文字项：头比的是那一项的值和 `is` 里的字，开关、整数比字说不清（2026-11-10 SG-1 按推荐定），普通文字项是人手填的、比不出节来。核心只读、只查、原样交 `config.schema`（`config.md`「协议」），值照旧存、读、查，不看 `shown_when`。
2. 核心起来时读清单那一次，读成了的清单的配置项接在核心自己的配置项后面，进配置清单：读配置、`miyu check`、`config.schema`、`config.get`、`config.set`、生成的 Schema 和参考文件都照它。经 `package.install`、`package.remove` 装卸以后照新的清单再拼一次（`Builtins::settings`，`miyu-core` 装上），配置服务换上（`Config::refit`）：配置照手里的字重新认，认得的项、问题变了的推 `config.changed`（`via: package`）；生成的三份照新的清单重写（施工 F-5 补）。卸掉的包，配置里它的项一并删掉（「装卸」第 7 条）；项目目录里还写着的照旧报不认识。
3. 包的前缀是核心自己某一段配置的第一段（`ui`、`persona`、`permission`、`models`、`providers`、`log`、`usage`、`external` 这些，照核心起来时的配置清单认）、又声明了配置项的，这一份报 `settings_taken`，当写错了的列出，配置项一项都不收。
4. 设置页：都在一页 `packages`（「软件包」），一个包一组，组的编号是包的编号、名字是包的名字；每一项的名字、说明用清单里的，照连接的语言挑（这种语言、`en`、`zh`、`ja`），不进 `core/human`。控件照类型：开关 `toggle`、整数 `number`、选项 `select`、列表 `list`，别的 `text`。`config.schema` 里列表照核心自己的列表写：多 `element`，元素是选项的多 `options`。 平台接入的包也在这一页（施工 F-6 上：「接入」页去掉了，设计 30 第十三节）。`config.schema` 里这一页的项多一格 `package`，就是组的编号，头照它把项画在那个软件的信息页上。程序不在 `miyu` 旁边的扩展、小程序当没装，配置项不进（`package-pages.md`「程序不在就当没装」）；界面不算。核心替内置包声明的配置项（现在是人格记忆的几项、联网的几组、基础系统的 `show.system_hint`）也挂在这一页、这个包那一组；包没装的照样认、照样有最终值，设置页不画（`hidden`，施工 F-4，设计 30 第七节）。
5. 脚本包（施工 PS-1）：`bundle` 的配置项照上面登记、画；它自己 `scripts/` 下的脚本跑的时候拿到这几项这一刻的最终值（`MIYU_SETTINGS_JSON`，`skills.md`「脚本」第 3 条），扩展握手交的同一份（`extensions/config.rs` 的 `own`）。
6. 引用依赖包的设置（施工 PK-11，项目主人 2026-12-02 定：语音助手依赖朗读，它的配置页也要能设音色，和朗读配置页里的是同一个设置，在哪边改都生效、两边显示一致）：一张表写了 `from` 的不是一项，是一个引用 `[settings.<名字>] from = "<前缀>.<名字>"`（组里也能写 `[settings.<组>.<名字>]`），读成 `SettingRef`（`crates/miyu-config/src/package/settings/reference.rs`，进 `Manifest::setting_refs`，不进 `settings`）。只认 `from`、`type` 两格（别的 `unknown_key`；名字、说明照被引用的那一项，不另写）：`from` 是依赖的包声明的一项的完整的键，前缀照那个包的前缀写（写法同包的编号），后面是那一项的名字，组里的项写 `<组>.<名字>`；`type` 可以不写，写了的要是项的 `type` 那几个词之一（`bad_type`），装的时候要和那一项的一样（几行字也是 `text`）。核心不新建键：配置清单里没有这个包的这一项，配置文件、`config.get`、`config.set`、生成的 Schema 都只有被引用的那一项（`say.voice`），两边读写的是它；扩展握手拿到的自己的配置里也没有它。`shown_when` 不能指引用（不是这个包的项，照 `bad_shown_when`）。
   - **读清单时查**（`bad_setting_ref`）：`from` 不是字、写法不对（没有 `.`、前缀不像包的编号、名字不合项的写法、多于两段）；同一项引用了两次（报在后一个）；有引用、却没写 `[depends]`（报在第一个引用）。
   - **装的时候查**（`packages/setting_refs.rs`，`manage::clear_of_conflicts` 里依赖那一条后面，看一眼、装回出厂的同样）：照 `[depends]` 里装着、读成了的包，前缀对得上的那一个（不看编号：前缀可以不是编号），再照名字找那一项，写了 `type` 的再比类型（`settings::target`）。前缀不是依赖的包的、那个包没有这一项的、类型不一样的拒绝 `package_invalid`，`data.problem` 是 `bad_setting_ref` 那一句，`data.line` 是 `from` 那一行，什么都不留。版本下限归依赖那一条管，这里不看。
   - **装好以后**：依赖被卸了（手删了文件、出厂的被卸了）、依赖升级以后没了那一项、类型变了的，`config.schema` 照同一个找法找不到，那一行不画；这个包照旧装着、照旧起，`package.list`、`miyu check` 不为它报错。被引用的包升级本身不看谁引用了它。
   - **设置页**（`config.md`「协议」`config.schema`，`crates/miyu-endpoint/src/config/shared.rs`）：引用它的包那一组多一行，格子同被引用的那一项（`key` 照旧是 `say.voice`），`package`、`group` 换成引用它的包、`section` 换成引用写在的组，另带 `declared_by`（声明这一项的包）；排在清单里写在引用前面的那一项后面，写在最前面的排在这个包的「启用」后面。
   - 为什么在引用它的包那一组里出一行，不在被引用的那一项上加一格 `also_in`：两个头都照每一项的 `package`、`group` 把项画在包的信息页上，多出一行头不用改就画得出来、位置照清单写的先后；`also_in` 要两个头各自学会一项画在两处、还说不清排在哪。代价是 `items` 里同一个键可以出现几次（照键建表的头要留意），写了 `keys` 的请求只交那一项本身。后台页（`backstage/host/bridge.rs` 的 `settings.get`）不交带 `declared_by` 的那几行：后台页只能改自己前缀的键。

**三层怎么认**（施工 SD-1 重写，设计 `60-系统源分包.md` 第三节第 1 条，core1 2026-11-05 定三层统一盖）：一个包只认一份清单，不像人格那样一层层叠。三层是出厂的（`shipped`，资源目录的 `packages/`）、系统加装的（`distro`，下面「系统加装」）、装上的（`home`，数据根的 `opt/`）。同一个编号几层都有的，装上的盖过系统加装的、系统加装的盖过出厂的；系统加装那几处之间先列的优先，不看版本。被盖住的那几份不算错、不加载（`miyu_store::packages::Issue::Covered`，原来的 `duplicate` 去掉了），`package.list` 照列、带 `shadowed`，`miyu check` 报一条警告 `shadowed`（下面「协议」「`miyu check`」；施工 SD-1补 由 `covered` 改名，免得和 F-9 补包里 MCP 服务全被替代的 `covered: true` 撞）。读出来照编号排，同一个编号认的那一份排在最前，照编号找到的就是它。例外是出厂组件的受管覆盖副本（施工 IR-2、IR-7，设计 `74-组件独立发版.md` 第四节，`miyu_store::packages::overlay`）：本地库 `desc` 记了 `managed_overlay` 的装上的那一份，只在没有系统加装的、清单读得成、自己带齐声明的程序和页面目录、版本严格比出厂的高时认它，不然退到下面一层，认的那一份带 `overlay_fallback` 说为什么（`protocol.md`「`package.upgrades`、`package.upgrade`」）。
两个包要同一个子命令名的，照盖的先后（装上的、系统加装的、出厂的，同一层照编号）先读到的得，后读到的那一份报 `command_taken`（报在子命令名那一行）；功能的编号、前缀同样照这个先后（施工 SD-1 起，原来是出厂的先读到）。一个包加了几个的，每个都算，有一个被占就整份不收（施工 F-13）。同一个包里写了两个同名的也报 `command_taken`，报在后一个。和内置子命令撞的，由 9-2 在命令行那一头拦。别的包占了的名字装的时候先查过（下面「冲突」），读的时候撞得上的只剩核心升级后出厂的、系统包管理器后装的新带了同名的：装上的先读到。

**系统加装**（施工 SD-1，设计 60 第三节）：系统的包管理器另外装的 Miyu 软件包（AUR、Homebrew 发的终端、网页，别人经系统源发的扩展），一处一个 `<编号>/package.toml`。在哪（`packages/distro.rs`，不解开链接）：

- 设了 `MIYU_DISTRO_PACKAGES`（测试、演练用，要是绝对路径）的只看它，哪个平台都一样；
- Linux（别的类 Unix 照它）：`$XDG_DATA_DIRS` 里每一处的 `miyu/packages/`，末尾始终兜底接上 `/usr/local/share:/usr/share`（施工 PK-14，防终端 shell 集成在初始化早期临时改写 `XDG_DATA_DIRS` 时漏掉同前缀系统包），先列的优先，不是绝对路径的那一段不算；只认和核心出厂那一层同一个前缀下的（`/usr/share` 的前缀是 `/usr`，核心在 `/usr/lib/miyu/` 才认它；施工 RL-17，同 macOS 只认 Homebrew 前缀），安装脚本装在家目录的、开发时编的核心不读系统包；Linuxbrew 自己的 `share` 由用户写进 `XDG_DATA_DIRS`，不另认；
- macOS：Homebrew 的 `<前缀>/share/miyu/packages/`，前缀是 `miyu` 被叫起来的路径往上一级，不解开链接（解开就进了 Cellar 里核心自己那一份）；
- Windows：没有这一层。
- 和出厂那一层是同一个目录的（真实路径一样）去掉，同一处列了两次的只留第一次。

核心起来时照环境算一次（`miyu-core` 的 `distro_dirs`），交给 `Core::with_distro`，装卸以后重读照它；测试里造的核心没有这一层，要的自己指一处。命令行转交子命令、找界面照 `Packages::system` 现算。这一层只归系统的包管理器：程序照包文件夹的 `bin/` 找（同装上的），能力照装上的一样要人批（只有出厂的自动批），本地库不记它、`package.check` 不比哈希（下面「本地库」）；卸它只是记一笔不再加载（下面「装卸」）；从软件源升级的盘点不看它，本地库里哪怕留着同编号的旧记录（例如家目录里那一份被手删了）也不看（施工 FX-7：项目主人本机终端、网页是系统的包管理器装的，盘点照留着的记录把它们当成能升的，装的时候要更新的 Miyu、整次升级失败）。

**用得到的那一份**：核心手里的 `Core::system_packages` 是出厂的、装上的全部，进程、扩展、MCP 服务、装卸照它；会话看得到、用得到的（工具面里预设的功能、技能、脚本列表、命令模板、包带的人格预设、投影里技能的显示名、知识库、给别的包带的内容）照 `Core::packages_of`：全部去掉关着的（下面「关掉某个包」，施工 UX-1 补起照包的开关算，原来照配置项 `packages.<编号>.off`），用到时造一份留着，装卸了清掉。装、卸、升级人的连接、不关的会话做得了（`packages/may_manage.rs`），关起来的会话回 `not_permitted`。

**关掉某个包**（施工 UX-1，项目主人 2026-11-17 定：只留一个开关；UX-1 补同日定「关了就全没，人人有开关」）：每个包都有开关，就是 `package.enable`、`package.disable`，设置页「软件包」页每个包那一组底下的「启用」`packages.<编号>.enabled` 读写的也是它（`config.md`「协议」，`crates/miyu-endpoint/src/config/enabled.rs`），不写进配置文件。怎么开关照种类：扩展起停进程，带服务的 `bundle` 起停服务，出厂的内置包卸掉、装回（`base-*` 照旧，原来就有开关），别的（只带技能、脚本、命令、内容、知识库的 `bundle`，界面、小程序、吉祥物包、主题包）只记在 `extensions.json` 的 `on`。没写的：扩展、带服务的 `bundle` 照清单（`start`），别的开着（`extensions::package_on`）。关着的包它带来的一切都不在（`packages/off.rs`，`Core::packages_off`）：看得到的那一份 `Core::packages_of` 去掉它，技能、脚本、命令模板、整页命令、MCP 提示词、人格预设、交给会话的「装了的包」、预设页都跟着没有；会话每回合照这时的开关把它并进预设文件扣下的那几个（`PresetPlaces::off`、`PresetFile::switching_off`），开着的会话下一个回合工具面、技能就没有；开关以后知识库、本机的向量模型照开着的包重算、给别的包带的内容推 `content.changed`、`content.list` 不列它（`Core::follow_switches`）。命令行人明着关掉的包（`on` 写成 `false`）的子命令、界面不加不拉起。它的配置项照旧列、照旧能改（关着也能先配好再开）。原来施工 U23 末上的 `packages.<编号>.off`（多用户时「只对你自己隐藏这个包」）删了：和真正的开关是两个开关管一件事，2026-11-17 主人验收时拨了 `off = false` 以为开了、包其实没起。老配置里写着的照不认识的键警告。

**包的身份**：核心拉起的扩展连进来替主人干活，是哪个包另记在连接上，能力照批过的挡。清单写了 `[connection] platform` 的是平台桥（`venues/bridge.rs`），场所会话归主人，群和陌生人的私聊关在沙盒里（`venues.md`）。

**协议**（`protocol.md`）：`package.list`，不带参数，交回 `{"packages": [...]}`，照编号排（同编号认的那一份在前，被盖住的接在后面，施工 SD-1）。列表里变了的经订阅 `packages` 推 `package.changed`（施工 F-8 三补，`protocol.md`「软件包列表的推送」，端点的 `packages/changes.rs`、`subscriptions/listed.rs`）。

| 格 | 什么时候有 | 是什么 |
|---|---|---|
| `package`、`layer` | 每一项 | 编号；`shipped`、`distro`（施工 SD-1）、`home` |
| `shadowed` | 被上面一层盖住的（施工 SD-1，SD-1补 改名） | `{"by", "version", "over", "newer"}`：盖住它的那一层（`distro`、`home`）、这一份写的版本、认的那一份写的版本（没写的是 `null`）、这一份是不是更新（两边都照 semver 读得成才比）。这一项照读成的样子带全别的格，没有 `code`：不算错，只是不加载 |
| `kind`、`protocol`、`name`、`state` | 读成了的 | `ui`、`process`、`builtin`、`worker`、`mascot`、`bundle`（施工 X-2），照带的表推出来（施工 F-8 上补）；`[最低, 最高]`；照连接的语言挑的名字（挑法同 `persona.list`：这种语言、`en`、`zh`、`ja`）；放状态的目录的真路径 |
| `version`、`summary` | 写了的 | 原样；照语言挑 |
| `features` | `builtin`、`process` 包（施工 F-1） | `[{"id", "name", "summary"}]`：照包算的那一个也列；名字、说明照语言挑，没说明的没有 `summary`；不列工具 |
| `connection` | 写了的（施工 F-1） | `{"platform"}`；接几个平台的 `platform` 是第一个，另带 `platforms`（全部，照写的先后，施工 IM-3）；清单写了 `owner` 的另带 `owner_builtin: true`（施工 SG-2 起有这一格，原来认平台 `voice`；施工 VL-1 起照清单判：主人不用写进对应表，`venues.md`「清单声明的主人」，头照它不画填号那一块），没写的不带；清单写了 `sessions` 的另带 `sessions`：照连接的语言挑的组名，挑法同 `tray.name`（施工 VL-1，头照它给 `listed_by` 是这个包的场所会话分组） |
| `depends`、`recommends` | 写了、不空的（施工 F-1） | `{"packages": [...]}`，照写的先后（施工 F-11；以前是 `{"workers": [...]}`） |
| `missing` | 依赖的包缺了的（施工 F-11） | 缺的那几个，照写的先后；这时 `status` 是 `depends_missing` |
| `export` | 写了 `[export]` 的（施工 F-11） | `{"methods": [...], "provides"?: [...], "plugs"?: [...]}`，照写的先后：别的软件经总线调得到的方法（全名，都在这个包声明的某个名字底下，施工 BUS-5）；总线上提供的、接进的名字（施工 BUS-1，设计 67），写了才带 |
| `worker` | `worker` 包（施工 F-1） | `{"program", "args"}` |
| `mcp` | 带 MCP 服务的（施工 X-2） | `[{"name", "command", "venues"}]`，照写的先后；环境变量不列（可能引用密钥） |
| `command` | 有 `[command]` 的 | `{"name", "program", "about"}`，`about` 照语言挑；加了几个的是第一个 |
| `commands` | 有 `[command]` 的（施工 F-13） | 每个子命令一项，同 `command`，照写的先后 |
| `opens`、`pages_dir` | `ui` 包；`pages_dir` 写了的 | |
| `process` | `process` 包 | `{"args", "start"}` |
| `check` | 有 `[check]` 的 | `{"args"}` |
| `icon` | 写了的（施工 F-6 上） | 原样 |
| `web` | 写了 `[web]` 的（施工 WB-2，下面「网页部分」） | `{"dir"}`：包目录里的相对目录，文件用 `package.file` 照包目录读；没带的没有这一格 |
| `page` | 有后台页的（施工 F-6 上） | `true` |
| `tray` | 有后台页、清单写了 `[tray]` 的（施工 TR-2） | `{"name"}`：托盘菜单里那一行的字，照语言挑 |
| `status` | 读成了的（施工 F-6 上） | `running`、`starting`、`dormant`、`stopped`、`off`、`ready`、`program_missing` 之一，算法见 `package-pages.md`；依赖的包缺了的（卸掉的出厂的不算）是 `depends_missing`（施工 F-11） |
| `enabled` | 有开关的（施工 F-6 上） | 开关现在开没开：扩展照它的开关，出厂的内置包照有没有卸掉（施工 BS-1 上中起没有必需的包，都有开关） |
| `contents` | 给别的包带了内容的（施工 G-9） | 给哪几个包带了内容：清单里 `[content.<包>]` 的编号，照编号排。im 的商城照它挑 im 的插件 |
| `provides` | 读成了的（施工 PV-2，2026-11-12 项目主人定） | 带了哪几样，同软件源索引每一条的 `provides`：种类（`command`、`features`、`mcp`、`content`、`slash`、`skills`、`scripts`、`personas`、`presets`、`knowledge`、`status_words`）到名字，每一种照名字排，空的种类不写，什么都没带的是 `{}`。照清单和包文件夹（`Found::files_dir`）现算，同收录用的 `miyu_source::provides::of`，规则只有这一份；卸掉了的出厂包也带。终端、网页的「已安装」照它标「技能」「脚本」，只带词的 `bundle` 网页标「词包」。`status_words`（施工 RW-1 补，2026-12-12 项目主人定标「词包」）是 `[status_words]` 里带了词的语言（每一档都加的和只加到一档的合起来）。`knowledge`（施工 PV-3）是包文件夹 `kb/` 下编号写法对的目录（`kb.toml` 可以没有，不跟链接），同核心认包里的库（`knowledge.md` K-8）。`package.info` 装着的那一份的 `provides` 是装之前看一眼的「包含」那几格，两样东西 |
| `source`、`feed` | 读成了的（施工 PK-6，设计 61 第五节第 4 条） | 是怎么来的，同装之前看一眼的 `source`：出厂的 `shipped`、系统加装的 `distro`，装上的照本地库 `desc` 的 `kind`（`official`、`community`、`file`），没记、推不出来的 `unknown`；`feed` 从软件源装的才有，官方的是 `official`。原来的 `from` 照旧（把社区的也写成 `official`） |
| `removed` | 卸掉了的出厂的、系统加装的包（施工 F-5 上、SD-1） | `true`，接在后面；同一个编号两层都有的列盖得住的那一份 |
| `code`、`problem`、`line` | 写错的、撞了的、读不了的、协议版本对不上的 | 代码；给人看的一句（照连接的语言，`core/human` 的 `package-problems/<code>`，读不了的是 `config/unreadable`）；第几行，有的才有。写错的、撞了的、读不了的只有 `package`、`layer` 和这几格；协议版本对不上的（`code` 是 `protocol_mismatch`）照样带全，头自己决定用不用 |

**`miyu check`**（`cli/check.md`）：多查三层里每一份清单，种类 `package`，写法同人格；协议版本对不上的是警告，写了后台页、目录里没有 `index.html` 的也是警告 `page_missing`（施工 F-6 上）。包文件夹里的工具说明有不是各家都收的参数写法的，一份一条警告 `tool_not_portable`（施工 FX-10，下面「工具说明的参数写法」）。被上面一层盖住的是警告 `shadowed`（施工 SD-1，SD-1补 改名）：说被哪一层盖住、两边的版本；这一份更新的接一句怎么换回来：盖它的是装上的，`miyu pkg remove <编号>` 卸掉上面那份；是系统加装的，用系统的包管理器卸（卸掉的记号照编号记，会连这一份一起藏起来）。写了文件的，某一层下的 `<编号>/package.toml` 认作清单（两边换成真的路径比，施工 F-8 上），还没有的报读不了；包目录里别的文件不认。

### 怎么走

1. **核心起来时读一次**：主程序起来时读好、核对过，造家底时交进去（`Core::with_found`，施工 LW-16；以前 `Core::new` 自己再读一遍、随后整个换掉，等于把三十来份清单多解析一次）；测试里不交清单的照 `Core::new` 自己读。两层的目录读不了的当没有。写错的、撞了的各记一行运行日志 `WARN package invalid package=… file=… error=…`，读不了的 `WARN package unreadable`；照样起来。读完照编进来的内置包那张表标一遍（施工 F-2）：清单是内置包、这一份核心没编进它的代码的，照读坏了的报 `not_built_in`。
   - **内置包照清单启用**（施工 F-2，设计 30 第二节第 3 条）：有读成了的清单、种类是内置的才算装了。装了的才登记：基础系统组的各个包（施工 BS-1 上中起一包一包登记，`miyu_basesystem::packages`）、人格记忆的工具进工具目录，画 mermaid、联网的查询进查询表；没装的工具、查询都没有（查询照 `unknown_method`）。经 `package.install`、`package.remove` 装卸的当场换（「装卸」）；手改了磁盘上的清单的，照旧要重启核心才认。
2. **读一份**：照「格式」查，报第一处；必写的少了报在表头那一行（缺 `[package]` 的整份，没有行号）。
3. **`package.list`**：照起来时读到的答，名字照这个连接的语言挑。
4. **`miyu check`**：照磁盘上现在的读，改了马上查得出。
5. **转交**（施工 9-2，`cli/main.md`「怎么走」第 0 条）：`miyu <名字> …` 不是内置的子命令，照磁盘读两层的清单，`[command]`（几个里的任一个，施工 F-13）的名字是它的那一个包：程序先找这个包文件夹的 `bin/`，再找 `miyu` 真实位置旁边的（`miyu_store::packages::locate`，施工 F-8 上再补：别人做的包自己带程序，随 Miyu 装的那几个在 `miyu` 旁边；包文件夹是相对路径的不找 `bin/`；不找 `PATH`，别的程序冒充不了，2026-10-01 项目主人定；Windows 上这两处都没有 `<名字>.exe` 的，再找包文件夹的 `bin/<名字>`（没有后缀的文件），照它第一行的 `#!` 起：解释器写的是这台机器上在的绝对路径的照它，别的照名字在 `PATH` 里找（`/usr/bin/env python3` 是 `python`），同脚本工具，没有 `#!` 的当没找到；Linux、macOS 照旧直接起，系统认 `#!`、文件要有可执行权限，施工 X-34。找法交回程序和接在前面的几个参数，扩展、转交、头、`miyu web`、小程序、包自己的检查都照它起，脚本工具也用它找解释器），参数、环境、标准输入输出原样（只敲了 `<名字> --version`、`-V` 的不转交，主程序答 `miyu <名字> <包的版本>`，施工 VS-1；环境另交 `MIYU_HOME`、`MIYU_RESOURCES`、`MIYU_PROGRAM`，同核心拉起扩展，施工 VS-1 起两处共用 `miyu_store::program::PackageDirs::launch_env`；多它在各层的那几格，名字照设计 55 第四节：`MIYU_APP_DIR` 是这个包的文件夹，同核心拉起扩展，施工 S-6 上；`MIYU_STATE_DIR` 是状态目录 `var/lib/<编号>/`，施工 F-15；另有配置、缓存、日志、暂存、运行时几格和照 XDG 的四处，都跑之前建好、交真实位置，`tmp/<编号>/` 先清，建不成的说一句、退出码 1、不跑，施工 FH-3下；旧名 `MIYU_PACKAGE_DIR`、`MIYU_PACKAGE_STATE` 过渡期间一起给），Unix 上换成它，Windows 上起它、等它，退出码照它的；清单写了 `args` 的，加在人敲的参数前面（施工 F-13）；`miyu help <名字>` 转成 `args` 加 `--help`（`miyu help shellhook` 是 `miyu-tui shellhook --help`）。没找到程序说没装、退出码 1；找到了起不来的（Windows 上解释器没装）说跑不起来、照它的原话，退出码 1（施工 X-34）。撞了内置子命令的：内置的优先，不转交，帮助页不列；装包时拦随装包那一步。`miyu -h` 多一节「软件包加的命令」。 另设 `MIYU_PROGRAM`：主程序 `miyu` 的真实位置，装进数据根的包程序旁边没有主程序，要拉起核心的照它跑 `<它> core`（施工 G-15）。 转交出去的程序就是人在终端里起的：连核心照本机令牌（`miyu_client::open::Core::connect` 现读 `run/token`），核心认成本机的人（`Via::Token`），只给人的方法照样能调；能力表（`connection/rights.rs`）只管核心亲手拉起的扩展进程（`Via::Spawned`），管不到它。信任在装包那一步给，不另声明能力（2026-11-04 core1 审迁移程序细则时定；先例 `miyu im start` 调只给人的 `extension.enable`，迁移程序 `miyu migrate` 照同一条路）。
6. **跑包的检查**（施工 9-2，`crates/miyu-endpoint/src/check/run.rs`）：核心的 `check` 不写文件时，照起来时读到的清单，有 `[check]` 的每个包跑 `<程序> <args…>`（程序同第 5 条找），标准输入是空的、标准错误不要、环境照核心的，最多等 30 秒、收 1 MiB；程序退了以后输出最多再等 0.5 秒，它放到后台的进程还拿着标准输出的不等，照已经读到的收（施工 LW-40：原来等读输出的线程读到结尾，后台进程不退 `check` 一直不回）。标准输出一行一个 JSON：`kind`、`file`、`level`（`error`、`warning`）、`message` 必有，`line`、`column`（正整数）、`code`、`key`、`rule`、`source` 有的才收，别的格不收，接在核心自己查的后面，照包的编号的先后。退出码 0、1 是正常的；别的、被信号杀掉的、跑不起来的、到时没完的报一条警告 `check_failed`；程序没找到的报 `check_unavailable`；有看不懂的行的报 `check_output`（几行），都写清单的位置。写了文件的照旧只认核心自己认得出的。
7. **入口**（施工 9-3，`cli/main.md`「怎么走」第 3 条）：不带子命令的 `miyu`、不带子命令的 `miyu config` 在终端里时照配置 `ui.head` 找界面包拉起，`miyu config` 带 `--page config`，要清单的 `[ui] opens` 认 `config` 这一页；`miyu web` 照子命令是 `web` 的那一份找网页软件。程序照第 5 条找。

### MCP 服务（施工 X-2，`mcp.md`「对外的样子」）

```toml
[[mcp]]
name = "github"                                   # 服务名：小写字母开头，只有小写字母、数字、-，最多 32 个
command = ["npx", "-y", "@modelcontextprotocol/server-github"]   # 第一项是程序，后面是参数，不经 shell
env = { GITHUB_TOKEN = { secret = "github" } }    # 可以不写：值是字，或者 { secret = … }、{ env = … }
venues = ["local"]                                # 可以不写：local、private、group 里的几个，不写是只给本机的会话
timeout_ms = 600000                               # 可以不写：一次调用等多久，1000 到 3600000，不写是 600000
```

1. 一段一个服务，照写的先后；同一个包里服务名不重（重了 `bad_mcp`）。扩展包和 `bundle` 能写，别的种类写了 `wrong_kind`。`bundle` 只能写 `[package]`、`[[mcp]]`、`[mascot]`，不说协议（写了 `protocol` 报 `wrong_kind`：带的服务说的是 MCP，不是 Miyu 的协议）。
2. 一个服务一个功能（2026-10-11 项目主人照推荐定，`mcp.md`）：编号 `mcp-<服务名>`，名字是服务名，接在包自己的功能后面（`Manifest::features_of`）；`bundle` 自己不另算一个。两个包带了同名的服务，功能编号撞了，后读到的那一份报 `feature_taken`、整份不收、报在那一段。这个服务的工具名是 `mcp__<服务名>__<工具名>`（X-3 登记），照前缀归它的功能；包自己的工具照包自己的功能算，MCP 服务的功能不算在「只有一个功能」里（`miyu_policy::features::Features::of_tool`）。
3. 列出来：`package.list` 的一项多 `mcp`，`features` 里有每个服务的那一个；看一眼（`preview: true`）多 `mcp`（服务名），`bundle` 没有 `program`；`miyu pkg install` 照它印「MCP 服务 <名字>」。包文件夹里带的技能、脚本（施工 X-13 上）也列：看一眼多 `skills`（技能名）、`scripts`（工具名）、`slash`（斜杠命令模板的名字，施工 X-14 上补）、`personas`、`presets`（编号，施工 P-11 下），开头读得成的才列；读不成的另列在 `skipped`（施工 X-13 补：`file` 是包文件夹里的相对路径，`why` 英文一句）；`miyu pkg install` 照它印「技能 <名字>」「脚本 <名字>」，读不成的印「读不成：<路径>（为什么）」。提供模型驱动的（施工 MD-1）看一眼多 `drivers`（驱动名），`miyu pkg install` 印「模型驱动 <名字>」；驱动在 `[[driver]]` 写了 `hosted` 的（施工 HT-4，设计 71 第三节第 7 条）另带 `hosted`：`{"<驱动名>": ["<工具名>", …]}`，没写的驱动不列、一个都没写的不带这一格（`drivers` 照旧是名字的数组，旧的头读得懂），`miyu pkg install` 在「包含」下面一个驱动一行印「模型驱动 <名字> 会让供应商自己运行：<工具名>、…」（`cli/pkg.md`）；`package.info` 的 `contains` 同样带。
4. 起服务、登记工具、开关随施工 X-3：带了服务的 `bundle` 照扩展的办法开关（只带技能、脚本的没有开关，施工 X-13 上），开关记在同一份 `extensions.json`，没写的关着；`status` 照它带的服务合起来算，`enabled` 照开关（施工 X-3 上，`mcp.md`、`package-pages.md`「开关」）。扩展包带的服务跟着扩展起停（施工 X-3 下）；卸包时服务的缓存、工作目录一起删。

### 吉祥物包（施工 F-7，2026-10-11 项目主人定，终端界面的会话转来）

终端界面的吉祥物做成专门的一种包，在配置页「通用 › 终端界面 › 吉祥物」里换；长相、颜色、小动作都写在模型文件里，格式由终端定（终端的图纸 `tui.md`「吉祥物包」），核心只认它在哪。

```toml
# packages/pudding/package.toml
[package]
name = { zh = "布丁", en = "Pudding" }

[mascot]
model = "mascot.json"   # 包目录 packages/pudding/ 里的相对路径
```

1. **清单**：只带吉祥物的包只能写 `[package]`、`[mascot]`（另可写依赖），`[package]` 里可以写 `icon`；不说协议，写了 `protocol` 报 `wrong_kind`，写了别的表照样 `wrong_kind`。`[mascot]` 只有 `model`、必写，写法同 `[page] dir`：包目录里的相对路径，不许 `..`、开头的 `/`，写错 `bad_mascot_model`。施工 F-8 上补起带程序的包也能多带一张 `[mascot]`：`kind` 照程序那一种，多一格 `mascot`。
2. **列出来**：`package.list` 的一项多 `mascot: {"model"}`，没有 `protocol`。
3. **读模型**：`package.file {"package", "path"}` 对吉祥物包只给 `model` 那一份（`path` 照原样写），照真实路径找，链接出了包目录的不认；别的路径 `file_not_found`。分块、512 KiB 一块照旧。
4. **`miyu check`**：模型文件不在（照真实路径，出了包目录的也算不在）`mascot_missing`，超过 256 KiB `mascot_too_big`，不是 JSON 的对象 `mascot_not_json`，都是错误，写清哪个包、哪个文件。模型里面写得对不对由终端查。
5. **装卸照常**：`package.install`、`package.remove`；开关同别的包（施工 UX-1 补：记在 `extensions.json`，关着的终端不用它）、没有配置项、不拉起程序。终端照配置项 `tui.mascot`（终端的清单 `[settings.mascot]`，填包的编号）挑用哪一个。

### 外观包（施工 F-16，2026-10-21 项目主人定，终端界面的会话转来；TH-1 起能带网页主题，2026-11-02 项目主人定）

终端界面照网页的「皮肤」做一层变量化，叫「主题」：框线、记号、修饰、留白、动效一张表，做成专门的一种包，默认主题也是一个包（终端的图纸 `tui.md`「主题」）。施工 TH-1 起同一种包也能带网页的主题，界面上统称「外观」：一个外观包带终端主题、网页主题，或者两样都带。种类照旧是 `theme`，已有的 `tui-theme-*` 不用改。格式由终端、网页各自定，核心只认它们在哪，同吉祥物包。

```toml
# packages/tui-theme-ascii/package.toml
[package]
name = { zh = "纯字符", en = "ASCII" }

[theme.tui]
file = "theme.json"   # 终端主题：包目录里的相对路径

[theme.web]
dir = "web"           # 网页主题：包目录里的相对目录，里面是一个普通的网页包
```

1. **清单**：外观包只能写 `[package]`、`[theme]`（另可写依赖），`[package]` 里可以写 `icon`；不说协议，写了 `protocol` 报 `wrong_kind`；写了别的表（`[command]`、`[mascot]` 都算）照样 `wrong_kind`：外观包不带吉祥物，别的包也带不了外观。`[theme]` 下只认 `tui`、`web` 两张子表，至少带一样，都没有的报 `missing_key`（`theme.tui / theme.web`）。
   - `[theme.tui]` 只有 `file`、必写，写法同 `[mascot] model`，写错 `bad_theme_file`。
   - `[theme.web]` 只有 `dir`、必写，写法同 `[page] dir`，写错 `bad_theme_dir`。目录里是一个普通的网页包（`manifest.json`、`index.js` 和别的文件），可以带脚本，不设限（2026-11-02 项目主人定）；里面怎么写由网页定、网页查。
   - 分成两样以前的写法 `[theme] file = "…"` 不再认（施工 AUD-3，2026-11-13 项目主人定：还没发版，旧兼容的都去掉；发出去的、装着的主题包都已经是 `[theme.tui]`）：同别的不认识的键，`unknown_key`。
   - 读法在 `miyu-config` 的 `package/theme.rs`，测试 `package/theme/tests.rs`。
2. **列出来**：`package.list`、`package.info` 的一项 `kind` 是 `theme`，多 `theme: {"tui"?: {"file"}, "web"?: {"dir"}}`，带了哪样写哪样，没有 `protocol`；以前顶层的 `theme: {"file"}` 不再给（终端跟着改）。装之前的看一眼多 `theme: true`。`packages` 流推的 `package.changed` 里的那一项同形状。
3. **读主题**：`package.file {"package", "path"}` 对外观包的 `path` 照包目录写：终端主题给 `file` 那一份（照原样比）；网页主题给网页目录下的任何一份普通文件（什么类型都给，分块、512 KiB 一块照旧），目录本身不算。照真实路径找：链接出了包目录的、出了网页目录的（指到包里别处的也算）、不是普通文件的，都 `not_found`；别的路径也 `not_found`。
4. **`miyu check`**：终端主题文件不在 `theme_missing`、超过 256 KiB `theme_too_big`、不是 JSON 的对象 `theme_not_json`，都是错误（同吉祥物，一个函数查，`packages/status.rs` 的 `data_problem`）；网页主题目录不在（照真实路径，出了包目录的、不是目录的也算不在）同样 `theme_missing`。主题里面写得对不对由终端、网页查。
5. **装卸照常**，没有开关、配置项、程序；只带网页主题的包照样装得上。终端照自己的配置项 `tui.look`（填外观包的编号）挑用哪一个，网页照它自己的设置挑。

### 网页部分（施工 WB-2，2026-11-30 项目主人定）

网页界面的设计是全部元素可改、任意位置都能加元素：每个位置都是挂载位，网页包想往哪挂就往哪挂。TH-1 以后只有外观包带得了网页代码（`[theme.web]`），扩展、`bundle` 这些只能交界面块的数据，网页的那套设计用不上（项目主人：「开。不开的话webui的设计就没意义了。」）。施工 WB-2 照 `[theme.web]` 一模一样开一张 `[web]`，外观包以外的种类都能带。

```toml
# packages/clock/package.toml
[package]
name = { zh = "时钟", en = "Clock" }

[web]
dir = "web"           # 包目录里的相对目录，里面是一个普通的网页包
```

1. **清单**：`[web]` 只有 `dir`、必写，写法同 `[page] dir`、`[theme.web] dir`（包目录里的相对目录，不许 `..`、开头的 `/`、`\`、`:`），写错 `bad_web_dir`，别的格 `unknown_key`，没写 `dir` 的 `missing_key`（`web.dir`）。目录里是一个普通的网页包（`manifest.json`、`index.js` 和别的文件），可以带脚本，不设限（同外观包，2026-11-02 项目主人定）；里面怎么写由网页定、网页查。
   - 哪种能写：外观包以外都能（`ui`、`process`、`builtin`、`worker`、`mascot`、`bundle`）。`[web]` 不参与认种类，只带它的包是 `bundle`。外观包写 `[web]` 报 `wrong_kind`：它的网页部分就是网页主题，用 `[theme.web]`，一个包不带两份网页代码。
   - `ui` 包（头本身）也能写：同它能带 `[mascot]`，网页部分是交给网页这个头的数据，核心不跑它、不管哪个头用它；网页头自己的页面照旧在 `[ui] pages_dir`，不用写 `[web]`，写了网页照别的包一样当一个网页包挂。
   - 读法在 `miyu-config` 的 `package/web.rs`，测试 `package/web/tests.rs`。
2. **列出来**：`package.list`、`package.info` 的一项多 `web: {"dir"}`，没带的不出这一格；`packages` 流推的 `package.changed` 里的那一项同形状。装之前的看一眼多 `web: true`。
3. **读文件**：`package.file {"package", "path"}` 的 `path` 照包目录写，在网页目录下的给那一份普通文件（什么类型都给，分块、512 KiB 一块照旧），目录本身不算，同外观包的网页主题那一支（`backstage/file.rs`）。照真实路径找：链接出了包目录的、出了网页目录的（指到包里别处的也算）、不是普通文件的，都 `not_found`。什么种类都先认网页目录：带吉祥物的包模型文件照给，带后台页的包后台页照页目录写照给；后台页里和网页目录同名开头的路径被网页部分盖住，作者别让两样重名。
4. **`miyu check`**：网页目录不在（照真实路径，出了包目录的、不是目录的也算不在）报错误 `web_missing`，写清哪个包、哪个目录（`packages/status.rs` 的 `dir_problems`，同网页主题目录一个函数查）。
5. **打包、收录不用改**：`miyu pkg pack` 打整个包文件夹，软件源收录照 `read` 读清单，`[web]` 是认得的表就过；`provides` 不列网页部分（同外观包、吉祥物）。

### 带的词（施工 RW-1）

`[status_words]` 给运行状态行带词：写法、合法、推送都在 `status-words.md`。和 `[web]` 一样外观包以外都能写、不参与认种类，只带它的包是 `bundle`，能装、能开关；`package.list` 不另出一格。出厂的词就是出厂那一层的包 `status-words`（只有清单），能停用。

### 给别的包带的内容（施工 X-22，设计 `34-表情包.md` 第三节「内容包」）

一个包给另一个包带一个目录的东西（表情包合集、人设卡、主题）：核心不认里面是什么，只管谁给谁带了哪个目录、让被带的那个读得到。

```toml
[content.memes]      # 给哪个包带：键是它的编号
dir = "memes"             # 包目录里的相对目录，写法同 [page] dir
```

1. 只有 `bundle`、扩展包能写；可以写几张，给几个包带。键不是包的编号、不是表、`dir` 不是包目录里的相对目录、少了 `dir` 的整份清单不收（`bad_content`、`missing_key`、`unknown_key`）。被带的包没装的不报错：装上以后它就读得到。
2. 被带的那个包的扩展（核心拉起的）经 `content.list`、`content.read` 读（`protocol.md`），只读得到写明给它的那个目录；不要能力。包自己给自己带的照样列。
3. 核心每重读一次清单（装、卸、升级、装回出厂的包），给它带内容的包前后有一个就给它推 `content.changed`（`{}`）。同版本重装也推（挂在重读上，不挂在列表的推送上）；前后都没有的不推。扩展照 `content.list` 的 `version`、自己记的摘要比，变了的重读。

### 依赖（施工 F-11，设计 `31-软件包.md` 第三节，2026-10-17 接入QQ 的会话要的：附加包靠接入QQ 的 `[export]` 干活）

1. **写法**：`[depends] packages`、`[recommends] packages` 写别的包的编号，什么种类都行；以前的 `workers` 照样认，和 `packages` 读进同一份（同一个编号两边都写了报 `bad_dependency`）。
   - **版本下限**（施工 PK-2，2026-11-05 core1 排）：`packages` 里一项可以写成 `<编号>>=<版本>`（`"onebot>=1.2.0"`），要装着的那一份至少是这一版。只认 `>=` 这一种，前后、中间不许有空格；版本照 semver 2.0.0 写：三段数字、不带前导 0，可带预发布（`-rc.1`）、构建信息（`+build.5`）。别的写法（`=`、`<`、`>`、`~`、两段的 `1.2`、带 `v` 的、空格）报 `bad_dependency`；`workers` 里只认编号，带下限的也报。同一个编号写两次（带不带下限都算）报 `bad_dependency`。不写版本的照旧：装着就行。
   - **怎么比**（`miyu_config::package::Dependency::fits`）：装着的那一份清单写的 `[package] version` 照 semver 2.0.0 第 11 条的先后比，不比下限低的算够：`1.10.0` 比 `1.2.0` 高，预发布的比正式的低（`1.2.0-rc.1` 不够 `1.2.0`），构建信息不算。装着的没写版本、写的不是 semver 的（`r53`、`1.2`）算不够。只在依赖上比；装、升级本身照旧不比大小（降级也照装，设计 31 第三节第 2 条）。
   - **给出去照原样**：`package.list` 的 `depends`、`recommends`，`package.info` 的两格，`data.missing`、`missing`，`miyu check` 的话，索引里的两格都是写的原样（`onebot>=1.2.0`），照 pacman。
2. **装**：`[depends]` 里有没装的、装着的版本不够的（读成了的才算装了，升级时它自己那一份不算）拒绝 `depends_missing`，`data.missing` 是缺的那几个、照写的原样（带下限的是 `onebot>=1.2.0`，施工 PK-2），什么都不留；看一眼（`preview`）、装回卸掉的出厂的、`package.info` 带 `path` 看的同样查。从软件源装的自动补依赖（施工 G-4 上，下面第 7 条）。`[recommends]` 缺了、版本不够的照装。
3. **卸**：别的装着的包依赖它的拒绝 `package_depended`，`data.by` 是依赖它的那几个，照编号（照 pacman）；`package.disable` 关出厂的内置包也走这里。
4. **装着的缺了依赖**（手删了文件、出厂的被卸了、升级以后多依赖了一个；施工 PK-2 起还有依赖的那一个降级了、换成了不够下限的版本）：扩展不拉起（核心起来时、装卸以后照新的清单拉起的那一批都不算它）；`package.list` 的 `status` 是 `depends_missing`、多一格 `missing`；`miyu check` 报 `depends_missing`（错误，说缺谁，带下限的照写的原样：「缺少依赖的软件包：onebot>=1.2.0」）。
5. `package.list` 的每一项另带 `export`（写了 `[export]` 的方法名、总线上的名字）。找挂在自己身上的附加包照 `bus.list`（接进同一个名字的几家，施工 BUS-3补），不用另外登记。
6. **软件源索引里的四格**（施工 IN-1，设计 `49-装包照pacman.md` 第三节第 1 条）：软件源 `index.json` 的每个包多 `recommends`（清单 `[recommends]` 的编号，照写的先后）、`author`、`upstream`（清单 `[package]` 的原样）、`installed`（包文件解开以后所有普通文件的字节数之和；分系统有几份文件的取最大的那份）。收录（`miyu-index`）读清单、解包时算出；没有的不写（`recommends` 空、其余三格 `None` 都不出现在 JSON 里）。以前生成的索引没有这四格，照旧读得进来，读成空；旧的头读新索引时不认识的格子照略过。签名、`index.json` 的写法不变。`depends`、`recommends` 照清单写的原样，带版本下限的照带（`"onebot>=1.2.0"`，施工 PK-2）；读索引时这两格照清单的写法查（编号另合拼文件名的那一份写法），不合的整条丢掉，所以旧的核心读新索引时带下限的那几条看不到（它们本来也读不了那份清单）。`index.json` 的 `version` 照旧是 1、别的格子不变。收录时编号是数据根里保留的名字的（`miyu_config::package::RESERVED`，设计 55 第三节第 3 条）跳过、记一笔「`<文件名>: package id <编号> is reserved in the data root`」、不占编号：官方来源、自建的文件夹都一样（施工 FH-5下）。
7. **从软件源装时的依赖**（施工 G-4 上，PK-2 起照下限挑，端点的 `packages/source/fetch.rs`）：深度优先排，依赖在前。依赖装着、版本够的不动；没装的、装着的不够下限的，照先后（挑中的源、再官方的）找第一个索引里那一版够的，一起装：装着的就是一起升，排在要装的那个前面；哪个源都没有够的、前面已经排进去的那一份不够这一条下限的，拒绝 `depends_missing`（照写的原样）。索引里每个源只列最新的一版，挑不了更早的。看一眼的 `with` 里一起升的照列（编号、要装的版本）；`recommends` 里装着、版本够的不列，索引里那一版不够的也不列。施工 PK-3 上起 `with`、`recommends` 每一项另带从哪来（`source`）、哪个源（`feed`）、要的能力（`capabilities`，照索引，带 `held`）：依赖可以来自不同的源，各写各的（下面「装卸」第 8 条「说清来源和能力」）。
8. **软件源索引里的 `tools`**（施工 PV-1）：每个包另有可选的 `tools`，装上以后模型会多的工具 `[{"name", "title"?, "from"}]`，收录时照 `miyu_source::tools::of` 算：包文件夹 `scripts/` 那一层的普通文件照开头读（`miyu_policy::script::read`，核心登记脚本用的同一份；点开头的、子目录、链接、读不成的不算），`title` 取「显示名称」「Display name」；清单里各功能写明的工具名算 `extension`，没有 `title`；MCP 的、要跑起来才知道的不列；照名字排、同名的留一个。没有的不写，索引照旧是 `version` 1，以前的索引读成空的，旧客户端照略过。`package.info` 三条路都带这一格（`protocol.md`）。
9. **软件源索引里的 `license`**（施工 PV-3）：每个包另有可选的 `license`，清单 `[package] license` 的原样（读清单时已去掉前后空白）；没写的不写，索引照旧是 `version` 1，以前的索引读成没有，旧客户端照略过。`package.info` 没装的那一份、`package.search` 每一行照它带。
10. **软件源索引里的 `hosted`**（施工 RB-1，同 HT-4 装包预览的那一格）：每个包另有可选的 `hosted`，模型驱动会让供应商自己跑的工具 `{"<驱动名>": ["<工具名>", …]}`，收录时照清单 `[[driver]] hosted` 原样写，没写 `hosted` 的驱动不列，一个都没写的不写这一格；索引照旧是 `version` 1，以前的索引读成空的，旧客户端照略过。从软件源装之前看一眼、`package.info` 没装的那一份照它带 `hosted`（`protocol.md`），`miyu pkg install` 的确认屏、`miyu pkg info` 的「提供」照它印「模型驱动 <名字> 会让供应商自己运行：…」（`cli/pkg.md`）；以前的索引没有的照旧不印。
11. **软件源索引里的 `systems`**（施工 PL-2）：每个包另有可选的 `systems`，清单 `[package] systems` 的原样；没写的不写，索引照旧是 `version` 1，以前的索引读成空的（哪种都支持），旧客户端照略过。见下面「支持的系统」。
12. **软件源索引里的 `miyu`**（施工 FX-7）：每个包另有可选的 `miyu`，清单 `[package] miyu` 的原样（这个包最低要哪一版 Miyu，下面「问题的代码」`needs_newer_miyu`）；没写的不写，索引照旧是 `version` 1，以前的索引读成没有，旧客户端照略过。升级的盘点照它把正在跑的这一版比不过的放进 `needs_newer_miyu`、不算能升的（`protocol.md`「`package.upgrades`、`package.upgrade`」）：不然要先下载、解开才知道装不上，整次升级失败，别的包也没升。写法读不成的照没写。软件源要用这一版以后的 `miyu-index` 重新生成索引才有这一格，没有时照旧算能升，装的时候照旧报 `needs_newer_miyu`。
13. **收录不重复下载，下载次数不算收录**（施工 DL-4，设计 `54-下载量和排序.md` 第六节，`miyu_source::collect::reuse`、`miyu_source::stats::Offsets`）：GitHub 把收录下载包文件也算进 `download_count`。`miyu-index build` 先读输出目录里上一份的 `index.json`、`collect.json` 和图标，一个仓库最新发布里的每个 `.miyu` 都在上一份索引里（同一个下载地址、同一个来源）而且没变（大小一样，资产的 `digest` 和索引的 `sha256` 一样，没有 `digest` 的照 `collect.json` 的资产 `id`、`size`、`updated_at`），对上的条目的文件也都还在的，整个仓库照上一份沿用、不下载；来源、官方照这一趟，编号归谁、拉黑照旧每趟重判。`collect.json`（`version` 1、`collector` 是 `miyu-index` 程序文件的 SHA-256、`files` 下载地址到三样标识）和索引放在一处、不签名；收录程序换了的那一趟全下。下载的包文件边收边写盘、顺带算 SHA-256（`Fetch::save`，C2），超过 2 GiB 的当场停下、删掉半截，下下来的和资产的 `digest` 对不上的不收；自建软件源从文件夹收照原文件边读边算；解开本来就是边读边解。官方仓库的 `.miyu` 旁边有元数据文件 `<包文件名>.json`（`miyu pkg pack` 写，`miyu_source::collect::meta`）的只下载它，哈希、大小和资产的 `digest`、`size`、读法版本、文件名、保留编号、图标都对得上就照它写条目，不合的记一笔退回下载；社区的照旧下载现读、和元数据比，读法版本一样而内容不一样的整个仓库不收。印 `downloaded N files, reused M, read K from metadata`。规则目录里的 `download-offsets.toml`（来源仓库一张表，发布文件名到要减的次数）让 `--github` 求和时照减，同名的先加后减、减到 0 为止，写错的整趟报错；`stats.json` 多一格 `offsets`（扣减表的指纹，没有表的不写），和这一趟的表不一样的清掉旧天数从头攒。索引的形状不变。

### 支持的系统（施工 PL-2，项目主人 2026-11-17 定「默认藏，可打开看」）

清单 `[package] systems` 说作者支持哪几种操作系统（`linux`、`macos`、`windows`），`targets` 说带了本机程序的包有哪几种包文件（操作系统加处理器）：两回事，前者不带程序的脚本、扩展也能写（例如没做 Windows 适配的写 `["linux", "macos"]`）。「平台」在清单里说的是通讯平台，这里叫「系统」。

1. **本机支不支持**（`miyu_config::package::fits_here`，索引那一头 `miyu_source::index::Entry::fits_here`）：写了 `systems` 的要有本机的系统；写了 `targets` 的（索引里是 `files[].target`）要有本机这一种。没写 `systems` 的就照 `targets` 推，两样都没写的哪里都支持。本机认不出的（不在那几种里的），写了就不支持。照索引就算得出来，不用下载包文件。
2. **列表**：`package.search`（`miyu pkg search`、头的软件源列表、她的 `package` 工具都照它）默认不列不支持本机的包；配置 `packages.other_systems`（「其他系统的软件包」，布尔，默认关，「软件包」页「软件源」那一组）开着的照列，那一行带 `unsupported: true`，`miyu pkg search` 接「（不支持当前系统）」。`package.info` 查软件源的那一份不支持的带 `unsupported: true`。推荐的包不支持本机的不提（照旧挑不出文件）。
3. **装**：从软件源装（`miyu pkg install`、协议 `package.install {"source"}`、升级）照索引先拒 `wrong_target`，不下载；从文件夹、包文件装照清单拒 `wrong_target`。给人看的话「不支持当前系统。」/「Not supported on this system.」。
4. 名字照 UX-1 的命名规矩（`config.md`「命名的规矩」）：开关的名字不带「不」「隐藏」，所以叫「其他系统的软件包」，说明里写清是不支持本机系统的那些。

### 本地库（施工 F-8 中上，设计 `31-软件包.md` 第四节）

照 pacman 的 `local/`（`miyu_store::packages::local`，端点的 `packages/local.rs`）：

1. **在哪**：`<数据根>/var/lib/packages/<编号>/`。点开头：和包自己放状态的 `var/lib/<编号>/` 在同一层，编号不会撞上（设计 31 原来写的 `local/` 会撞上编号叫 `local` 的包）。
2. **记什么**：`desc` 是一个 JSON 对象（`id`、`version` 写了的才有、`installed` 装的时刻、`source` 从哪装的、`size` 总字节数、从软件源装的另有 `origin` 来源仓库（施工 G-4 上，升级照它判断）、非官方源的名字 `feed`（施工 U23 下下）；施工 PK-3 上起两格随装一起记，装之前照旧的这两格判断前面批过的能力接不接着用，「装卸」第 9 条；是怎么来的 `kind`（施工 PK-6，`official`、`community`、`file`，照装的时候看一眼的 `source` 记，没有的不写）；经官方源升级出厂组件装上的另有 `managed_overlay: true`（施工 IR-2，别的不写）；`files` 一个文件一行 `<SHA-256> <字节数> <相对包目录的路径>`，路径用 `/` 分开、照路径排、放最后（带空格也认得）。写的时候整份先写进 `.<编号>.new` 再换上。
3. **什么时候写**：装成、升级成的照装好的包目录现算一份，记不成的记一行 `WARN package not recorded`、装照算成；卸掉的删掉那一份。核心起来读清单时，装上的读成了、还没记的补一份（`source` 是空的），记 `INFO package recorded`。接着没记 `kind` 的推一次、写回（施工 PK-6，`miyu-endpoint` 的 `local::infer`）：有来源仓库、有 `feed` 的算社区；有来源仓库、没 `feed` 的照本机存的官方索引（读一次、验一次签名）里编号、来源仓库都对得上的那一条认官方、社区；没来源仓库、记了路径的算本机文件；推不出来的不写，下次起来再推，协议上是 `unknown`。写回只换 `desc`，先写 `.desc.new` 再换上，记 `INFO package kind inferred`。出厂的、系统加装的（施工 SD-1）不进本地库（归系统的包管理器）。
4. **答什么**：`package.info`、`package.files`（`protocol.md`），装上的照本地库（没记的现算），出厂的照现在的文件现算。`package.info` 另照清单答名字、说明、许可证（施工 PV-3）、依赖、推荐、带了什么（`contains`，同装之前看一眼的「包含」；施工 CM-1 起不叫 `provides`，`provides` 只是软件源索引那一种形状）、要的能力，照装着的包答「被依赖」（`required_by`），从软件源装的答来源仓库（施工 IN-2，设计 `49-装包照pacman.md`）；没装的照软件源答（端点的 `packages/source/look.rs`：同从软件源装的找法，先拿索引、照先后找各个源，找到第一个就用，文件挑本机能用的那一份），照 pacman 的 `-Qi`、`-Si`。写 `path` 的（施工 IN-4，端点的 `packages/file_info.rs`）看本机一个包目录、包文件，照 pacman 的 `-Qip`：拿装卸那把锁，包文件先解进暂存处（`packages/archive.rs`，用完就删），照看一眼的 `preview::looked` 查（写错的、撞了的、缺依赖的照真装拒），再照清单补名字、说明、作者、上游、许可证（施工 PV-3）、依赖、推荐，带了什么收进 `contains`，交回的样子同装着的那一份、`from` 是 `file`。
5. **查**（施工 F-8 中下，端点的 `packages/verify.rs`）：`package.owns` 照真实的位置看路径在哪个包的目录里、本地库里记没记；`package.check` 照本地库比：改了的（哈希不一样）、少了的、多出来的（包自己运行时写的也算，只是提示）。认的那一份是系统加装的（施工 SD-1）不比哈希、文件归系统的包管理器：那一项多 `"layer": "distro"`，清单读不成的写 `manifest`（问题的代码或 `unreadable`），读成了的 `[command]`、`[worker]` 写的程序不在包文件夹 `bin/` 的进 `missing`（`bin/<程序>`，Windows 上带 `.exe`）；被盖住的不查。`miyu check` 不写文件时也报：改了的 `files_modified`、少了的 `files_missing`，各一条警告，`detail` 是几个，写在那个包的清单上。

### 装卸（施工 F-5 上，设计 `30-插件框架.md` 第九节）

1. **只动装上的那一层**（`miyu_store::packages::install`，`packages/`）：装是把整个包目录拷成 `<编号>/`（施工 F-8 上），链接照它指的拷；每一项的真实位置落在数据根里、又不在包目录自己里面的（指到密钥文件的链接，指到家目录这类包住数据根的目录的链接），整个不装、报 `internal_error`、运行日志写是哪一项（施工 AU-008：照它指的拷会把数据根里的东西变成 `opt/` 里的普通文件，模型、关起来的会话照技能文件夹读得到）；先拷到点开头的暂存处（`.<编号>.new`）再换进去，原来就有的先挪到点开头的备份处（`.<编号>.old`），装成了删备份、装不成放回去；换进去那一下改名失败的，当场把备份放回去（施工 AE-7）。卸装上的是删掉这个包目录。卸出厂的、系统加装的（施工 SD-1）是在 `etc/removed/` 记一笔 `<编号>`（空文件，像 systemd 的 mask），资源目录、系统加装那一处的文件不动（文件归系统的包管理器，命令行照回应的 `layer` 说一句）；装回来是删掉这一笔。记号照编号记：这个编号出厂的、系统加装的都不算装了。
   - **起来时收拾**（施工 AE-7，发布前第二轮审查 R2-4）：两次改名之间核心被杀，`<编号>/` 没了、原来那一份还在 `.<编号>.old`。核心起来时、读清单之前（`core.md`「起来的先后」第 5 步）照 `install::recover` 收拾 `packages/`：这时没有在装的，名字是 `.<编号>.old`、`.<编号>.new`（编号照人格、预设的写法）的都是上一次剩下的。`<编号>/` 不在、`.<编号>.old` 在的放回去，记一行 `WARN half-done package upgrade put back package=<编号>`；别的删掉；放不回去、删不掉的记一行 `WARN package leftover kept`，不耽误起来。别的名字一个都不碰。
2. **当场生效**：装、卸以后照两层重读、标没编进来的内置包、认配置项撞没撞，换掉核心手里的那一份（`Core::reload_packages`）。`package.list`、预设的功能、新开的会话、开着的会话下一个回合都照新的。内置包的工具照 `Builtins` 端口（`miyu-core` 装上）重新要，新装上的换进工具目录、卸掉的拿掉并记下随包卸掉了（施工 F-5 中，`Catalog::placing`、`removing`）：用过它的会话工具面不变、调到时报「已卸载」，开着的会话下一个回合拿到新装上的包的工具。查询记着属于哪个包，包没装的当没有（`unknown_method`）。扩展进程照装卸前后的清单停下、拉起、升级了的重起，经提供者登记的工具随包卸掉的同样报「已卸载」（施工 F-5 下，`extensions.md`「怎么走」第 7 条）；卸是先停用着它的再删文件（施工 F-5 补）。配置项照新的清单当场换（「配置项」第 2 条，施工 F-5 补）。人格记忆装没装最先照新的清单设（`Memory::set_installed`，施工 R-10，`memory.md` 第十一条）：开着的会话照它交不交摘要、抽不抽。本机的向量模型照新的清单当场换（`Builtins::embed` 拼、`Vectors::replace_local` 换，一样的不动，施工 F-5 再补）。这几样走同一个入口（`Core::switch_packages`）：卸包、升级在动文件以前照去掉它的清单换一遍，删不成、换不成的照原来的换回来。
3. **装之前查**：路径要是绝对的包目录（文件夹名就是编号），或者包目录里的 `package.toml`（施工 F-8 上）；照规矩读得成；编号不和出厂的撞（只有 `package.upgrade` 把出厂组件升成受管覆盖副本的那一步不查，施工 IR-7：`Arrival::managed_overlay` 交到 `folder::source`，人自己从文件夹、包文件装的照旧 `package_exists`）；关起来的会话装不了（`packages/may_manage.rs`）；带的名字不和装着的别的包撞，撞了的报 `package_conflict`、什么都不动（施工 F-8 六补，下面「冲突」）。拷进去以后照两层重读一遍，这一份还是读坏了的、是核心没编进来的内置包的，撤回（原来那一份放回去）、报 `package_invalid`。
4. **卸之前查**：没装的 `unknown_package`（施工 BS-1 上中起没有必需的包，`package_required` 去掉了）；没装、但还留着设置项或配置目录、带了 `purge` 的除外（第 7 条「配置里的设置项也默认留下」）。
5. **卸掉的出厂的、系统加装的**（施工 SD-1 加系统加装的）：读的时候不算装了（`Packages::read`）；`package.list` 照样列它，带 `removed: true`（`Packages::read_removed`，同一个编号两层都有的列盖得住的那一份），好让头给人装回来：`package.install` 只写编号的照装回走（施工 SD-1补：原来只认出厂的编号，系统加装的被当成软件源里的包、报不存在），看一眼、查冲突都照装回来的那一份。这两层的编号没卸过的，只写编号装（看一眼、真装，她的 `package` 工具也一样）拒 `already_installed`，`data.layer` 是装着的那一份在哪一层（施工 PK-13：原来报 `unknown_package`，装着的包被说成不存在）。`package.remove` 的回应多一格 `layer`（卸的是哪一层的）。
6. 装、卸一次只做一件；只给本机的人用，扩展进程调回 `local_only`；做成了记一行运行日志 `INFO package installed`、`package removed`、`package restored`。
7. **卸就是清干净**（施工 F-8 中下补，设计 31 第三节第 3 条）：换下清单以后，配置里这个包清单列的项照原文删掉（施工 PK-5补起只有 `purge` 的删，见下面；`miyu_config::edit` 的 `Unset`，空了的表头一起删，注释、别的项不动），走 `config.set` 那一条写盘、记日志、推 `config.changed`，改的人记成主人（端点的 `config/forget.rs`）；包的状态目录 `var/lib/<编号>/` 整个删掉（各层它的 `<编号>/` 照 `DataRoot::package_places` 一样整个删，只有配置目录除外，见下一段）；它带的 MCP 服务的目录缓存 `var/cache/mcp/<服务名>.json`、工作目录 `var/lib/mcp/<服务名>/` 一起删（施工 X-3 下）；它带的脚本的状态目录 `root/state/scripts/*/<编号>/` 一起删（施工 X-44）；它自己存过哪些 blob 的那一份 `var/lib/blob-grants/<编号>` 一起删（施工 BG-1，blob 本身不删）；装上的包从软件源下的、装着的那一版的包文件 `var/cache/packages/downloads/<编号>-<版本>[-<系统>].miyu` 一起删（施工 BO-1，端点的 `packages/source/clean.rs` 的 `forget`：卸了的包留着几十兆的包文件没有用处；它别的版本、别的包的包文件照旧留到 `package.clean`，出厂的、系统加装的、从本机文件装的没有下过，什么都不删）。装上的、出厂的都一样，重装回来从头设。不碰的：密钥文件（一条密钥可能别处也在引用）、项目目录里的 `.miyu/config.toml`、群里的会话（是人的数据，施工 SU-4 中起在主人名下）。写不进、删不掉的记一行 `WARN`，卸照算成。 开关的文件 `system/extensions.json` 里它开没开、批过的能力也删掉（施工 F-8 五补）：装回来从头开、从头批，不会一装上就照以前的开关起来。
   - **配置目录默认留下**（施工 PK-5，2026-11-05 项目主人定：照 pacman）：`etc/<编号>/`（`MIYU_CONFIG_DIR`，照 `DataRoot::package_config`）是给人改的，卸包不删、原样留下，重装同编号照旧读（装包不碰它）；`package.remove` 带 `purge: true` 的才连它一起删（`remove_dir_all`，不跟符号链接：本身是链接的只删链接）。留下的是空目录的（拉起扩展前各处都建好，没写过东西的也在）删掉，不留空目录；是链接的、不空的不动。写组名的卸也收 `purge`、传给组里每个包。`package.disable` 关出厂的、删人格连包卸、她的工具卸的一律不 `purge`（她的工具不收这一格）。留下的目录不算装着：`package.list` 只照包文件夹列，`miyu check` 只查清单、配置文件，都不看 `etc/<编号>/`。
   - **配置里的设置项也默认留下**（施工 PK-5补，2026-11-05 项目主人改了推荐：照 pacman）：系统配置 `etc/config.toml` 里这个包的设置项（清单列的、写了的）卸包不删、原样留着，`purge: true` 的才删（上面那一套，`config/forget.rs`）。留下的不生效（键不在配置清单里，不进最终值）、不报不认识，重装同编号照原样生效（配置清单换回来，照手里的字重新认）。
     - **记谁留下的**：出厂的、系统加装的包卸了清单还在，前缀照它（`Packages::read_removed`，声明了设置项的才算）。你装的包卸了整个文件夹都没了：不带 `purge` 卸、配置里真写了它的设置的，记一份 `etc/leftover/<编号>.toml`（`DataRoot::leftover_settings`，一行 `prefix = "<前缀>"`；`miyu_store::packages::settings_left`）。下面一层（系统加装的、出厂的）有同编号的（被它盖住的，施工 SD-1）不记：卸了那一份顶上来，照它的清单认。`purge` 的、重装同编号的删掉这一份；读不懂的当前缀就是编号。`leftover` 跟着成了保留的编号。
     - **读配置时怎么认、怎么跳过**（端点的 `config/left.rs`、`packages/settings_left.rs`）：配置服务手里有一份「前缀 → 留下它的包」：卸掉的出厂、系统加装的包加 `etc/leftover/` 记的，这时装着的编号不算。核心起来时算好交进来（`Config::load_leaving`），装卸以后同配置清单一起换（`Core::reload_packages` → `refit`）。解析照旧；解析出的 `unknown_key` 里，键的第一段是留下的前缀的拿掉，记到这份文件的 `leftover`：不进 `config.get`、`config.changed` 的问题，不进起来时 `WARN config problems` 的计数。别的不认识的键照报；前缀被这时装着的包占着的照那个包的项认。重装的清单换了前缀的以新清单为准，旧前缀下的照不认识报。
     - **`miyu check`**（`check/left.rs`）：照拿掉的一个包一条警告 `settings_left`（`kind: "config"`、`file: "etc/config.toml"`，不带行列）：「有 N 项是已经卸载的 <编号> 留下的设置：重装 <编号> 后它们会原样生效；不需要的话用 miyu pkg remove <编号> --purge 删掉」（`config/settings-left`，英文一项的说单数）。用警告：头把不是警告的都算错误。
     - **没装的也能 `purge`**（2026-11-05 core1 定）：`package.remove {"package", "purge": true}` 对着没装、但还留着配置里的设置项、`etc/<编号>/` 或 `etc/leftover/<编号>.toml` 的编号，只删这三样（`etc/removed/` 不动：卸掉的出厂包照旧卸着），`preview` 的照常说一遍（`{package, settings, config}`）。不带 `purge` 的、什么都没留的照旧 `unknown_package`。
8. **先看一眼**（施工 F-8 下补，端点的 `packages/preview.rs`）：`package.install`、`package.remove` 带 `preview: true` 的照真做之前查的那几样查一遍（装、看一眼共用 `manage.rs` 的 `source`，卸、看一眼共用 `removable`），交回要做什么（`protocol.md`），文件、配置、清单一样都不动；和装卸一样排队（拿同一把锁），看到的是前一件做完的样子。命令行照它印一份、问一句（`cli/pkg.md`）。
   - **卸的说清状态目录**（施工 PK-4，2026-11-05 core1 排：迁移程序把人的数据放进了状态目录）：`package.remove` 看一眼的 `state` 是 `{path, size}`，`path` 是状态目录 `var/lib/<编号>/` 的位置（照 `DataRoot::package_state`），`size` 是底下普通文件的字节数之和；不在的（是普通文件的也算不在）不写这一格。量的时候不跟符号链接：状态目录自己是链接的，卸的时候只删链接、指到的不动，算 0；底下的链接不算、不进去；读不了的子目录、文件跳过。要走一遍目录，放在阻塞线程里。以前这一格是 `true`/`false`（有没有状态目录），命令行照旧认 `true`。
   - **卸的说清配置目录**（施工 PK-5）：`package.remove` 看一眼的回应多 `config: {path?, kept, settings?}`，`path` 照 `DataRoot::package_config`，`kept` 是 `!purge`（看一眼也带 `purge`）。配置目录不在的、空的、是普通文件的不写 `path`（`purge` 的也一样：没东西可留、可删）；本身是链接的照写。和状态目录在同一个阻塞线程里看。
   - **卸的说清设置项**（施工 PK-5补）：`config` 里的 `settings` 是配置里写了的它的设置项有几项，0 的不写；`path`、`settings` 都没有的整格不写。顶上的 `settings`（键的列表）照旧是「一并删掉的配置项」：只有 `purge` 的列，不 `purge` 的是 `[]`，没跟着改的头不会说成删掉。
   - **说清来源和能力**（施工 PK-3 上，设计 `61-装包说清来源和能力.md` 第二节，端点的 `packages/source/glance.rs`、`preview.rs`、`notice.rs`）：`package.install` 看一眼的 `source` 是这个包从哪来：从软件源装的 `official`（条目的 `official` 是真、又是官方那个源）、`community`（官方源里社区收录的，配置里自己加的源里的一律算社区：加源是信那把钥匙，包里的东西还是没人审过），从本机包文件夹、包文件装的 `file`（从软件源缓存里拿 `.miyu` 手装的也是：核心看不出它原来是哪一条），装回的 `shipped`、`distro`（照装回来那一份的层）。原来那一格源的名字改叫 `feed`，和本地库 `desc` 同名，从软件源装的都写（官方的写 `official`）。能力的名字、说明只用核心的字（`extensions/capabilities/<编号>`），作者不能写自己的说法；这一刻批过、装完照旧留着的标 `held: true`（只在来路没变时有，第 9 条）。社区的、本机文件的另给 `notice`：一句一个字符串，照连接的语言挑好：社区的「这是社区软件包，未经官方审核，可能存在风险。」（几个包的写出是哪几个：「weather 是社区软件包，未经官方审核，可能存在风险。」，`packages/notice/unreviewed`、`…/named`），本机文件的「这个软件包来自本机文件，未经官方审核，可能存在风险。」（「kit 来自本机文件，……」，`packages/notice/file`、`…/named`：本机文件不是社区收录的，不叫社区包），两样都有的先社区后本机文件各一句（施工 CM-1，2026-11-12 项目主人定字；原来带程序、MCP 服务、脚本的另一句「不在沙盒里」去掉：扩展沙盒（设计 62）暂缓，现在没有那层沙盒）；推荐的另给 `recommends_notice`。`package.upgrade` 看一眼同样带（照从软件源装那一条一个一个看），另多一起装的新依赖 `with`。

9. **装的时候批能力**（施工 PK-3 上，设计 `61-装包说清来源和能力.md` 第四节，端点的 `packages/approve.rs`）：`package.install`、`package.upgrade` 的 `approve`（`{编号: [能力…]}`）是这一次装上的每个包各批哪几样。能力名不是能力表里的（`Capability::ALL`）、编号写法不对的 `bad_params`；清单没声明的、编号不是这一次装的不理；不写的照旧装上不批。`from_path` 拷文件之前读出本地库旧的 `desc`；拷进去、重读通过、本地库记好以后，在 `switch_packages` 拉起扩展**之前**拿扩展开关那把锁（`one_at_a_time`）读、改、写 `extensions.json` 的 `approved`：「接着用 = 来路没变时旧的 `approved[编号]`，不然空的；新的 = (接着用 ∪ `approve[编号]`) ∩ 这一份清单声明的」，照名字排、不重，空的不写，没变的不写。来路没变是装之前 `desc` 记的和这一次一样都是从软件源装的、`feed`、`origin` 都一样；本机文件装的、换了源的、换了来源仓库的、本地库没记的都算变了。所以 `start = "always"` 的带着批准装上就当场拉起，清单不再要的从 `approved` 里去掉、以后加回来要重新批。从软件源装的把 `feed`、`origin` 交给 `from_path`，跟本地库一起记（原来装完另补 `set_origin`）。装不成、撤回的不写；写不进的记一行 `WARN extension approval not recorded`，装照算成，这个包照旧停在「要批准」，打开时再批。装回出厂的、系统加装的不经这里，不写（出厂的算全批过，`login.page`、`provider.key` 除外，施工 LP-1、PK-1；系统加装的照旧打开时批，设计 61 定了的 8）。打开时批（`extension.enable`、`package.enable` 的 `approve`）照旧留着当兜底，也照这个算法记。不做撤销入口：卸掉就是撤销（定了的 7）。

### 工具说明的参数写法（施工 FX-10，2026-11-20 项目主人定「工具的参数写法要各家都收」）

一件工具的参数格式里有一处某家模型供应商不收的写法，那一家会拒绝整个请求，不只是这件工具用不了：接入通讯平台的 `qq_activity_ranking` 写了 `"days": {"type": "integer", "enum": [1, 7, 30]}`，用 Antigravity（Gemini）时每一轮都被拒。

1. **查什么**（`miyu_tool::portable`）：`enum` 写在不是字符串的类型上（`integer`、`number`、`boolean`），或者 `enum` 里有不是字符串的值。只走 schema 的位置（`properties` 的每个值、`items`、`additionalProperties`、`anyOf`、`oneOf`、`allOf` 的每一项）。位置照 JSON Pointer 写，例如 `/properties/days`。
2. **查哪里**：包文件夹里每一份 `tools/<名字>.json`、里面有 `parameters` 的（同 `miyu_tool::load::spec_in` 读的写法，自己带着工具说明的扩展照它放），不跟符号链接；读不了、不是 JSON 的跳过。扩展运行时经 `provide` 交的工具照收，参数格式有这种写法的一件记一行运行日志 `WARN tool not portable`（`tool` 工具名、`at` 几处用逗号连起来，施工 FX-10，2026-11-21 主会话审时加）；读缓存再登记时同样记。
3. **打包**（`miyu pkg pack`）：有一处就无法打包，说是哪一份、哪几处、怎么改。
4. **装包**（`package.install` 的 `path`、`source`，`from_path` 装好以后）：照装，回应多一格 `warnings`：`[{"code": "tool_not_portable", "level": "warning", "message"}]`，一份一条；命令行在标准错误上一条一句。没有的不带这一格。
5. **`miyu check`**：读成了的每个包照第 2 条查，一份一条警告 `tool_not_portable`，说法 `core/human` 的 `package-problems/tool_not_portable`，字段 `detail` 是「那一份 那几处」。
6. 出厂的工具说明（`resources/` 下每一份 `tools/<名字>.json`）由 `miyu-tool` 的单元测试照第 1 条严格查，核心自己写错了照样红。

各家官方文档里别的不收的写法（2026-11-21 查的，只拦第 1 条，别的不拦）：

| 写法 | 谁不收 | 为什么不拦 |
|---|---|---|
| 不是字符串的 `enum` | Gemini 的函数声明 `parameters`（OpenAPI 的 Schema，`enum`：「Possible values of the element of Type.STRING with enum format」） | 拦（上面第 1 条） |
| `additionalProperties`、`const`、`oneOf`、`allOf`、`$ref`、`$defs`、`patternProperties`、`type` 写成数组 | Gemini 的 `parameters` 只认 `type`、`format`、`title`、`description`、`nullable`、`enum`、`items`、`maxItems`、`minItems`、`properties`、`required`、`minProperties`、`maxProperties`、`minimum`、`maximum`、`minLength`、`maxLength`、`pattern`、`example`、`anyOf`、`propertyOrdering`、`default` | 驱动发请求时剔掉认不得的键就行（Antigravity 那个扩展已经这样做）；`enum` 剔掉会改了参数的意思，所以只拦它 |
| `allOf`、`not`、`if`/`then`/`else`、`dependentRequired`、`dependentSchemas`；对象要写 `additionalProperties: false`、全部字段必填 | OpenAI 的严格模式（Structured Outputs） | Miyu 发工具不开严格模式 |
| `oneOf`、`not`、数字和字符串的上下限、`additionalProperties` 不是 `false` | Anthropic 的严格模式（strict tool use） | 同上，不开严格模式 |

出处：Gemini API 参考 `FunctionDeclaration` 的 Schema；OpenAI「Structured Outputs」的 Supported schemas；Anthropic「Structured outputs」的 JSON Schema limitations。

### 冲突（施工 F-8 六补，设计 `31-软件包.md` 第四节最后两条、定了的 I、J）

1. **查什么**：一个包占的名字（`miyu_store::packages::conflicts`）：`[command]` 的子命令名（加了几个的每个都算，施工 F-13）；功能（`Manifest::features_of`）的编号，MCP 服务的那一个算服务名；功能下列的工具名、`scripts/` 里脚本的工具名；`skills/` 里的技能名；`kb/` 里库的编号；`commands/` 里斜杠命令模板的名字（施工 X-14 上补，`slash.md`）、清单 `[[slash]]` 声明的命令名（施工 X-14 下，和模板一个名字空间）、`[[widget]]` 整页的命令名（施工 X-15 上，同一个名字空间）；`personas/` 里人格的编号、`presets/` 里预设的编号（施工 P-11 下）；前缀（`Manifest::prefix_of`，没写的照包编号，施工 PN-1）。十样各算各的：技能 `notes` 和库 `notes` 不算撞。
   人格、预设还和出厂、你那一层有的比（施工 P-11 下，设计 31 第十节第 4 条）：撞了的写 `layer` 不写 `package`；这个包以前卸掉时留下的改动（`var/lib/packages/leftovers.json`）、升级时装着的这一份已经带着的不算。卸包时它带的人格、预设在你那一层有改动的记进 `.leftovers.json`，重装它划掉；`miyu check` 对包没装着、改动还在的报 `persona_left`、`preset_left` 警告（`file` 是那一份改动）。
2. **跟谁比**：两层里清单读成了的、编号不是它的包；斜杠命令模板另和核心内置的命令名、别名比（`Commands::reserved`，记在拥有它的包上：记忆的 `base-memory`，循环的 `base-loop`；`/clear`、`/stop`、`/workspace` 是核心自带的，撞了写 `core: true`，施工 BS-1 下下；拥有它的包自己不算，装回人格记忆不和 `/remember` 撞；包没装的命令不比，名字空出来）。升级同一个包不和自己比；读坏了的、卸掉的出厂的不比；你自己放的技能、脚本、MCP 服务不比（自己的赢，设计 31 第五节第 3 条）。
3. **什么时候**：`package.install` 从路径装、装回出厂的，在读清单、比编号以后，动文件以前；`preview: true` 一样查。撞了的报 `package_conflict`，`data.conflicts` 一处一条 `{"kind", "name", "package"}`（`kind` 是 `command`、`feature`、`tool`、`skill`、`mcp`、`knowledge`、`slash`（斜杠命令模板，施工 X-14 上补）、`persona`、`preset`、`prefix`（施工 PN-1）、`bus`（施工 BUS-1，设计 67：两家都 `provides` 同一个名字，或者一家 `provides`、一家 `plugs` 同一个名字；几家都 `plugs` 不算）），照哪一样、名字、包排（`protocol.md`）。查要读包文件夹里的技能、脚本、库，放在阻塞线程里。
4. **以前**：装完重读清单才认，谁先到照编号算：编号排在前的新包装得上，被判撞了的是装着的那个，悄悄失效。现在新来的让。
5. **读的时候**：撞得上的只剩核心升级后出厂的新带了同名的（定了的 J）：出厂的先于装上的，同一层照编号。子命令、功能、前缀撞了的装上的那一份整份不收（`command_taken`、`feature_taken`、`prefix_taken`）；技能、脚本、知识库跳过装上的那一份，技能、脚本 `miyu check` 报被谁盖住（`skills.md`）。

### 出错

| 代码 | 什么时候 |
|---|---|
| `syntax` | 读不成 TOML |
| `unknown_table`、`not_a_table`、`unknown_key` | 不认识的表、该是表的不是表、表里不认识的键 |
| `missing_key` | 少了 `[package]`、程序表和 `[mascot]` 都没有（施工 F-8 上补）、`protocol`、`name`、`[command]` 的三格；功能的 `name`、`[connection] platform`、小程序的 `[worker]`、`program`（施工 F-1；少了 `[worker]` 的整份，没有行号）；`[theme]` 下 `tui`、`web` 都没有（施工 TH-1） |
| `wrong_kind` | 写了这种包不能写的表（「格式」那张表）；`groups` 写在不是内置包的清单里（施工 BS-1 上中；原来的 `required` 同理，现在写了是 `unknown_key`） |
| `bad_group` | `[package] groups` 里的组名写法不对、重复了（施工 BS-1 上中） |
| `needs_command` | `[process]`、`[check]` 没有 `[command]` |
| `two_programs`、`bad_protocol`、`bad_start` | 程序表 `[ui]`、`[process]`、`[builtin]`、`[worker]` 写了不止一张（施工 F-8 上补，原来的 `bad_kind` 去掉）；`protocol` 不是两个非负整数、最低不大于最高；`start` 不是 `manual`、`always` |
| `not_text`、`not_texts` | `version` 不是字；`args` 不是字的数组 |
| `not_phrases`、`unknown_language`、`empty_phrase` | 「语言到一句话」那一格写错 |
| `bad_command_name`、`bad_program`、`bad_page`、`bad_pages_dir` | 子命令名、程序名、页名、页面目录的写法不对（`pages_dir` 不能是绝对路径、带 `..`、`\`、`:`） |
| `command_taken` | 子命令名被先读到的占了（照盖的先后，施工 SD-1）；原来的 `duplicate`（两层同编号）施工 SD-1 去掉了，同编号改成上面一层盖住下面的，不算错（上面「三层怎么认」） |
| `bad_setting_name`、`bad_type`、`bad_element`、`bad_default`、`bad_choices`、`bad_range`、`bad_layers`、`bad_applies`、`not_bool` | 配置项写错：名字、类型、列表的元素（写错、写成 `list`、不是字，施工 9-1 补）、默认值、选项、范围、几层、什么时候生效、`hidden`（施工 9-1 下） |
| `bad_shown_when` | 组的 `shown_when` 写错了：不是一项对一个值或者几个值；指的不是这个包自己的选项或者带 `choices_from` 的文字项（施工 SW-1），或者在这一节里面；指选项的值不是它的选项（施工 SG-1） |
| `bad_choices_from` | 项的 `choices_from` 写错了：不是普通的 `text`（几行字、列表的元素、一组字段的字段）；方法名不是字、写法不对（施工 SG-2） |
| `bad_effort_model` | `effort` 项的 `model` 写错了：没写、不是字；指的不在这个包里、不是 `type = "model"`、是它自己、是列表、是一组字段里的字段（施工 PC-5）。`detail` 是 `settings.<名字>.model` |
| `bad_setting_ref` | 引用依赖包的设置写错了（施工 PK-11，「配置项」第 6 条）：`from` 写法不对、同一项引用了两次、有引用却没写 `[depends]`；装的时候指的不是 `[depends]` 里装着的包的前缀、那个包没有这一项、写了 `type` 和那一项的不一样（`package_invalid`）。`detail` 是 `settings.<名字>.from` |
| `settings_taken` | 包的前缀和核心自己的配置撞了、又声明了配置项（施工 9-1 下；PN-1 起照前缀） |
| `bad_prefix`、`prefix_taken` | `[package] prefix` 写法不对（照 `miyu_config::key::ID`：小写字母开头，小写字母、数字、`-`、`_`，最多 32 个，不是 Windows 保留名；比包编号的 64 个短，设计 48 第二节）；前缀被先读到的包占了（出厂的先于装上的，同一层照编号；没写的照包编号算）（施工 PN-1） |
| `bad_process_idle` | `[process] idle_seconds` 不是 1 到 4294967295 的整数，或者包不符合纯工具扩展的要求（施工 LL-2） |
| `bad_capability` | `[process] capabilities` 里有不认识的、重复的名字（施工 9-4 下上） |
| `bad_feature`、`bad_tool`、`bad_platform`、`bad_dependency` | 功能的编号写法不对；功能下的工具名写法不对（英文字母、数字、`_`、`-`，1 到 64 个）、同一个包里列了两次；平台名写法不对，`[connection] owner` 不是自己平台上的平台身份（施工 VL-1，`detail` 是 `connection.owner`）；依赖的包编号写法不对、重复（施工 F-1），版本下限不是 `>=` 加 semver 的版本、写在 `workers` 里（施工 PK-2） |
| `feature_taken` | 功能的编号被先读到的包占了（施工 F-1） |
| `not_built_in` | 清单是内置包，这一份核心没编进它的代码（施工 F-2，核心起来时标；`miyu check` 不查） |
| `bad_icon`、`bad_page_dir` | `[package] icon` 不是 Lucide 图标名的写法，`[page] dir` 不是包目录里的相对目录（施工 F-6 上） |
| `bad_page_source` | `[page]` 两样都写了 `dir`、`server`，`server` 不是 `true`，不是扩展写了 `server`（施工 BP-1） |
| `bad_theme_file`、`bad_theme_dir` | 终端主题文件（`[theme.tui] file`）不是包目录里的相对路径（施工 F-16），`[theme.web] dir` 不是包目录里的相对目录（施工 TH-1）；`tui`、`web` 没写成表的也算 |
| `bad_web_dir` | `[web] dir` 不是包目录里的相对目录（施工 WB-2，「网页部分」）；`dir` 不是字的也算 |
| `bad_status_words` | `[status_words]` 写错了（施工 RW-1，`status-words.md`「对外的样子」）：一个词都没有，词是空的、超过 40 个字、一串超过 100 个，档的 `after` 不是不小于 0 的整数、重了、超过 16 张 |
| `bad_logo` | `[package] logo` 不是包目录里一个 `.png`、`.webp` 的相对路径（施工 F-18 上，`package-pages.md`「清单多的几格」）；图本身不合规矩的在 `miyu check` 报警告 `logo_missing`、`logo_not_image`、`logo_too_big`，包照装 |
| `bad_export` | `[export]` 写错了：`methods` 里有不是方法名的、重复的（施工 X-18）；`provides`、`plugs` 的名字写法不对、重复、两样都写了、名字底下没有方法（施工 BUS-1，设计 67 B4、B6、B10）；`methods` 里有不在这个包自己声明的任何名字底下的，没声明名字却写了 `methods` 的也算（施工 BUS-5，B5：别的包只能经总线照名字调，不在名字底下的它们调不到）。`detail` 是哪一个方法、名字，报在那一格 |
| `bad_mcp` | `[[mcp]]` 写错了（施工 X-2）：服务名、命令、环境变量、给哪种会话、时限，同一个包里服务名重了；`detail` 是哪一格（`mcp.<服务名>.<格>`）、报在那一段 |
| `bad_slash` | `[[slash]]` 写错了（施工 X-14 下，`slash.md`「扩展的命令」）：命令名、说明、提示，同一个包里重了；声明了却没在 `[process] capabilities` 写 `commands`（`detail` 是 `slash`，报在第一段）；`detail` 是哪一格（`slash.<名字>.<格>`）、报在那一段 |
| `bad_widget` | `[[widget]]` 写错了（施工 X-15 上，`widgets.md`「清单」）：`detail` 是哪一格、报在那一段 |
| `bad_content` | `[content.<包>]` 写错了（施工 X-22，「给别的包带的内容」）：键不是包的编号、不是表、`dir` 不是包目录里的相对目录 |
| `bad_needs` | `[package] needs` 里有不认识的、重复的词（施工 X-25）：现在只认 `images` |
| `bad_targets` | `[package] targets` 里有不认识的、重复的系统（施工 G-1） |
| `bad_miyu` | `[package] miyu` 不是三段数字的版本（施工 X-31） |
| `needs_newer_miyu` | 要比正在跑的这一版新的 Miyu（施工 X-31）：`detail` 是清单写的版本。装包、读装了的包时（`miyu_config::package::read_for`）第一件事比它，比不过的整份不再往下读，不报新版本才有的格是不认识的键；正在跑的是 `0.0.0`（开发时编的，没发过版）的不比；打包（`miyu pkg pack`）、软件源收录照 `read` 读，不比，只查写法。版本照 semver 读、照它的先后比（施工 VER-1，`package/semver.rs`，同依赖的下限）：候选版也比，`2026.11.0-rc.2.3` < `2026.11.0-rc.2.4` < `2026.11.0`（原来只认三段数字，候选版的核心读候选版的要求两头都读不成、不比，报成了不认识的表）。正在跑的版本两处（读装了的包 `miyu_store::packages::RUNNING`、从包文件夹装和看一眼 `miyu-endpoint` 的 `packages/folder.rs`）是同一个常量，就是 `miyu --version` 的那一个：整个工作区一个版本号（根目录 `Cargo.toml` 的 `[workspace.package] version`），打候选版只改那一行。从包文件夹装、看一眼时报不认识的表、键（`unknown_table`、`unknown_key`），清单又写了 `[package] miyu` 的，`package_invalid` 那一句后面补「这个包可能要更新的 Miyu」（`core/human` 的 `package-problems/maybe_newer_miyu`，字段 `problem`；`miyu_config::package::maybe_newer`）：开发版、这一版比得过、读不成要求的照旧往下读，碰上新加的表只能这样提醒 |
| `bad_search` | `[[search]]` 写错了：编号、名字，重了，没声明 `search` 能力（施工 N-5） |
| `bad_guard` | `[guard]` 写错了：工具名、访问类别、时限（100 到 5000），`tools`、`access` 两样都没写，没声明 `tool.guard` 能力（施工 HK-1） |
| `bad_driver` | `[[driver]]` 写错了：驱动名、缓存类型、要不要 key、要不要地址（`base_url`，施工 FX-11：`none`、`optional`、`required`，没写的是 `optional`，只给头看，配置里写了的地址照旧交给扩展）、看不看图，重了，和 `model.driver` 能力对不上（写了没声明、声明了没写，施工 MD-1）；`quiet_secs`（施工 DR-2）施工 TO-2 起不再起作用，清单里写了照收，写什么都不报；`hosted`（会让供应商自己跑的工具名，施工 HT-4，设计 71 第三节第 7 条）不是字的数组、有空的、超过 64 个字节的、带控制字符的、一段里重了的，报在那一段的行上 |
| `bad_provider_key` | `[provider_key]` 写错了：`catalog` 少了、不合名字的写法，和 `provider.key` 能力对不上（写了没声明、声明了没写，施工 PK-1） |
| `bad_after` | `[after]` 写错了：工具名、访问类别，`tools`、`access` 两样都没写，没声明 `events.read` 能力（施工 HK-2）；写了 `timeout_ms` 的是 `unknown_key` |
| `bad_purpose` | `[[purpose]]` 写错了（施工 UP-3）：编号不合用途的写法（1 到 32 个小写字母、数字、`-`）、少了，少了名字，同一个包里重了；`detail` 是哪一格（`purpose.<编号>.<格>`） |
| `bad_side` | `[[side]]` 写错了（施工 Q-3）：编号不合写法、少了，档位不是 `lite`、`normal`、`flagship`，少了名字、说明，同一个包里重了；`detail` 是哪一格（`side.<编号>.<格>`） |
| `bad_tray` | `[tray]` 写错了（施工 TR-2）：没写 `[page]`（`detail` 是 `tray`），写了 `name` 以外的格（`detail` 是 `tray.<格>`）；`name` 本身照「语言到一句话」那几个代码报 |
| `bad_author` | `[package] author` 不是一行 1 到 100 个字（施工 F-12） |
| `bad_upstream` | `[package] upstream` 不是 `https://` 开头、不带空白、至多 300 个字的网址（施工 F-12） |
| `bad_license` | `[package] license` 不是字，或者去掉前后空白以后不是一行 1 到 100 个字（施工 PV-3）；`detail` 是 `package.license` |
| `depends_missing` | 装着的包依赖的包缺了、版本不够下限（施工 F-11、PK-2，`miyu check` 是错误）：`detail` 是缺的那几个，照写的原样，逗号分开 |
| `protocol_mismatch` | 读成了，说的协议版本不包含 1（列表里照样带全；`miyu check` 是警告） |
| `check_failed`、`check_unavailable`、`check_output` | 跑包的检查（施工 9-2，都是警告）：跑坏了、到时没完；程序没找到；印了看不懂的行 |

### 守着它的

| 测试 | 守什么 |
|---|---|
| `crates/miyu-endpoint/tests/packages_upgrade_shipped.rs`（施工 IR-7） | 出厂包经 `package.upgrade` 升成受管覆盖副本、`package.list` 照新版、开关留着、重启照旧；`package.reset` 回出厂版、再 reset 是 `not_managed_overlay`；人自己从文件夹、包文件装同编号的升级前后都 `package_exists`；出厂版追上来重启后退回、带 `overlay_fallback`；缺程序的覆盖副本装完当场退回；出厂扩展批过的 `login.page` 升级后照旧 |
| `crates/miyu-store/src/packages/tests.rs` 的 `an_upgrade_cut_off_between_the_renames_is_put_back`、`recovering_leaves_what_it_does_not_recognize`（施工 AE-7） | 两次改名之间被杀，收拾时放回原来那一份、暂存的删掉，再收拾一遍什么都不做；本体在的备份删掉；认不出的名字不碰 |
| `crates/miyu-config/src/package/tests.rs` | 两份样例（终端界面会话给的草稿、桥那种）每一格读对；最小的清单；每一种写错报对代码和行 |
| `crates/miyu-config/src/phrases.rs` 的测试 | 语言到一句话的读法、第一处错 |
| `crates/miyu-store/src/packages/tests.rs` | 两层照编号排、不是 `.toml` 的和编号不合写法的不算；空的；同编号认出厂的；子命令名先到先得、报在那一行；写错的照样列出；状态目录；功能的编号先到先得、照包算的那一个也算（施工 F-1） |
| `crates/miyu-config/src/package/features/tests.rs`（施工 F-1） | 功能照写的先后读对、编号在第几行；没写的照包算一个；空表一个都没有；界面、小程序没有；编号、表、名字、工具的每一种写错；只有内置包、扩展包能写 |
| `crates/miyu-config/src/package/export/tests.rs`（施工 BUS-1、BUS-5） | `[export]` 的 `provides`、`plugs` 和名字底下的方法读对；名字写法不对、重复、两样都写、名字底下没有方法的报 `bad_export`；`methods` 里不在声明的名字底下的（一段的、前缀没声明的、短名带点的）、没声明名字却写了 `methods` 的报 `bad_export`，`detail` 是那个方法；短名只有一段 |
| `crates/miyu-config/src/package/links/tests.rs`（施工 F-1） | 小程序的程序和参数；依赖、推荐；平台接入；组只给内置包、写法不对和重复的报 `bad_group`、`required` 不认了（施工 BS-1 上中）；每种包只能写自己的表；种类四选一 |
| `crates/miyu-config/src/package/purpose/tests.rs`（施工 UP-3） | `[[purpose]]` 读成编号、名字，照写的先后，没写的是空的；用途的写法同 `model.call`；编号写错、少了、重了，少了名字报 `bad_purpose`、`detail` 对；不认识的格、写成一张表的、不是扩展包的照各自的代码 |
| `crates/miyu-config/src/package/side/tests.rs`（施工 Q-3） | `[[side]]` 读成编号、档位、名字、说明，全编号是 `<包>/<编号>`，三档都认；编号写错、少了、重了，档位不认识、少了，少了名字、说明报 `bad_side`、`detail` 对；不认识的格、写成一张表的、不是扩展包的照各自的代码 |
| `crates/miyu-config/src/package/settings/tests.rs` | 每一种类型、默认值、几层、什么时候生效、隐藏；每一种写错；拼成配置项的键、类型、界面提示（施工 9-1 下）；列表的每一种元素、默认值一个个查、写错（施工 9-1 补） |
| `crates/miyu-config/src/package/settings/tests/section.rs`、`crates/miyu-endpoint/tests/package_sections.rs`（施工 SG-1） | 组的名字、`shown_when` 读对（一个值的也是列表），指带 `choices_from` 的文字项装得上、值不查（施工 SW-1），每一种写错报 `bad_shown_when`、报在那一行；`config.schema` 里组里的项带 `section`、包那一组带 `sections`（名字照语言、没写的照编号、键写全），没分组的包和原来一样；不画的节照旧写得进、读得到 |
| `crates/miyu-config/src/package/settings/tests/choices_from.rs`、`crates/miyu-endpoint/tests/package_choices_from.rs`（施工 SG-2） | `choices_from` 读对（组里的也行、最长 64 个、默认值不照列表查），写在几行字、列表、字段上和每一种写错的方法名报 `bad_choices_from`、报在那一行，别的类型报 `unknown_key`；`config.schema` 里那一项带 `{"package", "method"}`、别的项都不带，不在列表里的值照样写得进；清单写了 `[connection] owner` 的包 `connection` 带 `owner_builtin`，同一个平台没写的不带（施工 VL-1 改） |
| `crates/miyu-config/src/package/settings/tests/effort.rs`、`crates/miyu-endpoint/tests/package_effort.rs`（施工 PC-5） | `effort` 读对（不在组里、组里、指后面写的），拼成配置项是 `Kind::Effort`、带写全的键、控件 `text`，默认值照写法查；每一种指错报 `bad_effort_model`、报在 `model` 那一行，列表的元素 `bad_element`、字段 `bad_type`，别的类型的格 `unknown_key`。真核心：`config.schema` 那一项 `type` 是 `effort`、`model` 就是指的那一项的 `key`，不带 `max`；值照写的存、读回、交给包，写法不对的拒，`unset` 删掉 |
| `crates/miyu-config/src/package/settings/tests/reference.rs`、`crates/miyu-endpoint/tests/package_setting_refs.rs`（施工 PK-11） | 引用读成 `SettingRef`、不算这个包的项，记下所在的组、前一项、`from` 的行号；每一种写错的 `from`、多写的格（`unknown_key`）、不认识的 `type`（`bad_type`）、同一项引用两次、没写 `[depends]` 报 `bad_setting_ref`；`shown_when` 指引用报 `bad_shown_when`；`target` 照前缀（不看编号）、名字、类型找。真核心：`config.schema` 里 `say.voice` 在两组各一行，助手那一行只差 `package`、`group`、`declared_by`，排在清单里前一项后面，组里的引用带那一组的 `section`；写了 `keys` 的只交一行；改 `say.voice`、两边读到的一样，没有 `assistant.voice`；依赖不在、新版里没了那一项、类型变了的不画、不报错；三种指错的看一眼、装都拒 `package_invalid`（`bad_setting_ref` 那一句、`from` 那一行），什么都不放；依赖升级没了那一项照装、那一行不画了 |
| `crates/miyu-endpoint/tests/package_settings.rs` | 包的配置项进 `config.schema`（「软件包」那一页、这个包那一组、名字说明照语言、隐藏的带标记）；最终值；写错的、写错层的 `check` 报；撞了核心的模块整份不收（施工 9-1 下）；列表进 Schema、读得到、写错 `check` 报（施工 9-1 补） |
| `crates/miyu-cli/src/packages/tests.rs`（施工 9-2） | 只有包的子命令转交（内置的、选项、`help`、不认识的不转）；没装的程序说哪份清单；帮助页多的那一节、接在「命令」后面、照语言；跑包的程序时环境多它在各层的那几格（施工 S-6 上、F-15、FH-3下，新名字、旧名字都给） |
| `crates/miyu/tests/packages.rs` 的 `a_package_command_is_told_its_package_folder`（施工 S-6 上，只在 Unix 上） | 真二进制转交：包带的程序（指向 `printenv` 的链接）看到的 `MIYU_PACKAGE_DIR`、`MIYU_APP_DIR` 是 `opt/` 里这个包的文件夹；`MIYU_PACKAGE_STATE`、`MIYU_STATE_DIR` 是建好了的状态目录的真实位置（施工 F-15） |
| `crates/miyu/tests/packages.rs`（施工 9-2） | 真二进制：参数原样交过去、退出码照它的、`help <名字>` 转成 `--help`、不拉起核心；帮助页列出包的子命令、撞了内置的不列、内置的照旧，只有出厂的包（都不带命令）不写这一节；没装的程序退出码 1；不认识的照旧退出码 2 |
| `crates/miyu-endpoint/src/check/run/tests.rs`、`tests/package_check.rs`（施工 9-2） | 一行输出收哪几格、哪些不收；0、1 以外的退出码、信号、到时、跑不起来；真的跑 `sh`、到时杀掉；放到后台的进程拿着标准输出时，检查一退 10 秒内交回、退出以前写的照收（施工 LW-40）；真核心：包报的接在后面，看不懂的行、跑坏了的、程序没找到的各一条警告 |
| `crates/miyu-cli/src/head/tests.rs`、`crates/miyu/tests/heads.rs`（施工 9-3） | 照清单定怎么开（不带参数、带 `--page config`、不认这一页、没装、不是界面、有清单程序不在）、没装的列出装了的（只算程序在旁边的，9-3 补）；真二进制在伪终端里：`miyu`、`miyu config` 拉起清单里的界面、退出码照它的，不认设置页的印帮助，`ui.head` 指着没装的退出码 1；出厂的终端只有清单的说程序不在旁边（9-3 补） |
| `crates/miyu-core/tests/embed_package.rs`、`src/embed/tests.rs`（施工 R-5 三补） | 仓库里的内置语义模型的清单读得成小程序包；出厂的人格记忆推荐它、不依赖它，出厂的资源里没有它；照装了的包拼本机 embedding（`recall.md` 第四条第 1 款） |
| `crates/miyu-core/tests/tools.rs`、`tests/packages.rs`（施工 F-2） | 没装记忆、基础系统组的包的工具目录里没有它们的工具（卸掉 `base-shell` 只少它，`base-sessions` 带着 `send_message`）；读坏了的清单不算装了；出厂的内置包清单和编进来的一一对得上；没装画 mermaid、联网的查询是 `unknown_method` |
| `crates/miyu-endpoint/tests/packages_embed.rs`、`crates/miyu-core/src/embed/tests.rs`、`crates/miyu-core/tests/embed_log.rs`（施工 F-5 再补） | 真核心装上内置语义模型的包，`config.schema` 里「内置模型」当场写它的模型名，升级成另一个模型的换成新的，卸掉又没了；装卸时拼的和起来时一样、说得出缺的是哪一样，只有起来时记「没装」那一行 |
| `crates/miyu-source/src/collect/tests/hosted.rs`、`crates/miyu-endpoint/tests/package_source_hosted.rs`（施工 RB-1） | 收录照清单写 `hosted`、没写 `hosted` 的驱动不列、一个都没写的这一格不出、读得回去；从软件源装之前看一眼、`package.info` 没装的那一份照索引带 `hosted`，索引没写的不出 |
| `crates/miyu-endpoint/tests/packages_config.rs`、`crates/miyu/tests/packages_live.rs`、`crates/miyu-core/tests/tools.rs`、`crates/miyu-tool/src/catalog/tests.rs`（施工 F-5 补） | 装卸以后配置项当场换（见 `config.md`「守着它的」）；端口交的整份配置清单和起来时读配置用的一样、没装的人格记忆的几项不画；卸掉的提供者装回来登记了不再算卸掉 |
| `crates/miyu-endpoint/tests/packages_extensions.rs`（施工 F-5 下） | 真核心装上的扩展当场拉起、卸掉的当场停下、旧会话调到它的工具报「已卸载」、升级了的重起、没变的不动 |
| `crates/miyu-endpoint/tests/packages_live.rs`（施工 F-5 中） | 真核心卸掉一个内置包：查询当没有、用过它的会话工具面不变、调到报「已卸载」、新开的会话没有；装回来工具、查询都回来 |
| `crates/miyu-endpoint/tests/packages_info_path.rs`（施工 IN-4） | `package.info {"path"}`：包目录、里面的 `package.toml`、包文件都照装着的那一份的样子答（`from: "file"`、写的那个路径、`contains`、`skipped`、几个文件），什么都不装、暂存处用完就删；写错的、撞了名的照真装拒；`package`、`path` 二选一，带 `path` 不收 `source`，相对路径 `bad_params` |
| `crates/miyu-endpoint/tests/packages_preview.rs`（施工 F-8 下补） | 看一眼：装的说带了什么、要什么能力、几个文件多大，升级的说换下哪个版本，写错的、撞了出厂的照真装一样拒；卸的说哪一层、写了的设置键、状态目录在哪多大（施工 PK-4：链接不跟进去，没有的不写；状态目录自己是链接的算 0，只在 Unix 上）、配置目录留不留（施工 PK-5：不在的、空的不写，`kept` 照 `purge`；本身是链接的照写，只在 Unix 上）；装回出厂的；都什么都不动 |
| `crates/miyu-endpoint/tests/packages_provides.rs`（施工 PV-2） | `package.list` 每一项的 `provides`：装上的带技能、脚本、MCP 服务的各自对，装的回应、`package.changed` 推的那一项同样有；装上的带人格的列 `personas`（施工 PE-9 替掉原来出厂的软件工程师那一条）；出厂的 `base-authoring` 的技能、`base-shell` 的功能；带 `[status_words]` 的列带了词的语言，出厂的 `status-words` 是三种（施工 RW-1 补）；什么都没带的是 `{}`；知识库（施工 PV-3）：`kb/` 下编号写法对的目录列进 `provides`、`package.info` 的 `contains`（装着的、带 `path` 的），写法不对的、文件不列；`license` 装着的、带 `path` 的照清单交，没写的没有 |
| `crates/miyu-config/src/package/credits/tests.rs`（施工 F-12、PV-3）、`crates/miyu-source/src/collect/tests/carried.rs`、`crates/miyu-endpoint/tests/packages_info.rs`、`packages_search.rs`（施工 PV-3） | 作者、上游、许可证写了的读出来、没写的没有；许可证去掉前后空白、不查 SPDX，空的、不是字的、两行的、超过 100 个字的报 `bad_license`；收录把 `kb/` 下的库列进 `provides.knowledge`、`license` 抄进索引，没写的这一格不出；`package.info` 没装的、`package.search` 照索引带 `license` |
| `crates/miyu-endpoint/src/packages/source/upgrade/tests.rs` 的 `distro_packages_are_left_alone_and_a_newer_miyu_is_skipped_not_failed`、`crates/miyu-config/src/package/version/tests.rs` 的 `the_index_can_say_a_package_needs_a_newer_miyu`、`crates/miyu-source/src/collect/tests/carried.rs`（施工 FX-7） | 升级的盘点：系统加装的、出厂的本地库留着记录也不看；索引写了更新的 Miyu 的进 `needs_newer_miyu`、别的照升，正式版、开发版用得了的照升；比法同清单（候选版也比，读不成的不比）；收录时 `miyu` 照清单原样写进索引，没写的不出这一格 |
| `crates/miyu-endpoint/tests/packages_push.rs`（施工 F-8 三补） | 订阅的回应是整份列表；别的连接装上、卸掉装上的、卸掉和装回出厂的，各推变了的那一项，照这个连接的语言，卸没了的是 `null`；取消了不推；没握手、带 `after` 的拒 |
| `crates/miyu-endpoint/tests/packages_settings_left.rs`（施工 PK-5补） | 照 `miyu-core` 拼配置清单的真核心：不带 `purge` 卸的设置项原样留着、不生效、`check` 只说一句 `settings_left`、重启也一样，你装的记 `etc/leftover/<编号>.toml`，重装照原样生效、记号删掉；自己写的前缀照记的认，重装换了前缀以新清单为准；没装的带 `purge` 看一眼、只删留下的三样，不带的、什么都没留的 `unknown_package`；卸掉的出厂包不记、照资源目录的清单认；下面一层有同编号的不用记号 |
| `crates/miyu-endpoint/tests/packages_approve.rs`、`packages_approve_source.rs`（施工 PK-3 上） | 本机文件夹装的看一眼 `source: "file"`、没有 `held`、`notice` 是本机文件那一句（不叫社区包、没有沙盒那句，施工 CM-1）；`approve` 写法不对的 `bad_params`、什么都不装；没声明的、别的编号的不理，表里没盖住的照旧没批；本机文件盖同编号的不接着用以前批的，不带 `approve` 的整项去掉；`always` 的带着批准装上当场跑，`manual` 的打开不用再批，没带的打开照旧 `needs_approval`；装回出厂的 `source: "shipped"`、不写 `approved`；开关文件写不进的装照算成、记 `WARN extension approval not recorded`。从软件源装的：官方的、官方源里社区收录的，依赖、推荐带 `source`、`feed`、能力，社区的有 `notice`、`recommends_notice`（几个包的写出是哪几个，施工 CM-1）；照 `approve` 装上就批，`held` 只在来路没变时有，本机文件盖过去就没了；升级照来路没变留着，新版不要的去掉、加回来要重新批，看一眼带来源、能力、一起装的新依赖 |
| `crates/miyu-endpoint/tests/package_feeds.rs`、`package_tool.rs` 的 `she_approves_what_the_card_showed`（施工 PK-3 上） | 别人加的源里的算 `community`、`feed` 是源名；她装包照问人的卡片上那一份批（卡片出来以后多要的不批），完全放开照当场看的那一份批 |
| `crates/miyu-endpoint/src/packages/approve/tests.rs`（施工 PK-3 上） | `approve` 的写法；来路没变的几种；(接着用 ∪ 批的) ∩ 声明的；`held` 只标批过的；她的工具照看一眼拼表，推荐的不算 |
| `crates/miyu-endpoint/src/packages/notice/tests.rs`（施工 CM-1） | 「注意」怎么拼：社区的、本机文件的各一句，几个包的写出是哪几个、先社区后本机文件；官方的、出厂的、系统加装的不说；取不到句子的不硬凑 |
| `crates/miyu-endpoint/tests/packages_purge.rs`（施工 F-8 中下补） | 真核心卸掉装上的、出厂的包（出厂的照测试自己放的出厂扩展 `courier`，施工 S-6 下）：配置里它的项留着（施工 PK-5补），别的项和注释不动；状态目录删了；配置目录留下、空的删掉（施工 PK-5）；`removing_keeps_the_config_until_purged`：真扩展卸了配置原样留下、`package.list` 不列、`check` 不报，重装后拉起拿到的 `MIYU_CONFIG_DIR` 还是它、读得到，`purge` 的一起删 |
| `crates/miyu-endpoint/tests/packages_install.rs`（施工 F-5 上） | 装一份清单、同名目录一起拷、列表和预设的功能当场有；升级换掉、升级撞了放回原来的、不留暂存；写错的、和出厂撞了的、和别的包撞了的不装；卸装上的删掉；卸出厂的记一笔、列表里标卸掉、装得回来；必需的、没装的不能卸 |
| `crates/miyu-endpoint/tests/package_distro.rs` 的 `a_distro_package_never_removed_is_already_installed`、`packages_install.rs`、`packages_preview.rs` 里装回没卸的那几句、`src/packages/port/tests.rs` 的 `she_does_not_fetch_a_shipped_package_that_is_there`（施工 PK-13） | 出厂、系统加装那一层装着、没卸过的只写编号装：看一眼、真装都拒 `already_installed`、`data.layer` 照层，什么都不动；她的工具也不去软件源另装一份；卸掉以后照旧装得回来 |
| `crates/miyu-store/src/packages/tests.rs` 的 `a_program_is_found_in_the_package_bin_then_beside_main`、`crates/miyu-cli/src/head/tests.rs` 的 `a_head_runs_the_program_its_package_brings`、`crates/miyu/tests/packages.rs` 的 `a_package_command_runs_the_program_in_its_bin`、`crates/miyu-endpoint/tests/packages_programs.rs`（施工 F-8 上再补） | 程序先找包文件夹的 `bin/`、再找主程序旁边的，相对的包文件夹不找 `bin/`；界面、转交的子命令照包里带的跑；真核心装上一个自己带程序的扩展：拉起、列表里在跑、预设里它的功能算装了、装上的文件里有它的程序；程序还被开着写的（Linux）等放开再拉起 |
| `crates/miyu-config/src/package/mcp/tests.rs`、`crates/miyu-policy/src/features/tests.rs` 的 `an_mcp_tool_belongs_to_its_server_and_the_package_keeps_its_own`、`crates/miyu-store/src/packages/tests.rs` 的 `an_mcp_server_name_is_taken_by_whoever_is_read_first`、`crates/miyu-endpoint/tests/packages.rs` 的 `a_bundle_lists_its_mcp_servers_as_features`、`packages_preview.rs` 的 `a_bundle_preview_names_its_mcp_servers`、`crates/miyu-cli/src/pkg/confirm/tests.rs`（施工 X-2） | `[[mcp]]` 每一格、没写的照什么；每一种写错报 `bad_mcp`、报在那一段；只带 MCP 服务的是 `bundle`、不说协议、能带吉祥物；界面、小程序、内置包写了 `wrong_kind`；一个服务一个功能、扩展包照旧先算自己的；MCP 的工具照前缀归服务、包自己的工具照旧；两个包同名的服务后到的 `feature_taken`；列表、看一眼、命令行那一份都列出服务 |
| `crates/miyu-store/src/packages/conflicts/tests.rs`、`crates/miyu-endpoint/tests/packages_conflicts.rs`、`crates/miyu-store/src/skills/tests.rs` 和 `scripts/tests.rs` 的 `a_shipped_package_wins_over_a_home_one_whatever_the_ids`、`crates/miyu-store/tests/knowledge_package.rs` 的 `the_package_given_first_wins_whatever_its_id`、`crates/miyu-endpoint/tests/knowledge_package.rs` 的 `a_shipped_package_base_wins_over_a_home_one_whatever_the_ids`、`crates/miyu-cli/src/pkg/tests.rs` 的 `a_conflict_says_cannot_install_and_one_line_each`（施工 F-8 六补） | 「冲突」：六样各找得到、各算各的，同一个包、读坏了的不比；真核心：撞了技能的装不上、看一眼也拒、什么都不动、装着的照旧好；编号排在前的新包挤不掉装着的（以前挤得掉）；脚本撞了出厂的工具、MCP 服务、知识库也算；升级自己、和家目录里自己放的同名照装；装回出厂的也查；读的时候技能、脚本、库出厂的先于家目录；命令行第一行说装不上、一处一行 |
| `crates/miyu-endpoint/tests/packages.rs` | `package.list` 的每一格、照语言挑；施工 F-1 的几格（功能、平台接入、依赖、小程序）；没编进来的内置包报 `not_built_in`、只认读成了的内置包算装了（施工 F-2）；写错的、同编号、撞名、协议版本对不上、`process` 和 `check`；起来时读一次；`check` 查清单、写了文件的认得出、别的文件认不出。只断言出厂的网页和测试自己放的几份，装上的编号、子命令名避开出厂会有的（施工 9-1 补：终端界面要出厂 `tui`） |

| `crates/miyu-endpoint/src/packages/depends/tests.rs`、`crates/miyu-endpoint/tests/package_depends.rs`（施工 F-11） | 缺了的装不上、`data.missing` 照写的先后；被依赖的卸不掉、`data.by`；装着的缺了依赖的列表写 `depends_missing`、`miyu check` 报；以前的 `workers` 照认；推荐的缺了不算；读坏了的不算装着；依赖缺了的扩展不拉起；列表带 `export` |
| `crates/miyu-config/src/package/depend/tests.rs`、`links/tests.rs`、`crates/miyu-source/src/index/tests.rs`、`collect/tests.rs`、`crates/miyu-endpoint/src/packages/source/fetch/tests.rs`、`crates/miyu-endpoint/tests/package_depends_floor.rs`（施工 PK-2） | 版本下限的写法、别的写法报 `bad_dependency`；照 semver 第 11 条比；索引照原样带、照清单的写法查；从软件源装照先后挑够的源、装着不够的一起升、够的不动；没写版本的、比下限低的、预发布的装不上，`data.missing` 照原样；降级以后列表、`miyu check` 同缺了；看一眼的推荐照下限列 |
| `crates/miyu-store/src/personas/tests.rs`、`presets/tests.rs` 的包那一层、`crates/miyu-endpoint/tests/package_personas.rs`（施工 P-11 上） | 包带的人格、预设在出厂和你的中间；出厂的、排在前面的包盖住别的包；真核心：装上列得出、开得了会话，改了写你那一层、`remove` 是 `restore`，卸了包里的没了、你那一层的改动留着；和出厂同名的不认、`miyu check` 报 `preset_covered` |
| `crates/miyu-store/src/packages/conflicts/tests.rs` 的 `personas_and_presets_conflict_with_packages_and_layers`、`leftovers/tests.rs`、`crates/miyu-endpoint/tests/package_personas.rs` 后两条、`crates/miyu-cli/src/pkg/tests.rs`（施工 P-11 下） | 人格、预设和别的包、几层撞了说清是谁；留下的改动记、划掉、空的不留文件；真核心：看一眼列出来，撞了别的包、你那一层的不装，卸了 `miyu check` 报 `persona_left`，重装不算撞、提示没了，升级不和自己的改动比；命令行那一层写成人话 |

### 起草时定的

- 清单的读法放在 `miyu-config`：和配置一样是带行号的 TOML，下一步 `[settings]` 也从这里接；「语言到一句话」那一格挪到 `miyu-config` 和人格共用（2026-10-07 主会话）。
- 写错的照样列出、只有编号和问题：头看得到装了一个写错的包（2026-10-07 主会话，照 `persona.list`）。
- 协议版本对不上的照样带全、多 `code`：不一样的头也许还能用一部分，核心不替它拿主意（2026-10-07 主会话）。
- 桥算 `process`，`[process]` 的 `args`、`start` 照通讯平台的会话要的定（`18-通讯平台.md` Q17，2026-10-07）。
- 包的配置项读的时候存自己的一份，只在核心起来时拼成配置项那一次把字留在进程里：配置清单的项是编译期常量的样子，`miyu check` 每次读盘，不能每次都留（2026-10-07 主会话，施工 9-1 下）。
- 设置页一页「软件包」、一个包一组：主菜单不会随装的包越来越长（2026-10-07 和终端界面的会话对过）。
- 列表元素的那一格叫 `element`，和 `config.schema` 里列表那一格一个词；元素带的几格不另开表，写在同一张表里（2026-10-07 主会话，施工 9-1 补）。
- 施工 F-1（2026-10-09 主会话）：每种包能写哪几张表列成一张表（`PackageKind::tables`），写错了统一报 `wrong_kind`，比一张张写判断好查；内置包、小程序先收得紧，要用了再放开。没写 `[features]` 的整个包算一个功能，写了空表的一个都没有：别人的扩展不写也有一个开关，只接平台、不带工具的写空表就不列。`package.list` 的功能不列工具：头画预设页用 `preset.get`（F-3），这里只给人看装了什么。依赖分两种照 Debian 的 Depends、Recommends。功能编号、平台名、依赖的包编号都照包编号的写法（`miyu_config::secret::valid_name`）。
- 施工 F-4（2026-10-09 主会话）：没装的内置包，核心替它声明的配置项照样登记、只是不画：从配置清单里拿掉会让写过它们的配置文件多出「不认识的键」的警告，包装回来又得重新写。别人做的包卸了以后它的键照旧报不认识：核心不知道它曾经有过。
- 施工 X-2（2026-10-11 主会话）：只带 MCP 服务的包叫 `bundle`（一组东西，以后技能、脚本也算进来），不新造「功能包」这类给人看的叫法：种类只给程序用，界面上不印。`[[mcp]]` 只给扩展包和 `bundle`：界面、小程序没有功能，内置包随 Miyu 发、要带服务写进代码。服务各算一个功能、照工具名前缀归，MCP 的工具名到 X-3 才有，归法先定在这里，X-3 不用再动预设。
- 施工 F-8 上再补（2026-10-11 主会话）：包带的程序放包文件夹的 `bin/`，先找它、再找 `miyu` 旁边的：设计 31 第二节的图里就是这样放的，原来只找 `miyu` 旁边的，别人做的扩展用 `miyu pkg install` 装上也起不来。两层一个找法：出厂的包文件夹里一般没有 `bin/`（程序归系统的包管理，装在 `miyu` 旁边），照旧找到旁边的。没有改成「装上的只找 `bin/`」：在 `miyu` 旁边放程序、`packages/` 里放清单的开发办法照旧能用。
- 施工 F-2（2026-10-09 主会话）：编进来的内置包那张表放在 `miyu-core`：只有它知道 cargo 开关开了哪几个。`miyu check` 不查 `not_built_in`：查清单时不知道是哪一份核心在跑，起来时的运行日志和 `package.list` 已经说了。基础系统组的包都没装也照样起来：工具全没有也能聊天，比起不来好查。联网的清单先不写功能：网络搜索、抓取网页两件工具还没有，写了功能预设里就多两个空开关。

### 还没有的

- 握手时把包自己的配置交给扩展：9-4（下），见 `extensions.md`「还没有的」。
- 写了文件的 `check` 交给包自己的检查：包怎么认自己的文件、怎么交给它，和通讯平台的会话对好再做。
- 锁文件（`07-存储.md` 第二节）。（从软件源装、命令行 `miyu pkg …`、装卸以后当场换都已经有了：设计 37、49，施工 F-5 中下。）
- 系统加装层：设计 60，施工 SD-1。
- 改了清单写法的提交，软件源的 `miyu-rev` 要跟着换，不然打包、收录认不了新写法（2026-11-05 迁移程序撞过）：合这类提交时 core1 记得换。
