## 权限策略

### 是什么

执行前那条链的默认实现，模块编号 `permissions`。工具报出这次调用要碰的路径，换成真实的位置、查边界表，每一条照实际生效的那一级判，合起来照最严的：有一条拒绝就拒绝，有一条要问人就问人。不报路径的调用，照它做什么判：执行命令，完全放开放行、不进沙盒；只读时沙盒能用就放行、在只读沙盒里跑（执行器写规格，`session/tools.md`），用不了的问人（施工 5-4 上；A16 起只剩只读、完全放开两级，施工 LV-1）。

### 在哪

| 代码 | 管什么 |
|---|---|
| `crates/miyu-session/src/guard.rs` | 判一次调用：实际生效的那一级、判法表、不报路径的、问人时提的规则和说明、拒绝 |
| `crates/miyu-fs/src/resolve.rs` | 换成真实的位置，`~` 接家目录（`fs.md`） |
| `crates/miyu-fs/src/boundary.rs` | 边界表：一个真实的位置落在哪一片（`fs.md`） |
| `crates/miyu-policy/src/guard.rs` | 拒绝时写给她的两句，造会话、载入时从策略快照里拿 |
| `resources/core/permissions/unresolvable.txt`，`resources/core/tool-results/read-only.txt` | 两句的原文（写数据根的那两句 `forbidden.txt`、`forbidden-kb.txt` 施工 RO-3 删了） |
| `resources/core/permissions/not-in-venue.txt`（施工 O-31 前） | 本机的会话里拒绝在场所里做的事的那一句：不进策略快照，本机的会话造、载入时读（`crates/miyu-session/src/open.rs` 的 `place`） |
| `crates/miyu-session/src/guard/untargeted.rs` | 不报路径的调用（第四条）：照访问类别、在场所里做的事（施工 5-18 从 `guard.rs` 挪出来：那边到了 500 行） |
| `crates/miyu-session/src/guard/hazardous.rs` | 认出了毁灭性命令的怎么判：拒，报的路径已经拒了的照拒（施工 X-10 上从 `guard.rs` 挪出来时叫 `asking.rs`，还管报路径的问人、放行规则，施工 PV-RM 随私密目录去掉，改名；问人的那一路施工 SEC-8 去掉） |
| `crates/miyu-session/src/guard/confined.rs`、`resources/core/permissions/outside-workspace.txt`、`no-commands.txt`（施工 5-12） | 只碰得到自己工作区的会话（第四条末）：判在不在工作区、拒绝时的两句；两句同样不进策略快照，这种会话造、载入时读 |
| `crates/miyu-policy/src/hazard.rs`、`hazard/lex.rs`、`hazard/rules.rs`（施工 5-17）、`hazard/vars.rs`（施工 5-17 再补：同一条命令里赋过值的变量）、`hazard/fresh.rs`（施工 HZ-2：同一条命令里 `mktemp` 刚建的临时路径） | 毁灭性的命令照规则认（第四条末）：纯的判法，拆命令、剥外壳、照字面判目标，交回最先认出的那一种；工具经 `Tool::hazard` 报给这里 |
| `crates/miyu-session/src/settings.rs` 的 `ConfirmSettings`（施工 CD-1） | 等人确认等多久 `permission.confirm.timeout`：交给内核，不进权限策略（受保护的命令那五项开关施工 SEC-8 去掉） |
| `crates/miyu-session/src/default_workspace.rs`（施工 5-14） | 工作目录对应的工作区：太宽的退回这个会话的默认工作区（`miyu_fs::workspace_of`），权限策略、沙盒共用 |
| `crates/miyu-session/src/actor.rs` | 动作「过执行前的链」交给它，当场判（`session/actor.md`） |

### 对外的样子

在 crate 里面，不对外。一个会话一份，造会话、载入时造：工具目录、数据根、系统的家目录（读不出来的是空的）、拒绝时的两句、这台机器上的沙盒能不能用（核心起来时探的，`core.md`；施工 5-4 上）、会话在不在场所里（`Place`，施工 O-31 前：场所是 `local` 的是本机的会话，带着拒绝的那一句；读不出那一句的造不成、载入不了，`shipped text not readable`）。

判一次交进来的：工具名、修正过的参数、这一轮的工作目录、实际生效的权限（级别 `level`，只读开关 `read_only`）。交回的结论（`Verdict`）：

| 结论 | 带什么 |
|---|---|
| `Allow` 放行 | |
| `Deny` 拒绝 | `module`：`permissions`；`text`：写给她的一句；`human`：给人看的说法 |
| `Ask` 要问人 | `module`：`permissions`；`access`：这件工具的访问类别；`rule`：施工 PV-RM 起权限策略都不提（报路径的调用不再问人）；`detail`：给头看的说明 |

实际生效的那一级：

| 那一级 | 什么时候 |
|---|---|
| 完全放开 | 级别是 `full`，只读开关关着 |
| 只读 | 只读开关开着；或者级别不认识，按最严的算 |

A16 起只剩这两级（`11-权限与沙盒.md` A16，施工 LV-1），代码在 `crates/miyu-session/src/guard/levels.rs`（`Effective`、`mark`）。

边界表的几片（`Zone`）：

| 片 | 是什么 |
|---|---|
| 能读能写（`Writable`） | 工作区、加进来的目录（施工 5-10 上）、临时目录 |
| 只能读（`Readable`） | 系统目录、工具链目录（只禁写的名单、受保护的路径在施工 LV-5 去掉了，`11-权限与沙盒.md` A17：工作区里的 `.git/hooks` 这些照工作区算） |
| 数据根（`DataRoot`） | Miyu 的数据根：本人的会话照级别判，同别的目录（施工 RO-3，2026-11-17 项目主人定：文件工具拦得住、命令拦不住，等于没保护；施工 RO-2 到 RO-3 之间读得到、哪一级都写不进，再以前叫 `Forbidden`、读写都拒）。只碰得到自己工作区的会话读得到、写不进，凭据那几处（`DataRoot::secret_places`：`etc/private/`、`run/`）和包住它们的目录连读都拒（施工 RD-1，2026-11-23 项目主人知情后定：会话记录、记忆、知识库、别的群的东西都读得到；原来读写都拒）；头那一边的端点照它不给 |
| 单独放开只读（`Shelf`） | 数据根里开着的技能文件夹（施工 X-10 上，`skills.md`「技能」第 3 条）：造会话、载入时照这一刻找到的技能放（`Guard::with_shelves`） |
| 边界以外（`Outside`） | 别的 |

### 怎么走

**1. 判一次调用**

1. 工具目录里没有这件：放行，执行时再报现在用不了（`session/tools.md`）。
2. 问工具这次调用要碰的路径、是读是写（下表）：只看参数，不碰磁盘，她看过的不交给它。参数不对的，工具交回空的，执行时再报错。
3. 一条都没有：照它做什么判（第 4 条）。
4. 这一轮的工作目录也换成真实的位置（头报来的可能是 `~`）；换不成的照原样用。
5. 造边界表（第 2 条）。
6. 照工具报的先后，一条条判：
   1. 换成真实的位置：碰的是这一条本身的（`itself`，现在只有 `trash`），照 `resolve_itself`：上级换成真实的位置，再接上最后一段的原样，链接判的是链接本身在哪；没有名字可碰的（`.`、`..`、`~`），照整条换。别的：相对的照工作目录接上，`~` 自己、`~/` 开头的（Windows 上 `~\` 也算）照家目录接上，`~alice` 不算；链接、Windows 的目录联接照它们指向的地方算；还不存在的，照最近的、已经存在的上级目录算（`fs.md`）。换不成：拒绝，写明是哪一条、为什么，后面的不判了。
   2. 查它落在哪一片。
   3. 照判法表（第 3 条）：拒绝的，当场拒绝，后面的不判了；放行的，看下一条。
7. 都判完了，放行。报路径的调用只有放行、拒绝两种（施工 PV-RM，2026-11-16 项目主人定去掉私密目录：只读就是完全放开减去写）；施工 D-1 起的「放行过的不问」（内核交来的 `grants`、按路径比放行的范围、私密目录里的只认私密目录里的规则）随它去掉：没有要问人的路径，也就没有要比的规则。内核照旧把 `grants` 交来，权限策略不看。
8. 拒绝时说的是照先后第一条被拒的那一条。
10. 在阻塞线程里判，actor 等它判完，再把「链判完了」送进内核（`session/actor.md`）：换真实的位置、造边界表都碰磁盘，不占跑异步任务的线程，慢盘上只让这个会话自己等（施工 4-9 再补四下：原来当场在 actor 的异步线程里判）。
11. 第 6 条换成的真实位置（照判的先后，判到拒绝的那一条为止）连同结论一起交回（施工 5-18）：actor 交给执行器记下，派的时候放进 `Call.checked`，工具只碰这几个（`session/tools.md` 第 1 条、`tools/interface.md`「三、要碰的路径」第 4 条）。判的和碰的是同一次换出来的：工具自己再换一次、和判过的对不上，就是判完以后路径上的链接被换过，不碰。

| 工具 | 报的路径 | 读还是写 |
|---|---|---|
| `read` | `file_path` | 读 |
| `glob`、`grep` | 搜的地方（`tools/glob.md`、`tools/grep.md`） | 读 |
| `write`、`edit` | `file_path` | 写 |
| `trash` | `file_path`，碰的是这一条本身 | 写 |
| `shell` | 不报 | |

**2. 边界表**

1. 几片：工作区每判一次照这一轮的工作目录；别的几片造权限策略时（造会话、载入时）照那时的环境读一次，以后照它（施工 4-9 再补四下：原来每判一次重读环境变量）：
   - 工作区：这一轮的工作目录；太宽的（`miyu_fs::too_wide`：根目录、数据根里的，Windows 上还有家目录、包含数据根的，施工 5-14 改）是这个会话的默认工作区（施工 5-14，`default_workspace.rs`；子会话、分叉出来的用 `session.created` 的 `workspace_from` 那一个），用到时建好：边界表不算不存在的那一片。相对路径照旧从工作目录算。
   - 加进来的目录：这一轮的，每一个都照工作区算（施工 5-10 上）。太宽的，协议端点已经拒绝了。
   - 数据根。
   - 临时目录：系统的临时目录。
   - 只能读的：下表的系统目录；家目录下的 `.cargo`、`.rustup`、`.npm`、`.gitconfig`；环境变量 `CARGO_HOME`、`RUSTUP_HOME` 设了、不是空的，它们指到的地方。家目录不知道的，工具链目录只算环境变量指到的。
2. 每一片也换成真实的位置；不存在、换不成的那一片不算。
3. 照这个先后，先对上的算：
   0. 最深的那一片算（施工 5-14 改）：工作区是 `~` 这种包住数据根、开着的技能文件夹的，那几处照下面它们自己那一条算；工作区落在它们里面的才照第 1 条。
   1. 在工作区里：能读能写。
   2. 在数据根里：数据根那一片。工作区退回到了数据根里的 `root/workspace/` 的，那一片照第 1 条算。
   3. 在加进来的哪一个目录里：照第 1 条（施工 5-10 上）。排在数据根后面：落进了数据根的（报来以后被换成了链接），照数据根算。
   4. 在临时目录里：能读能写。数据根可能就在临时目录里（测试、`MIYU_HOME` 指到那里），所以数据根排在前面。
   5. 在只能读的哪一片里：只能读。
   6. 别的：边界以外。
4. 在不在里面，照路径一段一段比：`/a/bc` 不在 `/a/b` 里；这一片自己也算在里面。
5. 大小写：macOS、Windows 上，判在不在数据根里不分大小写，免得换个大小写就绕过去；判在不在工作区、临时目录、只能读的那几片里，照原样比：拿不准的落到边界以外，多问一次人，不会多放行。

| 平台 | 系统目录 |
|---|---|
| Linux | `/usr`、`/bin`、`/sbin`、`/lib`、`/lib32`、`/lib64`、`/etc`、`/opt` |
| macOS | `/usr`、`/bin`、`/sbin`、`/System`、`/Library`、`/Applications`、`/opt`、`/etc`（真实的位置在 `/private/etc`，换过就对上了） |
| Windows | `%SystemRoot%`、`%ProgramFiles%`、`%ProgramFiles(x86)%`，没设的、空的不算 |
| 别的 Unix | 一个都没有：要读就问人 |

**3. 判法表**：一条路径，照实际生效的那一级；本人的会话不看落在哪一片（施工 RO-3 起），边界表只给只碰得到自己工作区的会话用（第四条末）。

| 这一条是 | 完全放开 | 只读 |
|---|---|---|
| 读（数据根、技能文件夹也是） | 放行 | 放行 |
| 写（数据根、技能文件夹也是） | 放行 | 拒绝：只读 |

所以报路径的调用不问人（施工 LV-1 去掉了工作区那一列；施工 PV-RM 去掉了最后一种：只读时读私密目录）。数据根的读施工 RO-2 起放行，写施工 RO-3 起完全放开下放行（2026-11-17 项目主人定：文件工具拦得住、命令拦不住，等于没保护；只读照旧哪儿都不写）。删整个数据根直接拒：`shell` 的毁灭性命令 `delete_data_root`（删、挪走、扔进回收站整个数据根或装着它的都算，施工 RO-4）照第四条末拒；`trash` 删数据根和装着它的，工具自己照「不许删」拒（`tools/trash.md`）。两样都不问人（施工 SEC-8，2026-12-01 项目主人定：毁灭性的直接拒，不弹确认，推翻 RO-3补 的问人）。数据根里面的文件、目录同别处（施工 RO-4，2026-11-18 项目主人定开放下数据根不特殊）。

只读时访问类别要写入的调用，内核在交给链之前就拦下了（`kernel/session.md`）；走到这里的写，也拒绝。

**4. 不报路径的调用**：照工具的访问类别。

| 访问类别 | 完全放开 | 只读 |
|---|---|---|
| `read`、`write` | 放行 | 放行 |
| `execute` | 放行，不进沙盒 | 沙盒能用：放行（在只读沙盒里跑）；用不了：问人 |
| 工具报毁灭性的命令（施工 5-17，`shell`） | 拒绝，不问人（施工 SEC-8） | 拒绝，不问人（施工 SEC-8：沙盒用不了时照上面问人，人点了允许就在沙盒外跑了） |
| `network`（施工 PV-RM：联网不算写，只读也放行；沙盒本来就不管网络） | 放行 | 放行 |
| `outbound`、不认识的 | 放行 | 问人 |
| `venue`（施工 O-31 前） | 场所会话：放行；本机的会话：拒绝（`venues` 有 `local` 的照 `outbound`，施工 O-31 补） | 同左 |

- 读写不报路径的放行：查不到路径的，执行时工具自己报错。
- 扩展的工具声明了 `paths` 的（施工 XG-1 上，设计 63 第三节，`providers.md`「声明了 `paths` 的」）照参数报路径，走第三条那张表，和内置 `edit` 一样；没声明的照这一条。
- 在场所里做的事（`venue`，施工 O-31 前，2026-10-10 核心定）不看级别、不看报的路径：场所会话（场所不是 `local` 的）里放行，不问人，有没有人能确认都一样（场所会话本来就没人能确认，问了等于拒）；本机的会话（终端、网页）里拒绝，`by` 是 `permissions`，写给她出厂的那一句（`core/permissions/not-in-venue.txt`），说法 `core/permissions/not-in-venue`。也给本机用的（工具的 `venues` 里有 `local`，施工 O-31 补，2026-10-17 接入QQ 的会话要的「主动发消息」）本机的会话里不拒，照对外发消息（`outbound`）判：完全放开放行，只读时问人，没人能确认的拒（本机的会话就是主人本人）。谁能叫、能动谁是提供者的事（`providers.md`「在场所里做的事」）。本机的会话的工具面本来就没有只给场所的工具（`venues` 不含 `local`），这一条是兜底。
- 只碰得到自己工作区的会话（施工 5-12，`11-权限与沙盒.md` 第三节「外部身份」，2026-10-11 项目主人定）：关在沙盒里的场所会话（群会话、陌生人的私聊；记在 `session.created` 的 `confined`，载入照它），这一轮不可信的那几次调用（施工 SEC-9，2026-12-03 项目主人定：主人在群里叫她跑命令也被挡不合理；内核交的 `GuardTool` 的 `trusted` 是假的，`kernel/session.md`「这一轮谁叫的」；全是主人本人、桥报了可信的人直接叫她的那一轮照上面几条按级别判，同本人的会话，装包卸包照级别问人、没人能确认照拒）。不看级别：文件类工具报的每一条路径换成真实的位置以后，要在这一轮的工作区或者加进来的目录里，外面的（连读）一律拒（放开只读的技能文件夹里的读除外，施工 X-10 上；数据根里的读除外，凭据那几处和包住它们的目录照拒，施工 RD-1：包住的目录往下搜会走进去，同沙盒的口径），`by` 是 `permissions`，写给她出厂的那一句（`core/permissions/outside-workspace.txt`，字段 `path`），说法 `core/permissions/outside-workspace`；访问类别是执行命令的：沙盒能用、又关得住读、系统服务的 Unix 套接字也管得住（`miyu_sandbox::confines_others`：读要 Linux、macOS，套接字在 Linux 上要 Landlock 第 9 版或 seccomp，施工 MB-1）的放行，在只准读名单里的沙盒里跑（施工 5-12 下，`session/tools.md` 第 1a 条）；别的一律拒（`no-commands.txt`，说法 `core/permissions/no-commands`）；装包卸包的（访问类别 `install`）一律拒。主人本人的场所会话、本机的会话照旧。
- 问人时不提规则，只能选允许这一次或者拒绝；说明照第五条第 4 款。
- 越过沙盒问人（`shell` 的 `outside_sandbox`、「此目录不再询问」和它带的命令前缀，施工 D-4、5-15、SB-3）、你在配置里事先放行的工具（`sandbox.tools`，施工 X-36、X-37）随「工作区」一级去掉了（`11-权限与沙盒.md` A16，施工 LV-1、LV-2）：命令只在只读时进沙盒，完全放开不进，没有「这一次到沙盒外跑」这回事。
- 毁灭性的命令（工具报 `Tool::hazard`，`shell` 照命令的字面认，施工 5-17，`11-权限与沙盒.md` 第四节）：两级都拒，不问人，有没有人能确认都一样（施工 SEC-8，2026-12-01 项目主人定：确认框打断整个工作流，改成和 LiteMiyu 一样只拒毁灭性的命令；只读也拒，因为只读、沙盒用不了时执行命令要问人，人点了允许，命令就在沙盒外跑）。判在报的路径之后，先于别的放行；报的路径已经判了拒绝的照拒，写给她的那一句不换。
  - 拒绝时 `by` 是 `permissions`，写给她工具交的那一句（`shell` 的 `hazard.txt` 填上 `hazard/<种类>.txt`，不另加「你可以自己跑」这类提示：她知道自己跑不了，会自己告诉人），说法是工具交的（`shell/hazard-<种类>`）。
  - 种类（十四种）：`delete_root`、`delete_home`、`delete_system`、`delete_data_root`（删、挪走、扔进回收站整个数据根或装着它的，施工 RO-4）、`git_force_push`、`git_reset_hard`、`git_clean`、`git_discard`、`git_stash_drop`、`git_remote_delete`、`remote_repo_delete`（删远端的分支标签、仓库，施工 SEC-11）、`disk_format`、`disk_write`、`container_host`。一条命令里认出几种的，报最先认出的那一种。
  - 不拦的（施工 SEC-8，认它们的规则一起删了）：删工作目录或它的上级、删的目标要到运行时才知道的（连同套得太深、看不透的）、关机重启、下载下来直接执行、容器拿到宿主的一部分。命令替换、`eval` 套了 8 层以上的不再往里看；换变量换出来的一个词超过 64 KiB 的不换（施工 AUD-7，防判的这一步吃爆内存），照说不清算。施工 HZ-1 到 SEC-8 之间这几种问人，设置页「受保护的命令」一类一个开关（`permission.confirm.git` 这五项），问人时说明里多 `hazard`；随 SEC-8 都去掉了，配置里还写着的报不认识的键。
- 访问类别是 `write` 或者不认识的，内核当成写入：只读时在交给链之前就拦下了，走不到这里（`kernel/session.md`）。

**5. 问人时的说明**

1. 放行规则：施工 PV-RM 起权限策略问人时都不提（只能选允许这一次或者拒绝）。施工 D-1 到 PV-RM 之间，只读时读私密目录问人提过规则（哪件工具、照读写列出放行的目录，家目录本身换成那一条本身），随私密目录去掉；内核记规则、交 `grants` 那一套照旧在（`kernel/asking.md`），只是这里不再提。
2. 报路径的调用不问人，说明里也就没有 `paths`、`zone` 那几格（施工 5-13 到 PV-RM 之间有过，`zone` 写 `private`、`outside`）。
3. 都写成紧凑的 JSON，键照字母排；路径写成字，不是 UTF-8 的地方换成 `�`。
4. 不报路径的调用的说明（施工 D-4，D-1 补）：`{"tool": <工具名>}`，并进工具交的几格（`Tool::asking`，`shell` 交 `title`、`command`）；执行类的另写 `sandbox`：这一次在不在沙盒里跑；走到问人的执行不在沙盒里（完全放开不进沙盒，只读时是沙盒用不了），都是 `false`。例如 `{"command":"touch ~/Downloads/x.txt","sandbox":false,"title":"Create a file","tool":"shell"}`。样本 `internal/designs/samples/events/tool.approval_requested.jsonl` 是只读时沙盒用不了、`shell` 问人的那一条（施工 PV-RM 换的，原来是读私密目录）。

**6. 拒绝时写给她的**

| 什么时候 | 写给她的一句 | 说法 |
|---|---|---|
| 换不成真实的位置 | `Can't tell where "{path}" points: {reason}.` | `core/permissions/unresolvable`，字段 `path`、`reason` |
| 只读的时候要写 | `Not run: the session is read-only.` | `core/tool-results/read-only` |

- 两句的原文行尾都带换行；造会话、载入时拿空的字段试换过一次，要了不该有的字段的，会话造不成、载入不了（`policy.md`）。
- `path` 是工具报的原样，不是换过的真实位置。换进去的字段照模板转义（`kernel/request.md`）；说法里的字段是原样的。
- `reason` 是换不成的原因，英文：

| 为什么换不成 | `reason` |
|---|---|
| `~` 自己、`~/` 开头，可家目录不知道 | `the home directory is not known` |
| 还不存在的那几段里有 `..`（Windows 上照字面消掉 `..`，不报） | `'..' after a directory that does not exist` |
| 路径上有一个链接，指向的地方不存在 | `a link on the path points nowhere` |
| 连根都找不到存在的上级目录，或者读上级目录时出了错 | 出错的原话 |

**7. 判完以后**（内核怎么走，`kernel/asking.md`）

| 结论 | 内核 |
|---|---|
| 放行 | 派去执行 |
| 拒绝 | 记一条被拒绝的结果（`denied`），`by` 是模块 `permissions`，带着写给她的一句和说法；这一步照常往下走，她接着干 |
| 要问人，会话里没人能确认（例如 `miyu ask`） | 当场拒绝，`by` 是内核，写给她的是 `Not run: it needs the user's approval, and no one here can give it.`，说法 `core/tool-results/unattended` |
| 要问人，只读时访问类别要写入 | 当场拒绝，`by` 是内核，写给她的是只读那一句 |
| 要问人，别的 | 记一条 `tool.approval_requested`，`by` 是模块 `permissions`，照写 `access`、`rule`、`detail`，这次调用停下来等人；等到配置的时限（`permission.confirm.timeout`，出厂 5 分钟）还没人确认，内核替人拒绝，写给她的是 `Not run: no one answered the approval request in time.`（施工 CD-1，`kernel/asking.md`「到时没人确认」） |

### 给人看的字

| 说法 | 中文 | 英文 |
|---|---|---|
| `core/permissions/unresolvable` | 无法确定路径指向的位置：{reason} | Cannot determine where the path points: {reason} |
| `core/tool-results/read-only` | 只读模式，未执行 | Read-only mode, not run |
| `core/permissions/not-in-venue`（施工 O-31 前） | 只能在群聊或私聊里使用 | Only works in a group or private chat |
| `core/permissions/outside-workspace`（施工 5-12） | 工作区外，未执行 | Outside the workspace, not run |
| `core/permissions/no-commands`（施工 5-12） | 这里不能执行命令 | Commands are not available here |

字在 `resources/core/human/{zh,en}.json`（`store/resources.md`）。

### 守着它的

| 测试 | 守哪几条 |
|---|---|
| `crates/miyu-session/src/guard/tests.rs` | 判法表的每一格（边界以外的读哪一级都放行）；实际生效的那一级，不认识的按只读（以前的 `workspace` 也是不认识的，施工 AUD-4）；不报路径的：执行命令沙盒能用时两级都放行，用不了时完全放开照样放行、只读问人、不提规则、说明是 `{"sandbox":false,"tool":"shell"}`（施工 D-4 起），读写放行，联网两级都放行（施工 PV-RM，原来只读问人）、对外发消息只读问人、完全放开放行（施工 5-4 上）；说明并进工具交的几格、工具名盖不过、执行类才写 `sandbox`，沙盒用不了时也带标题和命令（施工 D-4） |
| `crates/miyu-session/tests/hazard.rs`（施工 5-17、SEC-8） | 真的 `shell`：完全放开删家目录拒、不问，结果是拒绝、带那一句；git 的五种不问、直接拒，各带它那一句（施工 SEC-8，改之前问人，这条是红的）；只读（沙盒用不了、能用）、没人能确认的照样拒、不问（改之前只读沙盒用不了时问人）；原来照「说不清」问人的删除不问、照常跑；`$'\x2f'`、当前用户的 `~名字` 解开以后照删根目录、删家目录拒（施工 SEC-8，只在 Unix 上）；平常的命令完全放开照旧不问。规则坏了会真跑的几条两道都上：删的命令以 `..` 收尾（`rm` 不删），每次先把这次 shell 的 `HOME` 指到场地的假家目录 |
| `crates/miyu-session/src/guard/tests.rs` 的 `a_hazard_never_softens_a_refusal`（施工 5-17） | 报的路径已经拒了的照拒、那一句不换；放行的、要问人的（只读、沙盒用不了）都改成拒，拿工具交的那一句 |
| `crates/miyu-session/src/settings/tests.rs` 的 `confirmations_have_only_the_timeout_left`（施工 SEC-8） | 「确认」那一组配置只剩 `permission.confirm.timeout` 一项 |
| `crates/miyu-policy/src/hazard/tests.rs`、`hazard/lex/tests.rs`（施工 5-17） | 三类各几条认得出（删根、家目录、系统目录、数据根，破坏性 git，格式化、写裸磁盘，容器拿走整个宿主）；连写、外壳、`sh -c`、`eval`、替换里的认得出；一条命令里几种的交回最先认出的；`$'…'` 的转义照 bash 解（解不开的照 bash 的结果照字面，NUL 两种读法都判），`~名字` 照那个用户的家目录接、删它照删家目录拒，`~+`、没有的用户、`~-` 各自的读法，macOS 的 `/var/root`（施工 SEC-8，改之前都是红的）；平常的删、git 不误报；拆命令的边界、引号、反斜杠、注释、替换、重定向（读进来的、文件描述符不是参数） |
| `crates/miyu-policy/src/hazard/tests/fresh.rs`（施工 HZ-2） | `x=$(mktemp …)` 以后删 `$x`、`"$x"`、`${x}`、`"${x}"` 不拦，几种 `mktemp` 写法、反引号、`-u` 都认；施工 SEC-8 起还分得出的只剩名字是 `HOME` 的：刚建的 `$HOME` 删、挪走都不拦，带后缀的、赋值不止一条 `mktemp` 的、不一定跑到的、中间改过的、跨命令的、别的命令替换照系统的家目录换、照删家目录拒；别的名字认不准的不拦，写死成危险位置的照旧拒 |
| `crates/miyu-policy/src/hazard/tests/fed.rs`（施工 FX-22） | 喂给 shell 跑的脚本（heredoc、here-string、管道前面 `echo`、`printf`、`cat` 印的字，`env -S`、`su -c` 的值）里面的照样另认；不是 shell 读的、shell 跑的是脚本文件的不报。下载即执行的那两条（施工 SH-3）随施工 SEC-8 去掉 |
| `crates/miyu-policy/src/hazard/tests/released.rs`（施工 SEC-8） | 原来问人的五种不拦了：删工作目录或它的上级、删的目标说不清（变量、命令替换、`xargs` 喂的、套得太深的）、关机重启、下载下来直接执行、容器拿到宿主的一部分，一种几条；照字面解得出的根目录、家目录、系统目录、数据根、git、容器照旧拒，和不拦的连在一起时也认得出 |
| `crates/miyu-policy/src/hazard/tests/sizes.rs`（施工 AUD-7） | `x=$x$x…` 九句十倍（照字面换要 16 GB）、`${x}` 的写法、一个词里引一百次 1 KiB 的变量都判得完、照说不清不拦，限 2G 内存的 cgroup 里马上交回（改前被系统杀掉）；后面写死的危险目标照旧拒；平常的拼路径照换 |
| `crates/miyu-session/tests/guard.rs` | 相对路径照工作目录接、工作区里还不存在的也能写；越界的读哪一级都放行（施工 5-4 上）；数据根哪一级都读得到、完全放开写得进、只读写拒（施工 RO-2、RO-3）；完全放开越界的写不问；执行命令（施工 LV-1）：完全放开沙盒能不能用都照跑，只读沙盒能用不问、用不了问人（没人能确认就拒）；几条路径照最严的，有一条拒就拒、不问；指向不存在处的链接拒绝、写对了那一句和说法；`~` 照家目录换，完全放开照写、工具拿到的判过的位置是家目录下那一个；`trash` 判的是链接本身：工作区里指向不存在处的、指进数据根的、指到外面的链接都放行 |
| `crates/miyu-session/src/guard/tests.rs` 的 `a_venue_action_runs_only_in_a_venue`、`crates/miyu-session/tests/guard_venue.rs`（施工 O-31 前） | 在场所里做的事：场所会话（群、私聊）里放行、不问人，只读开着、没人能确认也一样；本机的会话拒绝，`by` 是 `permissions`，写给她出厂的那一句、说法对，工具没跑；载入以后照样；`venues` 有 `local` 的在本机的会话里照 `outbound`：完全放开跑，只读没人能确认的拒、说的不是「不在场所里」（施工 O-31 补） |
| `crates/miyu-endpoint/tests/provide_venue.rs`（施工 O-31 前，O-31 补改） | 契约：扩展登记 `venue` 的工具收；`venues` 有 `local` 的本机的会话调到它照 `outbound` 判，只读时问人，人点头以前扩展收不到 `tool.call`（完全放开直接发，施工 LV-1）。扩展登记的工具 `venues` 没有 `local` 的本来就不在本机会话的工具面上，「不在场所里」那一句只剩给没写 `venues` 的工具兜底（`guard_venue.rs`） |
| `crates/miyu-session/tests/guard_trusted.rs`、`src/sandbox/confined/tests.rs` 的 `a_trusted_turn_goes_by_the_level_not_the_workspace`、`tests/sandbox_member.rs` 的 `the_owner_or_a_trusted_person_speaking_in_a_group_goes_by_the_level`（施工 SEC-9） | 关起来的群会话：主人、桥报了可信的人直接说的一轮照级别判（完全放开：工作区外读得到、命令放行、不进沙盒，真沙盒里读得到工作区外的文件；只读：整盘能读的只读沙盒）；群友、群里管理的人说的照旧拒；照记下的几条开的全可信、写了 `direct` 才照级别，没写的、有一句群友的照旧拒；主人叫的一轮在跑的调用之后并进群友的一句，在跑的照跑完、之后读工作区外的拒。改之前（不看这一轮谁叫的）照级别的那几条都红 |
| `crates/miyu-session/tests/guard_confined.rs`、`guard_venue.rs`、`src/sandbox/tests.rs`（施工 Y-2 下①、SU-4） | 关起来的会话（群）：工作区里读得到，别处拒，命令拒；载入以后、分叉出来的照样关着；装不了包；主人本人的私聊、本机的会话不关；数据根里的密钥文件、自带技能读写都拒，工作区本身在数据根里的会话只碰得到自己那一处，别的场所的工作区、密钥文件照样拒（施工 SEC-5：内置工具和声明了 `paths` 的扩展工具走同一条判法） |
| `crates/miyu-session/tests/sandbox_member.rs`（施工 MB-1） | 群会话真经助手跑 `shell`：读得到自己的工作区、`/etc/hosts`、`git`；读不到数据根、跑核心的用户的家目录、别处、`/etc` 名单外的、`/opt`；要出沙盒的拒、不问，拒的话里没有核心那边的绝对路径；主人在群里说话照样关着；关不住读的平台上不跑 |
| `crates/miyu-session/tests/sockets_off.rs`（施工 MB-1，自己一个进程） | 套接字管不住的机器上群会话不跑命令，本机的会话照跑；管得住以后照跑 |
| `crates/miyu-session/tests/guard_checked.rs`（施工 5-18） | 判过的真实位置交到工具手里：报的几条照先后（相对的、外面的、还不存在的），不报路径的是空的；脚本里调的一样带；只读时 `read` 读工作区里指到 `~/.ssh` 的链接，策略放行、扩展挂的守卫要问人（施工 PV-RM 起报路径的调用策略不问，换成守卫问），问的时候链接被换成指进数据根，人点了允许，`read` 不读、说路径在判过以后变了（只在 Unix 上） |
| `crates/miyu-session/tests/guard_dirs.rs` | 加进来的目录（施工 5-10 上）：里面写不用问、只读照旧拒绝 |
| `crates/miyu-session/tests/secrets_readable.rs`（施工 PV-RM，RO-2、RO-3 改） | 数据根里的密钥 `etc/private/secrets.toml`：出厂的 `read` 完全放开、只读都读得到；`write` 在数据根里建新文件、`edit` 改密钥，完全放开写得进（施工 RO-3），只读拒、文件不动；只读时读家目录里的 `~/.ssh/config` 不问人、读得到；只读的沙盒规格什么都不藏（家目录里有 `.ssh`、`.claude`、`.config/gh` 也不藏，数据根也不藏）。施工 PV-RM 时叫 `secrets_unreachable.rs`、守读不到；施工 5-13 到 PV-RM 之间守私密目录的 `guard_private.rs`、`guard_grants.rs` 随它删了 |
| `crates/miyu-session/tests/guard_protected.rs`（施工 LV-5） | 受保护的路径撤了以后：工作区里的 `.git/hooks`、`.git/config`、`.vscode`、`Makefile` 和旁边平常的文件判的一样（完全放开读写都不问，只读读放行、写拒）；老配置里的 `sandbox.readonly.*` 不起作用 |
| `crates/miyu-fs/tests/boundary.rs` | 工作区能读能写、`.git/hooks` 这些和工作区里别的一样（只禁写的名单施工 LV-5 撤了）；数据根在临时目录里照样是数据根那一片；工作区退回到数据根里照样是工作区；临时目录能读能写、系统和工具链只能读、别的在边界以外；不存在的一片不算；大小写不分的平台上数据根不分大小写；这一片自己也算；这台机器的系统目录、临时目录；`~/.ssh` 和家目录别处一样在边界以外，工作区包住数据根时数据根照旧是数据根那一片（施工 PV-RM） |
| `crates/miyu-fs/tests/resolve.rs` | 相对路径、`~`、还不存在的照上级、链接照指向的地方、Windows 的两种分隔符和目录联接 |

### 出处

- `11-权限与沙盒.md` 第二节：权限级别（A16 起只剩完全放开一级，施工 LV-1）、只读是叠在上面的开关、只读时沙盒能用执行命令不问、用不了时问人、「第一版的权限策略怎么判」（判法表、换不成就拒、放行规则、给头看的说明）；A2、A12、A13、A16。
- `11-权限与沙盒.md` 第四节：边界、几片重叠时谁说了算、第一版的清单、`.git` 的钩子和配置只读、当前目录太宽；A4。
- `11-权限与沙盒.md` 第七节、A9：核心进程里的文件工具由内核照同一份边界查路径；A11：没有确认界面的场所，要确认的一律拒绝。
- `05-内核接口.md` 第五节第 1 条：工具执行前的链，最严者胜；第六节：要碰的路径。
- `02-内核.md` 第六节「确认怎么走」：放行、拒绝、要问人以后内核怎么走。

### 还没有的

- 工具链目录的缓存可以写（`11-权限与沙盒.md` 第四节的表）：现在这几片对文件工具只能读，写要问人。
- 链上别的守卫，守卫超时按拒绝算（`05-内核接口.md` 第五节第 3 条）。
- 边界是策略数据、配置那一步能改（`11-权限与沙盒.md` 第四节）：现在清单写在代码里。
