## 技能和脚本

### 是什么

- **技能**：一个文件夹，里面一份 `SKILL.md`（开头几行写名字和一句说明，正文教她怎么做一类事），可以带参考资料、脚本。她平时只看到技能的名字和一句说明，用得上时自己读正文（`10-自带软件.md` 第三节：技能不单独设工具，用 `read` 读）。
- **脚本**：一个可执行文件，开头的注释写说明、参数，接进来就是她的一件工具（旧版 Miyu 的做法，实测好用：旧版出厂 17 个，番剧、天气、各家搜索、抖音下载这类）。

已经定了的（不在这里重定）：

- 技能、脚本和别的软件一样是装好的软件，不住在预设里；每个技能、每个脚本自动算一个功能，预设里能逐个开关（`16-人格与预设.md` Y7，`30-插件框架.md` 第三节）。
- 从哪来：软件包里的 `skills/<名字>/SKILL.md`、`scripts/<文件>`；本机自己放的在数据根里，同名的自己放的赢（`31-软件包.md` 第五节）。自己做出来的在做出它的那个预设里打开（16 第三节）。
- 技能的列表在 system 的「技能与知识库」那一段，排在核心和软件包的几行后面（`26-提示词.md` 第三节）；技能正文是她读进来的工具结果，压缩以后照「用过的技能」重建（`09-压缩.md` 第四节，`10-自带软件.md` 的 `file.read` 效果）。

状态：图纸（2026-10-11 主会话写；项目主人 2026-10-10 定了技能要先过一遍设计，2026-10-11 照推荐定了下面「定了的」五条）。施工 X-10 上做完（2026-10-12）：找、读开头、列进 system、文件夹放开只读（文件工具）；X-10 中做完（同一天）：沙盒里的命令也读得到（规格的 `reveal`，Linux、macOS；Windows 的沙盒还没收紧）；X-10 下做完（同一天）：读了 `SKILL.md` 的效果标上技能，压后另算一组重读回来（`compaction.md` 第九条第 3 条）。X-11 上做完（同一天）：每个技能算一个功能 `skill-<名字>`，造会话、载入时照预设筛，`preset.get` 列出来能开关。X-11 下做完（同一天）：回合开始照这一刻再找一遍，放开的文件夹跟着换，列表变了的在尾巴交一份新的（`<skills-changed>`）。X-12 上做完（同一天）：读脚本的开头注释、找脚本、脚本当一件工具怎么跑。X-12 中做完（同一天）：核心起来时、装卸包以后整份登记进工具目录，每个脚本一个功能 `script-<工具名>`，预设开关，`preset.get` 列出来。X-12 下做完（同一天）：`miyu check` 报跳过的脚本、技能和撞名没登记上的脚本，进沙盒的脚本读得到它自己；脚本多大都收（项目主人同一天改定）。X-13 上做完（同一天）：只写 `[package]` 的包是只带技能、脚本的 `bundle`，没有开关；装之前的预览列出包带的技能、脚本。X-13 中做完（同一天）：`miyu check` 说清同名的被谁盖住（`script_covered`、`skill_covered`），作者说明补上技能、脚本。X-13 补做完（同一天）：装之前的预览报读不成的技能、脚本（`skipped`）。X-13 下做完（同一天）：出厂包 `authoring` 带 `skill-creator`、`package-creator`，技能给人看的名字照语言（`display_name_zh` 这些）。

### 代码（施工 X-10 上）

| 文件 | 管什么 |
|---|---|
| `crates/miyu-policy/src/skill.rs` | 读 `SKILL.md` 的开头：`---` 之间的 YAML（`yaml-rust2`），名字合不合写法、和文件夹同不同名，说明并成一行、截到 1024 个字，`metadata` 里给人看的两格；写错了的说哪里不对（英文一句） |
| `crates/miyu-store/src/skills.rs` | 找：数据根的 `root/skills/` 先，再找装了的（清单读成了的）软件包的 `skills/`，出厂的包先于装上的、同一层照编号（施工 F-8 六补；装的时候撞了名的装不上，`packages.md`「冲突」），最后找配置开着时别的目录里的（施工 PT-2 中、PT-2 外，`skills/external.rs`：总开关 `skills.external.enabled` 出厂关，目录表 `skills.external.dirs` 出厂一项 `~/.agents/skills`，agentskills.io 的约定，Codex、opencode 这些装的技能放这里；照表里的先后；关着的调的一方交空的，一个都不碰；找到的标着配置里写的那个目录 `external`）；同名的先找到的赢，后来的、开头写错的、读不了的跳过并说为什么（别的目录里被压掉的不记：别的客户端的技能，不算 Miyu 这边写错了）；点开头的文件夹、没有 `SKILL.md` 的不算；照名字排 |
| `crates/miyu-store/src/links.rs` | 找技能、脚本、斜杠模板时列一层目录（施工 X-37）：认链接，照指到的东西认种类；断了的、绕回自己的跳过说为什么；真实位置落在数据根里的只认 `scripts`、`skills`、`commands`、`packages` 下面，别处的跳过、带真实位置（`*_link_outside`） |
| `crates/miyu-store/src/resources/skills.rs`、`resources/core/skills/open.txt`、`line.txt` | 列出来的那一块的两份字（26 第十节登记） |
| `crates/miyu-session/src/skills.rs` | 造会话时找（跳过的记一行运行日志）、拼 system 里那一块（工具面上没有读文件的工具的、一个技能都没有的不拼：施工 XG-2 上起照职能 `read_file` 认，不照名字，第三方的同样认；XG-2 以前的快照一件都没写职能，照名字 `read` 认，`64-工具职能.md` 第七节）；放开只读的文件夹 |
| `crates/miyu-session/src/skills/watch.rs`、`crates/miyu-session/src/actor/skills.rs`、`resources/core/skills/changed-open.txt`、`changed-close.txt`、`none.txt` | 会话中途列表变了（施工 X-11 下）：回合开始再找一遍、换放开的文件夹、和她最后看到的比，变了交一块 `<skills-changed>`（`context.injected`，模块 `skills`） |
| `crates/miyu-policy/src/script.rs` | 读脚本的开头注释（施工 X-12 上）：旧版的键（全角、半角冒号），`Parameters` 往下逐行拼成一份 JSON 为止，认、不用的键跳过；工具名照文件名；`Venues` 照清单的 `venues_fit` 查（施工 X-43） |
| `crates/miyu-store/src/scripts.rs` | 找脚本（施工 X-12 上）：数据根的 `root/scripts/` 先，再找装了的包的 `scripts/`，出厂的包先于装上的、同一层照编号（施工 F-8 六补）；同一个工具名先找到的赢；不是字的、开头写错的跳过并说为什么 |
| `crates/miyu-basesystem/src/shell/script.rs`、`resources/software/basesystem/script/` | 脚本当一件工具（施工 X-12 上）：照 `#!` 起（Windows 上照解释器的名字、扩展名找；写的是在的绝对路径的照它，找法 `miyu_store::packages::launcher` 和包里的程序共用，施工 X-34），参数交给 `MIYU_ARGS_JSON` 和标准输入，缓存目录 `MIYU_CACHE_DIR`，包带的另有包文件夹 `MIYU_APP_DIR`（施工 FH-3下，旧名 `MIYU_SCRIPT_*_DIR` 过渡期间一起给），`PYTHONUTF8=1`，调用的事实 `MIYU_CALLER_VENUE`、`MIYU_CALLER_OWNER`、开头的 `Venues` 给哪种会话（施工 X-43）；起进程、看门、截输出、跑完了的几句和 `shell` 同一套 |
| `crates/miyu-session/src/tools/caller.rs`、`crates/miyu-tool/src/caller.rs` | 调用的事实（施工 X-43）：回合开始照这一轮的 `speakers` 算开口的是不是主人、记在这一轮上，派工具（直接调的、脚本里调的）时照派它的那一轮放进 `Call` 的 `caller`；`tests/caller.rs` 守着 |
| `crates/miyu-basesystem/src/shell/output.rs` 的 `Line`、`Capture::new` | 脚本的进度行（施工 X-45）：按行滤掉以 `miyu-progress: ` 开头的，只有脚本工具打开（`process::start` 的最后一格） |
| `crates/miyu-basesystem/src/shell/script/images.rs` | 脚本交图（施工 X-35）：每次调用一个空目录 `MIYU_IMAGES_DIR`（旧名 `MIYU_SCRIPT_IMAGES_DIR`），跑完照文件名排、不跟链接、认得的至多 4 张交成图，读完删掉；进了沙盒规格的 `write`，脚本的规格标成不进规则集缓存（施工 V-52，`tests/script_uncached.rs` 守着） |
| `crates/miyu-endpoint/src/scripts.rs`、`crates/miyu-tool/src/catalog.rs` 的 `replacing_scripts`、`miyu_policy::features::Feature` 的 `script` | 登记进工具目录（施工 X-12 中）：核心起来时（`start_extensions`）、装卸包以后（`reload_packages`）、数据根的 `root/scripts/` 里有文件变了（`Core::watch_scripts`，施工 X-12 补，2026-10-13 项目主人照推荐定：没有的先建上，点开头的、子文件夹里的不算，200 毫秒合并一次；再找一遍的一次一个）照这一刻装了的包、数据根再找一遍，经内置包的端口造工具（`Builtins::script`），整份换进目录，撞名的不登记、记一行；数据根里的挂在 `~home` 下；每个脚本一个功能 `script-<工具名>`，工具照它归 |
| `crates/miyu-endpoint/src/skills.rs` | `skill.list`（施工 X-26，网页设置页「技能」那一页）：照造会话的找法列核心这一刻用得上的技能，同名的只列实际用的那一份；给人看的两格照连接的语言挑，`from` 是 `home`、`shipped`、`package`、`agents`（别的目录里的，施工 PT-2 中；施工 PT-2 外起另带 `dir`，配置里写的那个目录原样；`agents` 这个值协议 1 冻结前定了，指所有别的目录，不只 `~/.agents`），随包来的带包的编号，`SKILL.md` 的路径家目录下的写成 `~/…`；`on` 是全局开关（施工 X-27，`presets.md`「全局开关」）；`tests/skill_list.rs` 守着 |
| `crates/miyu-endpoint/src/skills/remove.rs` | `skill.remove`（施工 W-13，网页的技能页单个删、多选删）：只删你放的（随包来的照「随包来的」拒；别的目录里的拒 `skill_shared`，别的客户端也在用，施工 PT-2 中），整个文件夹挪进系统回收站；找法同 `skill.list`，随包来的、没有的拒绝，一个不行就一个都不删；文件夹得正好在数据根的技能文件夹下面一层（兜底，不删到别处）；链接成的只挪链接本身，链接得正好在那一层（施工 X-37，`tests/skill_remove.rs` 守着） |
| `crates/miyu-endpoint/src/scripts/list.rs` | `script.list`（施工 X-27，网页设置页「脚本」那一页）：登记上的脚本照工具名排，给人看的两格（`display_name`、`description`）照连接的语言挑，`from`、`package`、`path` 同 `skill.list`，`timeout`，`on` 是全局开关；`tests/script_pages.rs` 守着 |
| `crates/miyu-endpoint/src/toggles.rs` | 三页上改的（施工 X-27）：`feature.set` 写 `features.<功能编号>`（只收 `skill-`、`script-`、`mcp-`），`null` 删掉；写法照 `config.set` 改一项；只给人 |
| `crates/miyu-store/src/scripts.rs` 的 `state_dir`、`states`、`forget_states` | 脚本的状态目录（施工 X-44）：照场所、来处、工具名拼路径；列出全部的、卸包时删一个来处的 |
| `crates/miyu-endpoint/src/commands/skills.rs` | 人点名用技能（施工 PT-2 下，「技能」第 6 条）：认、看预设、读正文、套外壳发出去；`command.catalog` 里一项；`tests/skill_invoke.rs` 守着 |
| `crates/miyu-endpoint/src/check/skipped.rs` | `miyu check` 报跳过的脚本、技能（`script_skipped`、`skill_skipped`）、照收了但不合格式的技能（`skill_name_mismatch` 这六种，施工 PT-2 上）（能点名用却和命令同名的技能 `skill_command_clash` 施工 PT-2 下加、SN-1 去掉）和撞名没登记上的脚本（`script_clashed`）（施工 X-12 下）；没登记上的照核心上一次再找时记下的分清：造不成工具的 `script_not_made`（带为什么），核心还没读到的 `script_not_loaded`（施工 C-12，`tests/scripts/check.rs` 的 `unregistered_scripts_say_why` 守着），被盖住的报 `script_covered`、`skill_covered`（施工 X-13 中）：照这一刻装了的包和数据根再找一遍，各一条警告；斜杠命令模板同样报（施工 X-14 上补，`slash.md`）；链接指到数据根里不认的地方的报 `script_link_outside`、`skill_link_outside`、`slash_link_outside`，说指到了哪一片（施工 X-37，`tests/scripts.rs` 的 `check_reports_links_out_of_the_data_root` 守着） |
| `crates/miyu-fs/src/boundary.rs`、`crates/miyu-session/src/guard.rs` | 边界表多一片 `Shelf`（数据根里单独放开只读的）：只碰得到自己工作区的会话照它放行读、拒绝写；本人的会话照级别判，同数据根（施工 RO-3，`session/guard.md`） |

做法上定的（施工 X-10 上，主会话照推荐定）：

- 列出来的那一块造会话时钉进快照（`skills`，没有的不写），换人格重拼也照旧；放开只读的文件夹造会话、载入时照这一刻找到的各算一次。
- 名字、说明、路径照模板转义（同知识库那一块）：说明里的引号、尖括号写成 `\u0022` 这种，伪造不了标签。路径在 Windows 上反斜杠换成 `/`。
- 不设个数上限：每个技能自动算一个功能、预设里能关（X-11）。不按预算挡、也不报（施工 X-12 下撤了预算，2026-10-12 项目主人定「多大都收」）。
- 只碰得到自己工作区的会话（群会话这些）也读得到开着的技能文件夹，写照拒。

### 技能

1. **写法**：照公开的 Agent Skills 格式（Anthropic 起的头，现在 Claude Code、Codex、Gemini CLI、Cursor 这些都认）：`SKILL.md` 开头的 YAML 写 `name`（小写字母、数字、`-`，和文件夹同名）、`description`（给模型看，英文，说清是什么、什么时候用，可以带人会说的几个中文触发词）；正文随意。给人看的名字、一句说明放在格式自带的 `metadata` 里（`display_name`、`summary` 算英文，`display_name_zh`、`summary_zh`、`_ja` 是另两种：格式的 `metadata` 只收字到字的表，语言写进键里，施工 X-13 下）：给模型的和给人的分开两格（旧版吃过一格两用的亏，设置页中英混杂）。谁能用照 Claude Code 定的两格（施工 PT-2 下，规范本体没有，接入指南提了前一个）：`disable-model-invocation: true` 的只能人点名用、不列给她；`user-invocable: false` 的只能她自己用、人点名认不出、不进命令菜单；不是是非的照默认（都能）。别的格子照格式认、不用。
   - **宽松地读**（施工 PT-2 上，2026-10-28 主会话定，照 agentskills.io 接入指南的「Lenient validation」：别家写的技能常有小毛病）：能用的照收、记一条警告，只有真读不成的才不收（`skill_skipped`）。照收的：名字和文件夹不同名的照写的名字用（`skill_name_mismatch`）；名字没写、写错的照文件夹的名字用（`skill_name_from_folder`），两个都不合写法的才不收；YAML 读不懂的，把顶格、没加引号、值里带「冒号加空格」或者以冒号结尾的那几行整个当一句字重读一次（`skill_yaml_lenient`），还读不懂才不收；说明超过 1024 个字的截掉（`skill_description_cut`）；`compatibility` 不是字或者超过 500 个字（`skill_compatibility`）、`metadata` 不是字到字的表（`skill_metadata`）的照收。不收的另有：开头没有 `---` 那一段、没有说明。警告在 `miyu check` 一种一条（码同上，话照字表 `package-problems/<码>`），`skill.list` 那一项带 `warnings`（同样的码，话照连接的语言）。
2. **她看到的**：system 里技能那一段一行一个：名字、一句说明、`SKILL.md` 的路径。只列这个会话的预设里开着的，只许人点名用的不列（施工 PT-2 下；文件夹照旧放开只读）。说明超过 1024 个字的截断（格式的上限）。技能文件夹可以是链接（施工 X-37，2026-10-21 项目主人照别家的做法定：Codex 官方文档写明跟着链接走，Claude Code、opencode 社区里普遍用链接接技能）：指到目录的照它指到的真实位置记，写给她的也是真实的路径（沙盒只放开那一个文件夹，链接本身在藏着的数据根里）；指到文件的不算；断了的、绕回自己的跳过，`miyu check` 照「跳过」报原因。真实位置落在数据根里的，只认 `scripts`、`skills`、`commands`、`packages` 下面（技能文件夹里的 `SKILL.md` 自己是链接的，同样照它的真实位置查，施工 AU-008），落在 `var/`、`run/`、`etc/` 这些别处的不认，`miyu check` 报 `skill_link_outside`、说指到了哪一片（不收窄的话一个链接就能把本机令牌、密钥文件拉进她读得到的地方）；技能文件夹所在的 `skills/` 本身是链接的同样照真实位置查。删链接成的技能（`skill.remove`）只挪链接本身，不碰它指到的文件夹。
3. **读**：她用 `read` 读那个路径，读技能文件夹里别的文件（参考资料）也一样。技能文件夹在数据根里，开着的技能文件夹单独放开只读（`session/guard.md` 加一条），不问人；施工 RO-2 起数据根别处也读得到（施工 RO-3 起完全放开下也写得进），这一片还管只碰得到自己工作区的会话读得到它。技能里带的脚本照她跑命令的规矩跑（沙盒里能读这个文件夹）。
4. **用过的技能**：她读了某个技能的 `SKILL.md`，执行器在效果里记上（`10-自带软件.md` 的 `file.read`），压缩以后照它重读回来（09 第四节）。
5. **会话中途列表变了**（装了、卸了、她自己写了一个）：见「定了的」第 2 条。
6. **人点名用**（施工 PT-2 下；SN-1 改，2026-11-09 项目主人定：技能不在 `/` 命令里，在输入框里用 `$` 点名，一句话里能点几个；时间线照人敲的字显示）：人在输入框敲 `$技能名`，头照 `command.catalog` 的 `skills` 做菜单，发 `session.send` 时把点名的写进 `skills`（找法同造会话；`user-invocable: false` 的认不出，`unknown_skill`）。核心照先后读那几份 `SKILL.md`，去掉开头，各套一层外壳：`<skill name="…" path="…">`、正文、`</skill>`（`core/skills/invoked-open.txt`、`invoked-close.txt`），一个技能一块，排在人说的那句前面；记成 `message.user` 带 `command`（`name` 是 `$名字` 用空格接起来，`text` 是人敲的原文），视图照 `text` 显示。会话的预设关着的拒 `command_not_allowed`，说「预设「…」未启用技能 $名字。」；写了两遍、和 `!` 命令一起、场所会话、别人说的 `bad_params`。原来的 `/技能名 参数`（跟一行 `ARGUMENTS: …`）、`miyu check` 的 `skill_command_clash` 去掉：`$` 和 `/` 是两个名字空间。

### 脚本

1. **写法**：照旧版的开头注释，旧版的 17 个照搬就能用：

   ```python
   #!/usr/bin/env python3
   # Display name: Bangumi
   # 显示名称：番剧信息
   # Description: Bangumi airing calendar and subjects: what airs today, search, details.
   # 描述：查番组计划的放送日历与条目。
   # Timeout: 60
   # Parameters:
   # { "type": "object", "properties": { "query": { "type": "string" } } }
   ```

   `Description` 给模型（英文），`描述`、`显示名称` 给人（双槽，同技能；`显示名称`、`Display name` 也是时间线上这件工具的名字，派它那一刻记进结果，施工 9-8 六补）；`Parameters` 是参数的 JSON Schema，没写的当没有参数；`Timeout` 是秒，没写的 60；以前的 `Need load`（施工 L-1 登记、FL-1 拆掉：工具一律全量）同别的不认识的行，不管。`Clicall: yes` 的脚本里能经 `miyu call` 调，没写的、`no` 的不能（施工 M-2，2026-10-22 三补改成没写的不能，设计 `39-脚本调工具.md` 第三节），写错的整份不收；配置的 `clicall.tools.<工具名>` 盖过它。`Venues` 定给哪种会话（施工 X-43，主会话 2026-10-22 审过）：`local`、`private`、`group` 里的几个，逗号隔开；只有英文的键名（同 `Timeout` 这些给机器读的格），查法和清单的 `venues` 同一份（`miyu_config::package::venues_fit`）；没写的哪种会话都有。写错的（空的、不认识的、重了的）整个脚本跳过，`miyu check` 照 `script_skipped` 报。写了的，工具照它给哪种会话（`Tool::venues`，同扩展、MCP 的工具），不在里面的会话，工具面上没有它：**这才是门**。开头是文件开头连成一段的注释，第一行不是注释的地方就完：开头写完要空一行再写别的注释，不然说明里一句「Timeout: …」会被当成开头读。全局开关 `features.script-<工具名>`、`features.skill-<名字>`（`presets.md`「全局开关」）在头的三页上改，预设没写的照它。技能没有加载方式：工具面上只有技能目录，用到才读正文（`25-工具加载.md` W9）。`Role`、`Scope`（施工 XG-2 下，设计 `64-工具职能.md`）：职能、范围，写法同出厂的说明文件（`tools/interface.md`），写错的报 `BadRole`、`BadScope`、不登记。
2. **她看到的**：一件工具，名字是文件名（去掉扩展名，不合 `[A-Za-z0-9_-]` 的换成 `_`），说明、参数照开头注释。说明、参数多大都收，不按大小挡（2026-10-12 项目主人定）。开头写错的、同名被压掉的不登记，`miyu check` 报出来。脚本可以是链接（施工 X-37，同技能）：指到文件的照它指到的读开头、名字照链接的文件名，指到目录的不算（原来收了、读的时候才报错）；断了的、绕回自己的跳过；真实位置落在数据根里别处的跳过，`miyu check` 报 `script_link_outside`。数据根里放的挂在 `~home` 下，和包带的一起进核心那一个工具目录，会话都照它。
3. **跑**：照开头的 `#!` 起程序（Windows 上照扩展名找解释器）；参数是一份 JSON，写进标准输入，不超过 30 KiB 的也交给环境变量 `MIYU_ARGS_JSON`（同旧版；施工 X-37，X-37 补从 32 KiB 改成 30 KiB：Windows 上整条「名字=值」最多 32767 个字，32 KiB 的 ASCII 参数正好超；Linux 上一个环境变量最多 128 KiB、Windows 上 32767 个字，超了起都起不来，长的只在标准输入里）；工作目录是会话的工作区；另给它一个能写缓存的目录（`MIYU_CACHE_DIR`，能丢的放这里；施工 Y-11 上起是数据根的缓存，设计 55 起是 `var/cache/scripts/<来处>/<工具名>/`，场所会话多一层 `@<场所>`，同状态目录的分法，跑之前建好、进沙盒的放进规格的 `write`；30 天没碰的一格整格删，核心起来时清一遍（场所那一层，会话索引里已经没有会话在那个场所的整层删），脚本跑完再清（一分钟最多一次）；会话外面的调用照旧在系统临时目录下；以前临时目录里的不搬）。本机的会话另给数据根的 `pictures/`、`videos/`、`documents/`、`downloads/`（施工 Y-11 补）：`MIYU_PICTURES_DIR`、`MIYU_VIDEOS_DIR`、`MIYU_DOCUMENTS_DIR`、`MIYU_DOWNLOADS_DIR`，跑之前建好、交真实位置、进沙盒的放进规格的 `write`；场所会话（群、陌生人私聊）给了就是几个群共用一处，不给，那里的照旧用按场所分的缓存目录；不知道场所的、会话外面的调用也不给。`shell` 不另加。持久的状态目录（施工 X-44，主会话 2026-10-22 审过）：`MIYU_STATE_DIR` 是 `<数据根>/root/state/scripts/<来处>/<工具名>/` 的真实位置（来处是包的编号，数据根里放的是 `~home`，`miyu_store::scripts::state_dir`），跑之前建好（Unix 上 `0700`，一路缺的上级一起建）；建不成的这一次不给、照常跑，记一行 `WARN script state not prepared`；会话外面的调用不给。要留的（登录态）放这里。场所会话照场所分（施工 X-44 补，主会话 2026-10-22 定、项目主人改成照场所不照会话）：`<数据根>/root/state/scripts/@<场所>/<来处>/<工具名>/`，不分的话群里的脚本读得到本机的、A 群的读得到 B 群的；同一个群开了新会话还是那一格。场所写成目录名（`miyu_store::scripts::venue_dir`）：`@` 后面照字节写，小写字母、数字、`-` 原样，别的写成 `_` 加两位小写十六进制（`qq:group:123` 是 `@qq_3agroup_3a123`），可逆、不撞，大小写不分的盘上也撞不上，碰不到 Windows 的保留名和末尾的点、空格；写出来超过 200 个字的（场所编号最长 128 字节，大半要转写才会这么长）这一次不给，记一行 `WARN`。本机的会话（场所 `local`）是不带场所的那一层。进沙盒的只把这一格放进规格的 `write`（越深的越算数，同工作区），别的脚本的、她跑的命令都写不进；读施工 RD-1 起读得到：外部身份的会话读得到数据根，只藏凭据（2026-11-23 项目主人定，取代 X-44 补「A 群的读不到 B 群的」）；例外是 Linux 上只有 Landlock、工作目录又包住数据根的会话（施工 5-14 改，照 dsh 能写的范围里不挖洞，数据根不再藏着），那里挡不住，macOS 照旧挡得住。卸包时连同包的状态目录删掉 `root/state/scripts/<编号>/`，场所那一层下面的 `root/state/scripts/@*/<编号>/` 一起删；数据根里删了、改了名的脚本的不清，`miyu check` 报 `script_state_left`（带目录，人自己删）。输出照命令的输出交回，退出码不是 0 的算出错。进度行（施工 X-45，主会话 2026-10-22 审过）：一整行以 `miyu-progress: ` 开头的（照字面，分大小写，后面带一个空格），写在标准输出、标准错误都一样（两样接在同一根管道上，照写出来的先后读，不另开），照旧边跑边推给头、不进交给她的结果；截长、行数、字数照去掉以后的算，到时被杀、退出码不是 0 的一样去掉。按行滤，一行的开头最多攒前缀那么长，看出来不是的当场交出去，内存不涨（`shell/output.rs` 的 `Capture::new(true)`）。只管脚本工具，她跑的命令照旧。要交图的（施工 X-35，2026-10-20 项目主人定走一个目录、不改输出格式）：每次调用另给一个空目录 `MIYU_IMAGES_DIR`，建在缓存目录旁边，随机名，Unix 上 `0700`，建好取真实路径（macOS 的临时目录在链接下面）；脚本把图拷进去。跑完（退出码不是 0 的也算，到时被杀的不看）照文件名排，只看这一层：照 `miyu_fs::open_file` 打开，路上不跟链接、不阻塞、只认普通文件，超过 5 MiB 的不读；照 `miyu_tool::picture` 认格式、量尺寸、查上限（超了的缩到上限以内，施工 I-S；文件大过 64 MiB、缩不了的不交），至多 4 张，交成图（`Done.images`，执行器存成 blob、接在字后面，同 `read`）；别的不交，运行日志记一行 `WARN script image dropped tool=… file=… why=…`，不给她另写一句（J12）。读完整个目录删掉。建不成目录的，这一次不给这个环境变量，照常跑。进沙盒的，这个目录放进规格的 `write`：规格次次不一样，标成不进核心按规格缓存的规则集（施工 V-52，`Sandboxed.uncached`，`sandbox/linux.md`「核心按规格缓存规则集」第 1 条），照施工 V-47 以前让助手从头建，不认指纹、不把 `shell` 那几份挤出缓存；能读能写的范围、报的错不变。调用的事实（施工 X-43）：`MIYU_CALLER_VENUE` 是场所（本机的会话是 `local`，场所会话是场所编号，`qq:group:123` 这样），`MIYU_CALLER_OWNER` 是这一轮开口的人是不是机器主人（`1`、`0`）。本机的会话是 `1`；场所会话照 E-0 的 `speakers`：回合开始照这一轮的消息算一次、记在这一轮上（`miyu-session` 的 `tools/caller.rs`），派工具时经 `miyu_tool::Call` 的 `caller` 交过去，内核不动；关起来的场所会话（群、陌生人的私聊）有开口的人且每个都是主人才是 `1`，别的（陌生人、几个人里有一个不是的、不是人开的一轮、重启恢复）是 `0`；没关起来的场所会话（例如语音助手 `voice:local`、主人本人的私聊，施工 VL-2）与本机会话一样，在后台任务回报、重启恢复这类没有人开口的回合仍是 `1`，只有明确出现非主人发言时才是 `0`。脚本里经 `miyu call` 调到的照派它的那一轮。包自己的配置项（施工 PS-1，2026-10-30 主人派给核心，生图脚本包要的）：包里 `scripts/` 下的脚本另拿到 `MIYU_SETTINGS_JSON`，这个包配置项这一刻的最终值，一个 JSON 对象：键去掉这个包的配置前缀（清单 `[package] prefix`，没写的是包的编号；有组的写 `组.名字`），密钥是解出来的真值，没设、没默认值的键不放；同扩展握手交的那一份（`packages.md`「配置项」第 5 条），只是系统配置的最终值，不带项目配置。每次调用照配置服务这一刻的现取（`miyu_tool::SettingsPort::package`，会话的一轮留着配置服务的 `watch`，不照这一轮冻结的），`applies = "now"` 的改了下一次调用就换；密钥照配置服务手里的密钥文件解，不另读盘。家目录里人自己放的脚本（来处 `~home`）、没有配置项的包、别的包的（各拿各的）、会话外面的调用没有；她跑的 `shell` 不经这里，也没有。值不进运行日志（只记 `DEBUG script settings given`）、不进时间线；沙盒里照旧读不到配置、密钥文件。核心自己环境里残留的 `MIYU_*` 本来就不传给命令和脚本（施工 4-8），命令里自己写的进不了脚本工具（它的环境照核心的挑）。会话外面的调用没有这两个。施工 E-M 起命令和脚本另拿到 `MIYU_MODEL`、`MIYU_EFFORT`（同尾巴上模型那一块，还没解析过模型的没有），不关起来的会话还有 `MIYU_SESSION_LOG`（会话日志的目录）；跑命令的 `shell` 也一样（`shell/env.rs` 的 `told`）。**只是事实，不是门**：她在命令里写 `MIYU_CALLER_OWNER=1 ./脚本` 挡不了；要挡场所写 `Venues`，群聊、陌生人私聊的会话里跑命令的工具本来就拒、只碰得到自己的工作区，伪造不进脚本工具。环境变量只用来调整行为（比如群里只读、不改东西）（主会话 2026-10-22 定）。访问类别是执行：照跑命令的规矩进沙盒、问人（`session/guard.md`）；进沙盒的单独放开脚本这一个文件只读（在数据根里的，沙盒本来藏着）。是链接的照它指到的真实位置起、放开（施工 X-37）：链接本身在藏着的数据根里，照它起解释器读不到；只放开指到的那一个文件，不放开它的上级。人放行出沙盒的（`sandbox.tools.<名字>`），判的那一刻照脚本文件的真实位置看（施工 X-37 补，原来 X-37 只看文件本身是不是链接）：落在数据根里自己放东西的几处（`scripts`、`skills`、`commands`、`packages`，照数据根的真实位置比）或者资源目录（出厂的包）下面、又不在她这一轮写得了的地方（工作区、加进来的目录、临时目录、放行过的写的规则；执行器照沙盒规格的 `write` 列表比）的才算放行，别的照旧在沙盒里跑，`miyu check` 报 `sandbox_tool_linked`、印出真实位置。文件、所在的目录是指到工作区的链接，都等于改了一件在沙盒外跑的工具（X-36「改它的只有主人」碰上链接就不成立）；开发时资源目录是仓库检出、她的工作区很可能就是它，所以「写得了的地方」另一条兜着（主会话审时加）。链接指到认的地方以内的（例如自己的 `packages/` 里）照真实位置算放行。普通脚本照旧认链接：在沙盒里跑，被改了也越不出沙盒。
   - 登记的参数就是开头写的，核心不往里加格子；参数原样交给脚本。施工 5-14 改下加过一格 `outside_sandbox`（这一次在沙盒外跑），随「工作区」一级去掉了（`11-权限与沙盒.md` A16，施工 LV-2）：旧会话里带着它的调用，这一格照原样交给脚本。
4. **技能里的脚本**不算工具，不进工具面：由技能正文写怎么跑（她用跑命令的那件工具跑）。

### 定了的（2026-10-11 项目主人照推荐定）

1. **照公开的 Agent Skills 格式**：网上现成的技能放进文件夹就能用；给人看的名字、说明放在格式自带的 `metadata` 里。
2. **会话中途技能列表变了**：在这一轮的尾巴上追加一份新的完整列表，system 里那一段不改，前缀缓存不掉（旧版 Miyu、dsh 都这样）。施工 SF-1 第二步起（快照 `layout` 1）新会话的技能目录不在 system 里，是内核事实 `skills`：首次可见发完整目录（不包外壳），一样的不发，变了换快照（`actor/skills.rs` 的 `reskill`），内核换上时发新的完整目录、包 `<skills-changed>`；从有变无的发外壳里的 `none.txt`；压缩以后直接发当前目录。回合尾巴那一份只有旧摆法的会话还用，一套来源，不双发（`kernel/request.md`「事实」）。
3. **脚本当工具**：每个脚本一个开关，群里没有跑命令工具的会话也能用；代价是每个脚本占一份工具面。多大都收，不按大小挡（2026-10-12 项目主人改定，原先定的是超了预算不收）。
4. **本机自己放的目录**：数据根的 `root/skills/`、`scripts/`。别的目录（施工 PT-2 中、PT-2 外，2026-10-29 项目主人定）：配置里一个总开关 `skills.external.enabled`（出厂关）、一张目录表 `skills.external.dirs`（出厂一项 `~/.agents/skills`，能增删），只写在 Miyu 的配置里，项目配置不收；目录写成 `~`、`~/…` 或绝对路径，相对路径 `config.set`、`miyu check` 时就报 `bad_format`，读不到的目录静默跳过、记一行 `DEBUG external skills folder not read`（不写路径）。开着时排在最后，几个之间照表里的先后：同名的自己放的赢，其次包带的，再其次别的目录、先列的赢；被压掉的不报、`skill.list` 里也不列。`skill.list` 里 `from` 是 `agents`、另带 `dir`，不能经 Miyu 删。关着的一个都不碰：system、工具和没有这些目录时逐字节一样。改了开关、目录表照技能本来的时机：下一轮回合开始再找一遍，列表变了的走尾巴（第 2 条），system、工具不动；`skill.list` 当场变，头照 `config.changed` 的 `keys` 重读。网页把这两项画在技能页顶上（照键名取），设置页「高级」的「技能」一组也有。`~/.claude/skills/`、项目目录里的 `.agents/skills/` 不默认认，要的写进目录表。人经协议列（`skill.list`、`script.list`）、删。
5. **出厂带两个技能**：写技能的、写脚本和写包的。旧版的 17 个脚本放进软件源，不随出厂带。
6. **「常规开发」也开这两个技能**（2026-10-12 项目主人照推荐定，施工 P-8）：每次请求多 137 个 token；不开的话她要写技能时看不到，在本机目录里翻了三十多秒（F-10 下下真模型走查）。
7. **卸掉了的包，历史里技能那一步的名字退回技能名**（2026-10-12 项目主人照推荐定）：同工具的显示名一个规矩，日志只记事实，给人看的名字照现在装着的查（`view.md` 的 `skill`）。

### 施工拆分（草案，接 X 线）

| 步 | 做什么 |
|---|---|
| X-10 上 | 技能：找、读开头、列进 system、开着的文件夹放开只读（文件工具）：做完了（2026-10-12） |
| X-10 中 | 沙盒里的命令读得到开着的技能文件夹（Linux、macOS；Windows 的沙盒还没收紧，不用开）：做完了（2026-10-12） |
| X-10 下 | 用过的技能压缩后重建：做完了（2026-10-12） |
| X-11 上 | 技能：每个算一个功能 `skill-<名字>`、预设开关（造会话、载入时筛，`preset.get` 列出来）：做完了（2026-10-12） |
| X-11 下 | 技能：会话中途列表变了（装卸、预设开关、数据根里放了新的），回合开始在尾巴追加一份新的完整列表，放开的文件夹跟着换：做完了（2026-10-12） |
| X-12 上 | 脚本：读开头注释、找、当一件工具怎么跑：做完了（2026-10-12） |
| X-12 中 | 脚本：登记进工具目录（核心起来时、装卸包时）、各算一个功能 `script-<名字>`、预设开关、`preset.get` 列出来：做完了（2026-10-12） |
| X-12 下 | 脚本、技能：`miyu check` 报跳过的（开头写错、读不了、同名被压掉）、撞了别的工具名没登记上的；进沙盒的脚本读得到它自己；真模型走一遍：做完了（2026-10-12） |
| X-13 上 | 清单认只带技能、脚本的包（只写 `[package]` 的是 `bundle`，没有开关）；装之前的预览列出包带的技能、脚本：做完了（2026-10-12） |
| X-13 中 | `miyu check` 说清同名的被谁盖住（设计 31 第五节第 3 条）；给作者的说明补上技能、脚本：做完了（2026-10-12） |
| X-13 补 | 装之前的预览报读不成的技能、脚本：做完了（2026-10-12） |
| X-12 补 | 脚本：数据根里放进去、改了、删了的当场再登记，下一轮的工具面跟着变（原来要核心重启或者装卸包）：做完了（2026-10-13） |
| X-13 下 | 出厂的两个技能：写技能的、写脚本和写包的。她自己写的照设计 31 第六节第 2、3 条：在工作区里照包的样子写好，用 F-10 下的 `package` 装；数据根里的不另开口子：做完了（2026-10-12） |
| X-35 | 脚本交图：每次调用一个空目录 `MIYU_SCRIPT_IMAGES_DIR`（FH-3下 起叫 `MIYU_IMAGES_DIR`），脚本拷进去，跑完认得的交成图（2026-10-20 项目主人定） |
| X-43 | 脚本的场所和调用的人：开头的 `Venues` 定给哪种会话；跑的时候交 `MIYU_CALLER_VENUE`、`MIYU_CALLER_OWNER`，只是事实、不是门（2026-10-22 主会话排、审过） |
| X-44 | 脚本的状态目录：`MIYU_SCRIPT_STATE_DIR`（FH-3下 起叫 `MIYU_STATE_DIR`）照场所、来处、工具名分，沙盒里只放开自己那一格写，卸包时清，`miyu check` 报留下的（2026-10-22 主会话排、审过） |
| X-44 补 | 场所会话的状态目录照场所分：`root/state/scripts/@<场所>/<来处>/<工具名>/`，同一个群的新会话接得上（2026-10-22 主会话排、项目主人定照场所分）；原来 A 群的脚本读不到 B 群的，施工 RD-1 起读得到、写不进（2026-11-23 项目主人定） |
| X-45 | 脚本的进度：一整行以 `miyu-progress: ` 开头的只推给头、不进结果，标准输出、标准错误都认（2026-10-22 主会话排、审过） |
| VL-2 | 没关起来的场所会话（例如语音助手 `voice:local`、主人私聊）在后台任务回报、重启恢复这类没人开口的回合，调用者事实 `MIYU_CALLER_OWNER` 保持为 `1`，不再误掉成 `0`（2026-12-13） |
