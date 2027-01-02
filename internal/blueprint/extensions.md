## 扩展进程

### 是什么

核心拉起带 `[process]` 的软件包（施工 F-8 上补起清单不写种类）（第一个是通讯平台的桥），经标准输入输出说同一套协议（`05-内核接口.md` 第四节、I2）。开关存在核心里：开着的默认常驻，核心重启时照开关拉起（纯工具扩展可选「按需启动」）；崩了退避重启，连续失败停下、说明原因；随核心退出（第九节）。

状态：图纸，施工 9-4（上）（2026-10-08 主会话；方向是施工方案第三节 9-4 那一行和 `05-内核接口.md` 第四、九节；桥那一头的形状和通讯平台的会话对过）。能力的声明和审批施工 9-4（下上）做了（2026-10-08，项目主人照推荐定：在开的那一下批）；把包自己的配置交给它随 9-4（下下）。状态的推送随 9-4（补）（2026-10-08 主会话，两个头的设置页要的）。

### 在哪

| 代码 | 管什么 |
|---|---|
| `crates/miyu-store/src/extensions.rs` | 开关：数据根的 `extensions.json`，照只给自己看的 JSON 小文件的规矩读写 |
| `crates/miyu-endpoint/src/extensions.rs` | 一张表：每个 `process` 包一个看管的任务；开、关、重启、列状态；核心空闲、退出时问它 |
| `crates/miyu-endpoint/src/extensions/supervise.rs` | 看管一个包：拉起、交给连接、等它退出、退避、停下 |
| `crates/miyu-endpoint/src/extensions/stderr.rs` | 标准错误的文件：接管道、核心一行行写进去，满 10 MiB 换一份、只留一份 `.1`（施工 AUD-8）；状态里给最后几行 |
| `crates/miyu-endpoint/src/appends.rs` | `system.append`：照包、照会话记下扩展放的，交给端口；`miyu-session` 的 `appended.rs` 照工具面挑、钉进快照 |
| `crates/miyu-endpoint/src/hooks.rs` | 回合开始的挂接点（施工 X-16）：会话的 `HooksPort` 照清单、提供者挑要问的扩展，并行发 `user.append`、各自限时，照写法收；`miyu-session` 的 `actor/injects.rs` 拼问的话、换成注入 |
| `crates/miyu-endpoint/src/extensions/guards.rs`、`guards/answer.rs`、`guards/texts.rs` | 工具调用前的守卫（施工 HK-1，下面「工具调用前的守卫」）：照清单的 `[guard]` 建表、查表，并行发 `tool.guard`、各自限时、照包的编号合；读答；拒绝的那一句套模板、转义；不等了发 `guard.cancel`。`miyu-session` 的 `actor/guarding.rs` 在权限策略之后问端口、合上策略的结论 |
| `crates/miyu-endpoint/src/extensions/afters.rs`、`extensions/table.rs` | 工具调用后的通知（施工 HK-2，下面「工具调用后的通知」）：照清单的 `[after]` 建表（同守卫，`table.rs` 共用）、查表；挑收件人（开着、批了 `events.read`、碰得到这个会话、握过手），每个扩展一条 256 条的队列和发送任务。`miyu-session` 的 `actor/after.rs` 在结果落盘以后写好通知交给端口 |
| `crates/miyu-endpoint/src/models/drivers.rs`、`src/reverse.rs` | 扩展提供的模型驱动的通道（施工 MD-2，下面「扩展提供的模型驱动」）：实现执行器的 `DriverPort`，查在不在、交声明；照连接发 `driver.call`、照 `call` 分 `driver.delta` 和 `driver.approve`（施工 ACP-8，`models/approve.rs`）、不等了发 `driver.cancel`。执行器那一头在 `miyu-session` 的 `route/extension.rs` |
| `crates/miyu-endpoint/src/extensions/methods.rs` | `extension.enable`、`extension.disable`、`extension.restart`、`extension.stop`、`extension.start`（施工 EX-9）、`extension.status`；推送用的一项（`entry`，施工 9-4 补） |
| `crates/miyu-endpoint/src/extensions/stops.rs` | 这次运行里人叫停了的包（施工 EX-9，「怎么走」第 10 条）：只在内存里 |
| `crates/miyu-endpoint/src/subscriptions/listed.rs` | 扩展的状态的订阅（施工 9-4 补；F-8 三补起和软件包列表的订阅共用这一份）：先写回应，收到哪个包变了照这一刻算那一项推 `extension.changed`，掉了队推 `resync` |
| `crates/miyu-endpoint/src/connection.rs`、`hello.rs`、`login.rs` | 核心亲手给的连接：握手不看凭据（`Via::Spawned`） |
| `crates/miyu-endpoint/src/connection/rights.rs` | 扩展能调什么的表（施工 X-30，「谁能调」）：只给人、要哪项能力、都能调；连接起来时照清单算一次声明了哪些；门禁 `xtask/src/rights.rs` 查代码里分发的方法都在表里 |
| `crates/miyu-core/src/lib.rs`、`serve.rs` | 写了 `ready` 以后照开关拉起，停的时候请扩展退出 |
| `crates/miyu-endpoint/src/bin/miyu-test-extension.rs` | 测试用的扩展：照参数一步步做（握手、调方法、带参数调方法（参数里的 `{session}` 换成最近回应里的会话编号，施工 O-4 下）、等标准输入读到头、不理它、退出码、往标准错误写、记下一个环境变量（施工 O-18）），不随发行带出去；`inject:<怎么答>` 定 `serve` 怎么答 `user.append`（施工 X-16、X-16 补），`guard:<怎么答>` 定怎么答 `tool.guard`（施工 HK-1，答法在 `miyu-test-extension/hooks.rs`），`driver:<怎么答>` 定怎么答 `driver.call`（施工 MD-2，`miyu-test-extension/drivers.rs`；`hosted` 交一块供应商侧工具 `search_web` 再说一句、`hosted-undeclared` 交清单里没声明的 `browse_page`，施工 HT-4；`approve`、`approve-other` 开一块 `Bash` 再请核心问人，施工 ACP-8） |

### 对外的样子

**开关的文件** `extensions.json`（数据根里）：

```json
{"version":1,"on":{"echo":true}}
```

没写的照清单的 `start`：`always` 的开着，`manual` 的关着。写了的照写的。读不成的当没有，记一行 `WARN`，照样起来；写的时候盖掉。


批过的能力（施工 9-4 下上，SU-2 中起不另放组表）记在同一份的 `approved`：包的编号到它批过的能力，照名字排；一样都没批的包不写：

```json
{"version":1,"on":{"echo":true},"approved":{"echo":["events.read","network"]}}
```

**协议**（只有本机连接能调）：

| 方法 | 参数 | 回应 |
|---|---|---|
| `extension.status` | 无 | `{"extensions": [<一个>…]}`，照编号排，只列读成了的 `process` 包。 |
| `extension.enable` | `{"package", "approve"?}` | `<一个>`：要的能力还有没批的，`approve`（能力名的列表）要盖住它们，批了记下（见「能力」）；开着、记下来、没在跑的拉起（按需扩展见「按需启动」） |
| `extension.disable` | `{"package"}` | `<一个>`：关了、记下来、在跑的请它退出 |
| `extension.restart` | `{"package"}` | `<一个>`：请它退出、重新拉起，连续失败从零数；关着的拒绝 `extension_off`，还有没批的能力拒绝 `needs_approval` |
| `extension.stop` | `{"package"}` | `<一个>`（施工 EX-9）：只停进程，开关不动。请它退出、等它退出，记成 `stopped`、`requested`，这次运行里不再拉起（「怎么走」第 10 条）；停着的再停照收；关着的什么都不做，照样回那一项 |
| `extension.start` | `{"package"}` | `<一个>`（施工 EX-9）：抹掉叫停的记号、拉起；在跑的、在等着再拉起的不动；关着的拒绝 `extension_off`，还有没批的能力拒绝 `needs_approval` |
| `port.claim`、`port.release` | `{"port"}` | 扩展自己调（施工 IM-5）：登记、放开要听的端口，回 `{}`；别的扩展登记着的 `port_taken`（「怎么走」第 8 条） |
| `feature.offer` | `{"features"}` | 扩展自己调（施工 IM-6）：交预设菜单里的功能，回 `{}`（「怎么走」第 9 条） |
| `port.list` | 无 | 只给人（施工 IM-5）：`{"ports": [{"port", "package"}]}` |

一个：

| 格 | 有没有 | 是什么 |
|---|---|---|
| `package`、`name` | 都有 | 编号；名字照连接的语言挑（同 `package.list`） |
| `start` | 都有 | `manual`、`always` |
| `on` | 都有 | 开关 |
| `state` | 都有 | `off`（关着）、`dormant`（开着，等工具调用）、`starting`（拉起了、还没握手）、`running`（握了手）、`waiting`（退避中，等着下一次）、`stopped`（不再拉起，看 `reason`） |
| `pid` | `running`，起来了的 `starting` | 进程号 |
| `failures` | 都有 | 连续失败了几次 |
| `retry_in` | `waiting` | 还有几毫秒拉起 |
| `reason` | `stopped` | `requested`（人用 `extension.stop` 停的，开关照旧开着，施工 EX-9）、`needs_approval`（开着，要的能力还有没批的，施工 9-4 下上）、`config_error`（退出码 1）、`failed_repeatedly`（连续失败 5 次）、`not_installed`（程序不在包文件夹的 `bin/`、也不在 `miyu` 旁边）、`cannot_start`（起不来：系统不让起、建不了它的目录和标准错误的文件）、`protocol_mismatch`（清单说的协议版本不包含核心的，不拉起） |
| `stderr` | `stopped`，`requested` 的没有 | 标准错误的最后 20 行，最多 4 KiB |
| `capabilities` | 声明了能力的 | 声明的每一个 `{"id", "name", "summary"}`，照能力表的先后；名字、一句说明照连接的语言挑（内核那份 `human` 的 `extensions/capabilities/<名字>`、`…/summary`），没有字的名字是编号、说明是 `null`（施工 9-4 下上） |
| `unapproved` | 还有没批的 | 没批的能力名，照能力表的先后（施工 9-4 下上）。出厂的包没有 |

拒绝：编号不是读成了的包 `unknown_package`；不是 `process` 包 `not_an_extension`；`restart`、`start` 关着的 `extension_off`，`data.package` 是包的编号（施工 EX-9 起带）；参数不对 `bad_params`（`approve` 里有不是这个包声明的名字的也是）；要的能力还有没批的 `needs_approval`，`data.capabilities` 是没盖住的那几个（施工 9-4 下上）。

**能力**（施工 9-4 下上，`05-内核接口.md` 第三节、I5；项目主人 2026-10-08 照推荐定）：

1. 清单 `[process] capabilities` 声明要哪些（`packages.md`；声明斜杠命令 `[[slash]]` 的要 `commands`，施工 X-14 下，`slash.md`），只认那张表里的二十四个名字（`crates/miyu-config/src/package/capability.rs` 的 `ALL`；施工 X-15 上加了 `widgets`，`widgets.md`；X-20 加了 `context.system`，X-18 加了 `packages.call`，N-5 加了 `search`，X-30 加了 `memory.write`，XG-1 下加了 `tools.commands`，`providers.md`「会跑命令的」；LP-1 加了 `login.page`，下面「替本机页面换票」；MD-1 加了 `model.driver`，清单 `[[driver]]`，设计 66；VC-1 加了 `audio.record`、`audio.play`，设计 20；PK-1 加了 `provider.key`，清单 `[provider_key]`，下面「配置」第 5 条；VL-1 加了 `notify`，下面「给人的通知」）：`tools`、`tools.commands`、`commands`、`widgets`、`context.inject`、`context.system`、`tool.guard`、`tool.rewrite`、`events.read`、`events.write`、`sessions.drive`、`packages.call`、`search`、`model.driver`、`provider.key`、`act_for_external`、`login.page`、`network`、`fs.read`、`fs.write`、`audio.record`、`audio.play`、`memory.write`、`notify`。
2. 装上的（数据根的 `opt/`，施工 U23 上上）要批。施工 PK-3 上起在装的时候批（设计 `61-装包说清来源和能力.md` 第四节，`packages.md`「装卸」第 9 条）：`package.install`、`package.upgrade` 带 `approve`（`{编号: [能力…]}`），装成以后、拉起之前把 `approved` 重算成「(来路没变时旧的 ∪ 这一次批的) ∩ 这一份清单声明的」，`start = "always"` 的装上当场拉起；来路变了的（本机文件盖过去、换了源、换了来源仓库、本地库没记的）前面批过的不接着用，清单不再要的去掉、以后加回来要重新批。打开时批照旧留着当兜底：在 `extension.enable`、`package.enable` 那一下带上 `approve`，走到它的只剩 PK-3 以前装的、没带 `approve` 装的（没跟上的头）、确认屏和真装的不一样多出来的、装的时候写不进开关文件的、系统加装的（设计 61 定了的 8）；批的时候照同一个算法记（结果是这时声明的全部）。还没批的是「声明的减记着的」；不替装着的包补批，旧数据不迁；关掉不清批准，卸掉一起删（施工 SU-2 中），没有另外的撤销入口（定了的 7）。
3. 出厂的（资源目录里随 Miyu 一起装的，通讯平台的桥）算批过的：和编译进核心的模块一样本来就被信任（05 第三节「内置模块」）。只有 `login.page`、`provider.key` 例外（施工 LP-1、PK-1，`Capability::needs_person`）：换到的票能换主人的设备令牌、拿到的是主人的模型 key，出厂的也要人批，没批的照第 4 条不拉起。
4. 开着、还有没批的（开关文件里开着的，`start = "always"` 没写开关的）不拉起：`stopped`、`needs_approval`，不拦核心空闲退出；批了就拉起。
5. 照包手里有的能力挡方法（施工 X-30，下面「谁能调」；照开关文件的 `approved` 算，出厂的算全有，`login.page` 除外），连接起来时算一次，批、升级都会重新拉起。`context.inject` 是挂接点不是方法，照旧在 `hooks.rs` 查。沙盒里跑另做（「还没有的」）。

**谁能调**（施工 X-30，`05-内核接口.md` 第三节、I5，`04-核心协议.md` 第四节；2026-10-20 项目主人定）：核心拉起的扩展的每一条请求，先照 `connection/rights.rs` 的表判，参数都不看就拒；头的连接不经这里。

| 种 | 回 | 方法 |
|---|---|---|
| 只给人 | `local_only` | `session.answer`、`session.set_permission_level`、`session.set_workspace`、`session.terminal`、`session.set_terminal`；`account.*`、不写 `via` 或者 `via` 不是 `page` 的 `login.ticket`；`preset.set`、`preset.delete`、`persona.set`、`persona.delete`；`package.install`、`remove`、`enable`、`disable`、`restart`、`sync`、`search`、`clean`、`upgrades`、`upgrade`、`file`；`extension.*`、`mcp.*`、`project.*`；`skill.remove`、`feature.set`；`config.trust`、`secret.set`、`secret.delete`；头自己的设置 `prefs.get`、`prefs.set`（施工 HP-1：设置是人的，扩展、平台桥都不替人读写，主会话定）；`subscribe` 的 `projects`、`prefs` 流；核心发出去的（`tool.call`、`view.*` 这些），扩展调了没意义 |
| `session.delete`（施工 Y-2 上） | 要 `sessions.drive` | 只删得掉碰得到的（`connection/checks.rs`）：平台的桥删它那几个平台的场所会话，它的后台照这条给主人删（2026-10-23 项目主人定） |
| 要 `sessions.drive` | `needs_approval` | `session.create`、`send`（不带 `as`）、`interrupt`、`withdraw`、`revert`、`unrevert`、`redo`、`compact`、`clear`、`configure`、`fork`、`set_meta`、`retitle`（施工 TT-1）、`respond`，`command.run`（不带 `as`）、`job.stop`，包的会话状态 `session.set_state`、`session.state`（施工 TW-1），定时任务 `schedule.*`（施工 J-4，只碰得到自己建的，`schedules.md`） |
| 要 `events.read` | 同上 | `subscribe` 的 `events`、`view`、`sessions` 流，`session.list`、`session.recap`、`session.tools`、`view.page`、`view.detail`、`job.output`、`shell.output`（施工 BG-1） |
| 要 `events.write` | 同上 | `events.append`（`ext.<前缀>.*`，施工 PN-1） |
| 要 `act_for_external` | 同上 | 带 `as` 的 `session.send`、`command.run`，`session.note`，不写 `to` 的 `session.respond`（施工 R3S-3），`venue.*`，`events.append` 的 `venue.*` |
| 要 `memory.write` | 同上 | `memory.remember`、`import`（施工 MI-1）、`update`、`forget`、`restore`、`dream`、`dream_stop`、`card_update`、`card_forget`（施工 E-1 下），`kb.add`、`create`、`update`、`mount`、`remove`、`delete`、`reindex` |
| 要 `fs.read`、`network` | 同上 | `fs.*`；`link.preview` |
| 要 `notify`（施工 VL-1） | 同上 | `notice.post`：给人发通知（下面「给人的通知」） |
| 要 `login.page`（施工 LP-1） | 同上 | `via` 是 `page` 的 `login.ticket`：替本机打开的页面换登录票（下面「替本机页面换票」） |
| 要 `tools`、`widgets`、`context.system`、`packages.call` | 同上 | 有工具的 `provide`（空的照收：斜杠命令、搜索要先 `provide` 一次）；`widget.set`、`widget.clear`；`system.append`；`package.call`、`bus.call`（另查 `[export]`；`package.call` 照包编号只调得到自己，施工 BUS-5，`package-pages.md`「软件之间互相调」） |
| 都能调 | 照常 | 别的：读配置和密钥的名字、`blob.*`、`model.*`、`human.get`、读软件包的、`content.*`、人格和预设读的、技能、脚本、记忆和知识库读的、`subscribe` 的别的流、`login.redeem` |

1. 缺能力的 `data.capabilities` 是缺的那一项，同开扩展时没批的那一种回法；`system.append`、`package.call` 原来各自查声明的那几行去掉了，统一在这里查。
2. 表里没有的方法当只给人：新方法默认不对扩展开。门禁的「文档」一项查代码里分发的每个方法都在表里、表里写的代码里都有（`xtask/src/rights.rs`，照协议参考找方法的那一套，不算核心发出去的推送）。
3. 扩展的身份是它自己：不带 `as` 的 `session.send` 记成 `harness`、名字是包的编号，它自己写 `from` 回 `bad_params`（`protocol.md` 的 `session.send`）。
4. 带 `as` 的只看 `act_for_external`。`venue.session` 这些另照旧只给平台桥（施工 SU-4 中，`venues.md`）。
5. 记忆、知识库的写一项能力管两样（2026-10-20 项目主人定；原来推荐只给人）。

**给人的通知**（施工 VL-1，2026-12-11 项目主人定：装的时候批的能力，加上核心限流；`notices.rs`、`notices/post.rs`）：扩展调 `notice.post {"key", "fields"?}`，核心照每个头的语言换成字，推给订了 `notices` 的连接（`schedules.md` 第七节）。

1. `key` 是 `software/<自己的包>/<名字>`，指包文件夹 `human/<语言>.json` 的 `said` 里的一句；`fields` 是换进占位的字段，值都是字。照包的英文那一份查：要有这一句，字段和占位一个不多一个不少（同工具结果里给人看的那一句，`providers.md`「给人看的那一句」，同一个 `vet`）。
2. 要 `notify`，没批的 `needs_approval`；不是核心拉起的扩展的连接 `not_an_extension`。编号不是自己包的、包里没有这一句的 `bad_params`（`data.field` 是 `key`），字段对不上的同样（`fields`），多写格的 `bad_params`。
3. 限流：同一个包的同一句，上一次推的离现在不到 10 分钟（`notices.rs` 的 `EVERY_MS`）的不推、回 `{"posted": false}`，不算出错；推了的回 `{"posted": true}`，从这一刻重新算。时刻照唤醒表的钟。照（包，编号）记在内存里，核心重启就空了。
4. 推送 `notice {"kind": "package", "package", "title", "text", "at"}`：`title` 是包的名字、`text` 是那一句，都照这个连接这一刻的语言（转发时换，广播的是还没换的那一条）。到推的时候包卸了、那一句没了的不推，记一行 `WARN notice not said`。不存盘、不补发；托盘认领的规矩不变。

**替本机页面换票**（施工 LP-1；来源 im 网页「本机打开不要密码」，项目主人 2026-11-05 定、11-06 定 B：只给本机免密，`login/ticket.rs`）：

1. 扩展在扩展连接上调 `login.ticket {"via": "page"}`，只认这一个 `via`，回 `{ticket, expires}`（60 秒、一次性，同人要的）。要批过 `login.page`，没批的 `needs_approval`（`data.capabilities` 是 `["login.page"]`）；不写、别的 `via` 照旧 `local_only`。都在 `connection/rights.rs` 那张表里挡。
2. `login.page` 出厂的也不算批过（上面「能力」第 3 条）：换到的票能换主人的设备令牌，要人在装的时候、打开的时候批。
3. 它要的票记成只在本机换（`Reach::Here`）：拿去换设备令牌的连接是远程的（握手之前说过 `connection.remote`，不管说的是什么地址）的，握手交它、`login.redeem` 它都回 `bad_ticket`，票当场作废，记一行 `WARN ticket for this machine refused off it`。核心这头只有网页软件说的这一句：同机反向代理转来的，网页软件看反向代理加的头也标成远程，所以回环地址的远程照样拒；核心不另外看地址。
4. 扩展自己在扩展连接上 `login.redeem` 算本机：核心看不到扩展的页面是谁、从哪儿打开的。只给核过回环地址、`Host` 是本机写法、`Origin` 同源或没带的请求换票，远处来的页面一律走核心的访问密码（`connect_password`），是扩展的义务（参考 `extensions.md`「替本机页面换登录票」）。
5. 每发一张记一行 `INFO ticket issued purpose=page by=extension package=<编号>`，不记票。人要的 `page` 票（网页软件 `/ticket` 替本机页面要的）施工 LP-2 起同样只在本机换（`protocol.md` `login.ticket` 那一行）；人要的 `open`、不写 `via` 的哪儿都能换。

**推送**（施工 9-4 补，两个头的设置页要的，照会话列表的推送那一路，`protocol.md`「会话列表的推送」）：

1. `subscribe {"stream": "extensions"}`：回应 `{"extensions": [<一个>…]}`，和 `extension.status` 一样。不带 `session`、`after`，带了 `bad_params`。一个连接至多一个，再订阅换一个新的；`unsubscribe` 停掉，没订阅过的也回 `{}`。
2. 之后一个包的 `state`、`on`、`failures`、`reason` 变了推 `extension.changed`：`{"entry": <一个>}`，头照 `package` 整项替换。推的那一项照这一刻的状态、这个连接这一刻的语言算，晚到的、重复的都对，不编号。
3. 读得太慢、掉了队：推 `resync`（`{"stream": "extensions"}`），这个订阅停了，头重新订阅。

**配置**（施工 9-4 下下；项目主人 2026-10-08 照推荐定，形状和通讯平台的会话对过）：核心拉起的扩展不自己读系统配置、密钥文件，要的值由核心交给它。只在核心亲手拉起、走标准输入输出的连接上，只给这个包自己的键：`config.md` 第九条「密钥不进协议的回应」的例外。

1. **哪些键**：「包的编号加点」开头的配置项（核心替它声明的、它清单里 `[settings]` 声明的都算；带 `<…>` 的模板键不算）。
2. **握手**：`hello` 的回应多 `config`：`{"onebot.listen": 8301, "onebot.token": "<真值>", …}`。值是最终值（没写的照默认值，不看项目配置），密钥引用（`{ secret }`、`{ env }`）解成真值的字；没设、没默认值、引用取不到的那一键不放。列表里的也解（施工 SL-1，im 报的：一列密钥原来交的是引用本身，多连接的 QQ 一律 401）：一组字段的列表照字段解、取不到的字段不放；一列密钥每一项解成真值，取不到的那一项是 `null`、不删，第几项照旧对第几项。头的连接没有这一格。
3. **变了推** `extension.config`：`{"keys": {"onebot.token": "<新真值>"}}`。握手的回应写出去以后，核心盯着配置服务交给核心的那一份（配置文件改了、`secret.set` 换了值、手改了密钥文件，都会换上新的一份），把这个包自己的那份重算一遍，跟上一次交给它的比，变了推，只放变了的键；变成没设、取不到的写 `null`。不用订阅。不叫 `config.changed`：那是头订阅的推送，形状带 `origin`、`applies`（通讯平台的会话提的，主会话定）。
4. **不留痕**：值不进运行日志、不进事件；运行日志只记 `DEBUG extension config handed package=… keys=<几个>`、`extension config pushed`，不带值。
5. **别家的模型 key**（施工 PK-1，项目主人 2026-11-14 定做官方包 `deepseek`，core1 定 A：加一项装时人批的能力）：清单写 `[provider_key] catalog = "<目录里的编号>"`、声明 `provider.key`、批过的（出厂的也要人批），交的那一份多一格 `provider_key`：照 `miyu_models::provider_key::serving` 从主人的 `providers.<id>` 里认出来的那一家（写了 `catalog` 的照它；没写的看字面地址里有没有官方地址，现在只有 DeepSeek 的 `api.deepseek.com`；都没写的看编号；照编号排第一家、没写 key 的不算）的 key 的真值。不带 `.`，和包自己的键撞不上。没批的、没配那一家的、key 取不到的不放这一格；别家的 key 一律不交。换了 key、删了那一家照第 3 条推新值、`null`。`config.get` 照旧只交引用。装包那一屏照清单（软件源装的照索引的 `provider_key`）说「这个软件包会拿到你 <那一家的显示名> 的密钥」（`extensions/capabilities/provider.key/named`，显示名照目录，目录没读完的照编号）。端点的 `extensions/provider_key.rs`。

**回合开始的挂接点**（施工 X-16，设计 `34-表情包.md` 第五节第 1 条）：

1. **谁被问**：清单 `[process] capabilities` 写了 `context.inject`、批过的（出厂的算批过）、在跑、登记过工具的扩展（`provide` 过的连接），而且这个会话这一刻的工具面上有它登记的工具（预设关了它就没有，就不问）。照包的编号排。
2. **问**：回合开始、记忆和知识库的挂接点之后，核心向每一个发 `user.append {"session", "venue", "text"?}`（施工 X-16 补以前叫 `turn.start`）：`venue` 是 `local`（本机）、`private`（平台私聊）、`group`（群）；`text` 是触发这一轮的人话，不是人开的一轮（回报叫醒的）不带。几个并行问，各自限时 300 毫秒（扩展的 `Timing::answer`，测试里放宽），过了的当这一轮没交，记一行 `DEBUG`。
3. **答**：`{"content": [{"kind", "text"}]}`（X-16 补以前这一格叫 `inject`），至多 3 块：`kind` 照事实类别的写法（小写字母、数字、`-`、`_`），`text` 1 到 4000 个字符，原样进上下文（外壳、转义扩展自己做）。空的、写法不对的整份当没交，记一行 `WARN`；JSON-RPC 的错误也当没交。
4. **记**：交回的一块记成 `context.injected`，`by` 是这个包（模块编号就是包的编号），`kind` 照交的，`after` 是真：排在触发的那句话**后面**（施工 X-16 补，项目主人定「插到用户消息尾部」；记忆、知识库的照旧排前面）。写进日志就不变：下一轮照日志原样回放，前缀稳定。
5. **不问的**：没有这种扩展的会话一个字节不变；子会话照问（它的工具面上有那件工具才问）。

**工具调用前的守卫**（施工 HK-1，设计 `65-工具挂接点.md` 第三节、第十节；`kernel/asking.md`「执行前的链」）：

1. **谁挂得上**：扩展包（有进程的），清单 `[process] capabilities` 声明了 `tool.guard`、写了 `[guard]`（`tools`、`access` 至少一样，`timeout_ms` 100 到 5000、不写是 1000；两样都没写、没声明能力的读不进，`bad_guard`，`packages.md`）、主人批了、开关开着。出厂的内置包不走这一路（它们的检查在权限策略里）；脚本、MCP 服务、技能挂不了。不要求 `provide`：问的是握了手的连接（`Provided::linked`）。
2. **表**：照核心手上的清单建（`Guards`，扩展表里一份）：扩展包、写了 `[guard]`、声明了 `tool.guard` 的，照包的编号排。核心起来时建一次（`start_extensions`）；清单换了（装卸、升级，`system_packages` 换了一份）照新的那一份重建，照 `Arc` 认是不是同一份。调用前查一次：工具名在 `tools` 里或者访问类别在 `access` 里的才算挂着；对上了才读开关文件、看批没批，所以没挂守卫的调用一点不多（设计 65 第六节）。工具是它自己登记的（`Catalog::package_of`）不问它；主人关掉的不问。
3. **问**（会话那一头，`miyu-session` 的 `actor/guarding.rs`）：权限策略照旧先判、在阻塞线程里判、看一眼卡片；判了拒绝的到此为止。判了放行、要问人的，经端口查表（`HooksPort::guards`），没挂着的当场送进内核，照原来的路；挂着的起一个任务问（`HooksPort::guard`），actor 不等它，答了合上策略的结论经执行器的回报（`Back::Guarded`）送回内核。脚本里调的（`miyu call`，嵌套调用的 `Guard` 动作）同一条路，`call_id` 是嵌套调用的编号。
4. **问什么**：`tool.guard {"session", "call_id", "tool", "args", "access", "cwd", "owner", "venue"}`：`args` 是修正过的参数（解成 JSON，解不开的是 `{}`），`owner` 照这一轮开口的人（同 `tool.call`），`venue` 是 `local`、`private`、`group`（同 `user.append`）。几个并行问（`JoinSet`），各自照清单的 `timeout_ms`。
5. **答**：`{"verdict": "allow" | "deny" | "ask", "reason"?}`，多了格、少了 `verdict`、不认识的、`reason` 不是字的算答得不对。合（照包的编号，不照到达的先后）：有拒绝的（答得不对、超时、连接断了、回错误、开着却没在跑的都算），取编号在前的那一个；没有的，要问人的编号在前的那一个；都放行的放行。算拒绝的四种各记一行 `WARN tool.guard counted as a denial why=timed_out|not_running|failed|malformed`。开着却没在跑（还没握手、刚崩、起不来、没有连接）不问，直接算。
6. **合上策略**（最严者胜、只能收紧）：守卫拒绝的拒绝，`by` 是那个包；策略要问人的照旧问人（它带着放行规则；守卫也要问人的照策略的问）；策略放行、守卫要问人的问人：`Ask {module: 那个包, access: 这件工具的访问类别, rule: 没有, detail: {"guard", "tool", "reason"?}}`，只能允许这一次或者拒绝，没人能确认的会话照内核的规矩拒。守卫不改参数、不改沙盒的规格。
7. **拒绝的那一句**（理由是第三方写的字，进模型的上下文：`guards/texts.rs`）：理由去掉头尾空白、截到 300 个字，换进出厂的 `core/guard/blocked.txt`（`Blocked by {package}: {reason}`），照模板转义（`kernel/request.md`，同旧版 `safe_prompt_field`）：换行、控制字符、引号、`&`、尖括号写成 `\n`、`\u003c` 这样，整句一行，包编号同样转义。没写理由的是 `core/guard/no-reason.txt`；超时、不在、出错、答得不对是 `core/guard/` 的另四句，同样换进这个模板。几份字编进程序（同 `miyu-cli` 的 `core/call/`）。给人看的说法：`core/guard/denied-with-reason`（字段 `package`、截过的原文 `reason`）、`denied`、`timed-out`、`not-running`、`failed`、`malformed`（字段 `package`），字在 `resources/core/human/{zh,en,ja}.json`。登记在 `26-提示词.md` 第十节。
8. **不等了**：在等的调用一有了结果（打断、急着插话、收紧成只读、重启时内核补的 `tool.result`、`tool.nested`，actor 追加之前看一眼），它的任务掐掉：端口的 future 丢掉，还没答的守卫收到通知 `guard.cancel {"session", "call_id"}`（同 `tool.cancel` 的写法），这次调用照打断收尾。超时的同样发。actor 退出时一起掐。核心没了（正在退出）的不放行：等会话跟着停时照重启收尾。
9. **缓存前缀**：放行、问人都不进上下文；拒绝只在历史末尾追加一条 `denied` 的结果，理由落盘时定了，重放照日志。工具面、system 都不变（`tests/tool_guard.rs` 比过：挂着放行的守卫，第二次请求和没装守卫时逐字节一样）。

**工具调用后的通知**（施工 HK-2，设计 `65-工具挂接点.md` 第四节、第十节第 4、5 条）：

1. **谁收**：扩展包，清单 `[process] capabilities` 声明了 `events.read`、写了 `[after]`（`tools`、`access` 至少一样，写法同 `[guard]`，没有时限；两样都没写、没声明 `events.read` 的读不进，`bad_after`，`packages.md`）、主人批了 `events.read`、开关开着、握过手（`Provided::linked`）。不另加能力（第十节：内容和事件流一样，同等的读权限）。自己登记的工具也发给它。
2. **表**：同守卫（`table.rs`），`Afters` 在扩展表里一份，核心起来时建一次，清单换了重建。会话那一头查表只拿一次锁、不读盘（`HooksPort::afters`），没有收件人的会话不记、不写通知。
3. **什么时候发**（会话那一头，`miyu-session` 的 `actor/after.rs`）：一批事件追加之前，她的回复（`message.assistant`）里表里有收件人的调用记下工具名、参数原文；那一次的 `tool.result` 在这一批里的写好一条；`tool.nested`（脚本里调的）照它自己带的写。写进去了（`store.rs` 的 `append` 成功以后）才交给端口（`HooksPort::after`），写不进去的会话停下，不发。载入以前派的调用（重启时内核补的结果）没记，不发。
4. **发给谁**（端口那一头，`afters::send`）：表对上了的，再读开关文件看开着、批了 `events.read`，看碰不碰得到这个会话（`sessions::reaches`，同 `reachable`，订事件流的那一道：不是平台桥的只收本机的会话、主人本人没关起来的私聊；平台桥只收自己平台的场所会话；core1 2026-11-07 定）。会话那一头交来场所编号和关没关着，端口不再读盘。
5. **发什么**：通知 `tool.after`（不带 `id`）。直接调的 `{"session", "call_id", "tool", "access"?, "status", "duration_ms"?, "by", "args", "blocks"}`：`args` 是 `tool_call` 块里模型写的原文（一段字），`blocks`、`by`、`status`、`duration_ms` 同那条 `tool.result`。脚本里调的 `{"session", "call_id", "tool", "access"?, "status", "duration_ms"?, "by", "args", "result"?, "bytes"?}`：`call_id` 是嵌套调用的编号，`args`、`status`、`result`、`bytes` 同那条 `tool.nested`，不带 `blocks`。目录里没有的工具不写 `access`，只照 `tools` 认。
6. **不等、不挡**：每个扩展一条队列（`QUEUE`，256 条）和一个发送任务；会话那一头只 `try_send`，满了丢新来的，一阵连着丢的头一条记 `WARN tool.after queue full, dropping new ones`（带累计的 `dropped`），有了空位记 `INFO tool.after queue has room again`。发送任务往连接的写队列送，等得起空位（`Peer::notify_waiting`）。连接断了、崩了，队列和任务一起丢掉，不补发；连接换了（重启过）的新开一条空的；没握手的不发。`tool.after` 不保证送达，要完整的订事件流。
7. **缓存前缀**：不产生事件、不碰请求（`tests/tool_after.rs` 比过：收着通知时第二次请求和没装时逐字节一样）。

**扩展提供的模型驱动**（施工 MD-2，设计 `66-扩展提供模型驱动.md` 第五、八、九、十节；`models.md` 第四条第 2 条；协议参考 `extensions.md`「`driver.call`、`driver.delta`、`driver.cancel`」）：

1. **在不在**（`models/drivers.rs` 的 `present`）：装着、清单里有这个驱动名、批了 `model.driver`、开着、没停下的在，交它的声明（`key`、`images`、`files`（施工 FX-17：请求里的文件块也照原样交）、`hosted`；`quiet_secs` 施工 TO-2 起不再起作用，清单里写了照收，不交）；不在的交一句英文的原因（`its package is not installed`、`its package declares no driver by that name`、`its package is not approved to provide model drivers`、`its package is turned off`、`its extension stopped: <原因>`），执行器当这家供应商用不了、池里跳过、不重试。退避中、刚拉起的算在。
2. **发**：找这个包握了手的连接（`Provided::linked`）；没有的当 `retryable`，退避中的带上还要等多久（`retry_in`）。先登记这一次的 `call`，再发 `driver.call`（参数是执行器写好的原文，原样拼进那一行：`Peer::call_raw`，1 MB 的请求不多解析一遍）。交过去的请求（执行器在 `miyu-session` 的 `route/extension/wire.rs` 的 `handed` 里备好）：别家驱动的私有数据拿掉，正文块上的也拿掉（施工 ME-2，`wire/tests.rs` 的 `a_text_s_foreign_private_data_is_stripped`）；`hosted_tool` 块（施工 HT-2，设计 71 第三节第 5 条）带着这个驱动家族的私有数据的原样交，扩展自己决定带不带回供应商；别家的、没带私有数据的换成一个 `text` 块，同内置驱动写的那一段字（`DriverTexts::hosted_tool`，`drivers/openai-chat.md` 第 4 条：工具名转义，参数、结果原样、只把 `</` 写成 `<\/`，末尾不带换行），占位冻结在会话上，以前造的快照里没有那几份的拿掉它（别家的私有数据不能原样交，又没有登记过的字可写）。认「自己家」只看块上的私有数据：扩展想原样收回自己交的块，交的时候带一份私有数据（内容随它）。没有要换、要拿掉的请求原样交、不拷贝（`route/extension/wire/tests/hosted.rs`、`route/extension/tests/hosted.rs`）。
3. **增量**：连接读到 `driver.delta` 照 `call` 交给登记了的那一次（`Peer::delta`），对不上的、写法不对的丢掉；思考的字是供应商给的摘要的，扩展在第一段字以前交 `{"summary": {"index"}}`（施工 THS-1），和内置驱动的 `Summary` 是同一种、同一套规矩（`kernel/request.md`「累积器」）；读的那一头先交增量再交回应。连接断了，登记的、在等的一起了结（`Gone`）。
   - **供应商侧工具**（施工 HT-4，设计 71 第三节第 6、7 条；`miyu-session` 的 `route/extension/wire.rs`、`route/extension.rs`）：`start` 的 `kind` 多一种 `{"hosted_tool": {"name"}}`（这一块的字是参数原文），增量多一种 `{"outcome": {"index", "text", "failed"?}}`（`failed` 不写当假）。执行器照累加器的规矩查：结果只给供应商侧工具的块、一块至多一次、在收全以前；不对的同别的坏增量（`driver.cancel`、这一次当 `unclassified`、`WARN driver bad delta`）。`private` 照旧能给这种块，记成这个驱动的家族。结果的字核心截到 64 KiB（`OUTCOME_BYTES`，截了的 `cut` 真）；扩展自己先截更好，少过一次进程。
   - **没声明的名字**：`name` 不在清单这个驱动的 `hosted` 里的，核心照收、照落盘、照画（挡不住供应商那边跑什么，只照实显示），记一行 `WARN driver hosted tool undeclared`（`log.md`）；同一个驱动同一个名字每次核心运行只记一次，表和 `sent` 那一张记在一处（`route/extension/wires.rs`）。名字是扩展交的，表有上限：每个驱动最多列 64 个名字，长过 64 个字节（清单 `hosted` 一个名字的上限）的不进表；列满了又来新的、或者名字太长的，这个驱动只再记一行 `WARN driver hosted tools undeclared, more not listed`（不带名字），之后都不记。端口的 `Declared` 带 `hosted`，执行器照它查。
4. **不等了**：执行器丢下这一次（叫停、超时、增量不对）就不再收它的增量、不再收 `driver.approve`，没等到回应的发 `driver.cancel {"call"}`。
   - **驱动要人确认**（施工 ACP-8，设计 73 第四节第 7 条；内核那一头见 `kernel/asking.md`「驱动问的确认」）：扩展在一次 `driver.call` 进行中发 `driver.approve {call, index, access, title, command?, text?, options}`（要 `model.driver`，`connection/rights.rs`）。连接在后台等，不挡别的请求；`call` 不是这个连接上登记着的那一次的回 `unknown_call`（`Peer::approve`）。执行器（`route/extension/approve.rs`）先收下在它之前到的增量，主请求的交给会话的 actor（`Back::DriverAsk`，`actor/driver_asks.rs` 读参数、交内核、记着选项），辅助请求的当场回 `auto: aside`（原来问着的时候空闲时限、总时限都停表，施工 TO-2 起执行器不计时，没有可停的了）。参数读法、`detail` 的两种样子、选项怎么挑在 `miyu-session/src/driver_ask.rs`；写坏了的回 `bad_params`，`data.why` 是一句英文。回 `{decision: once|deny|cancelled, option?, reason?, auto?}`；这一次没了（答完了、被丢下、会话停了）回 `cancelled`。头不用改：请求和决定同工具调用的确认，视图里画在那一块供应商侧工具上。
5. **不进日志**：参数里有 key，不记；读坏了的增量、回答记一行 `WARN driver bad delta`、`driver bad answer`（`log.md`），只写驱动和原因。
6. **查编码稳不稳**（施工 MD-3，设计 66 第七节第 2 条，core1 11-07 照推荐定；`models/check.rs`，样本和比法在 `miyu-session` 的 `route/extension/check.rs`）：`driver.check {"package"}` 只给人。样本在核心里用代码造（纯文字、工具面、带私有数据的思考、供应商侧工具和工具调用、看不了图的转述、续写；带私有数据的那一份里的 `hosted_tool` 是这个驱动自己家的，带结果、带私有数据，同真发时一样原样交，施工 HT-4），参数和 `driver.call` 一个写法、编号固定为 `check`、不交 key 和图；每份经 `driver.encode` 编两次，重启扩展（`extensions::restart_process`）、等新的连接握手（30 秒），再编一次，三次逐字节比；只在末尾加一条消息的一对，最后一条稳定区消息里放记号字 `miyustableend7f3a`（纯 ASCII 的字母数字，JSON 里不会被转义），到它为止逐字节比，找不到的报「没法查稳定区」、不当过。没实现 `driver.encode`（回 `-32601`）的：`contract` 的没通过，别的跳过。查之前、重启之前各看一次有没有没答完的扩展驱动调用（`Peer::streaming`），有的回 `driver_busy`（`data.running`），不重启（core1 11-07 定）。命令行是 `miyu dev driver-check`（`cli/dev.md`）。
7. **`sent` 对不上**（施工 MD-3，设计 66 第七节第 3 条，`miyu-session` 的 `route/extension/wires.rs`）：模型资料里每个驱动留最近 64 次「请求的哈希、报的 `sent`」，同一个请求再来、`sent` 不一样的记一行 `WARN driver encoded the same request differently`，每个驱动每次核心运行一次。
8. **列模型**（施工 MD-4，设计 66 第四节第 4 条，`models/drivers.rs` 的 `ask`、`miyu-session` 的 `route/extension/listing.rs`）：拉这一家的列表时发 `driver.models {"driver", "key"?, "base_url"?}`（只要回答、不交增量、不发 `driver.cancel`），读 `{"models": [{"id", "window"?, "max_output"?, "tools"?, "vision"?, "reasoning"?}]}`；多了格、写法不对的整份不要；`reasoning` 照收不用（core1 11-07 定）。

**放在 system 尾部的**（施工 X-20，设计 `34-表情包.md` 第五节第 5 条）：

1. **谁能放**：清单 `[process] capabilities` 写了 `context.system`、在跑的扩展（`appends.rs`），经 `system.append {content, session?}`。
2. **管哪些会话**：不写 `session` 的管全部，写了的只管那一个、优先；`content` 写 `null` 去掉那一层（单给会话的去掉了退回全部的那一份）。只记在核心的内存里。
3. **怎么进 system**：工具面上有这个包的工具的会话才带；原文照放、不套包的编号，每个包一段、照包的编号排，接在整段 system 的最后（`26-提示词.md` 第四节第 8 块）。造会话时照这一刻的钉进快照（`appended`）；回合开始经端口（`HooksPort::appended`）问一声，和钉的不一样就换一份快照，整段重算一次。核心重启以后照钉的，扩展再设一样的不再换；包卸了、预设关了它的下一轮去掉。

### 怎么走

1. **拉起**（施工 F-6 上：程序不在的当没装，`package-pages.md`「程序不在就当没装」：`extension.enable` 拒绝 `program_missing`、什么都不写；开着的在核心起来时不照登记缓存登记工具、记成停下 `not_installed`）：程序照 9-2 的找法（`miyu_store::packages::locate`：先找包文件夹的 `bin/`，再找 `miyu` 真实位置旁边的，不走 `PATH`，施工 F-8 上再补；Windows 上都没有 `.exe` 的，照 `bin/<名字>` 第一行的 `#!` 找解释器起，施工 X-34，`packages.md`「转交」），参数是清单的 `[process] args`，环境照核心的，另把 `MIYU_HOME`、`MIYU_RESOURCES` 设成核心手上正在用的数据根、资源目录的路径（施工 O-18：扩展和核心认同一份，不管核心是怎么找到它们的；测试里的核心跑在测试程序里，环境里没有临时的数据根，靠它把扩展指过去），`MIYU_APP_DIR`（旧名 `MIYU_PACKAGE_DIR`，FH-6 删）设成这个包的文件夹（施工 S-6 上：清单所在的那一层，出厂的在资源目录、自己装的在数据根的 `opt/`；扩展照它读自己包里的文件，不自己拼数据根的布局），工作目录是这个包放状态的目录（`var/lib/<编号>/`，没有的建）。标准输入、输出接管道，交给协议的连接；标准错误接管道，核心另起一个任务一行行读出来写进 `var/log/<编号>/stderr`（起不来的，比如 Windows 上解释器没装，起之前往这个文件里写一行原话，施工 X-34：停下的带最后几行照它说）：追加，按大小轮换（施工 AUD-8，审计 M-7：原来直接接在文件上、只在拉起前看一次大小，对面一直写就一直长），照 `miyu_log::RotatingFile`，满 10 MiB（同 `core.log`）在两行之间换一份，换下的是旁边的 `stderr.1`，只留这一份，一个扩展在盘上最多 20 MiB；一直不换行的满 64 KiB 切一次，解不开的字节换成 `�`。进程退出以后等它的标准错误读完（最多 0.5 秒，还拿着管道的孙进程不等，同后台命令）再记状态：停下的带的最后几行是全的。核心丢下它时杀掉（`kill_on_drop`），兜底。核心崩了、被强行结束时它和它起的子进程跟着走（施工 XH-1，`core.md`「子进程随核心退出」第 5 条）：Unix 上起在长住的子进程共用的那一个看门的组里（施工 LW-28：扩展们、MCP 服务、语义模型小程序同一组，一个扩展 `kill(0, …)` 会打到别的；最后一个拿着组的丢了整组杀，扩展被杀以后留下的孙进程跟着走，施工 CS-7），Windows 上照继承在核心的作业对象里；看门的起不来的记 `WARN extension lifeline not started`，照旧拉起。Windows 上不开新的控制台窗口。拉起时系统说程序正被开着写（Linux 的 `ETXTBSY`：装包刚拷进来的程序，拷的那一刻核心起的别的子进程在换成自己的程序以前也攥着写它的句柄），隔 50 毫秒再试，最多 20 次，还不成才算起不来（施工 F-8 上再补）。 另设 `MIYU_PROGRAM`：主程序 `miyu` 的真实位置，装进数据根的包程序旁边没有主程序，要拉起核心的照它跑 `<它> core`（施工 G-15）。
2. **握手**：照头的样子（`hello`），不出示凭据：标准输入输出是核心亲手给的（`Via::Spawned`，写了的凭据不看）。握手的期限照头的。连接替主人干活（施工 SU-4 中），是哪个包另记在连接上；清单写了 `[connection] platform` 的是平台桥，场所的事只有它办（`venues.md`）。它开的会话、读写的人格、预设、软件包、上传的 blob 都在主人名下，包之间转 blob 照 `blob_grants` 放行。能力批过的才拉起（「能力」），方法照能力挡（「谁能调」）。
3. **开关**：核心写了 `ready` 以后读一次开关的文件，照开关拉起开着的（`Core::start_extensions`）；拉起之前先等一次性的补登记做完（`Core::backfill_blob_grants`，施工 BG-1补，`protocol.md` 的 `blob.get` 第 1 条：只在数据根里还没有 `var/lib/blob-grants/` 时做）。`enable`、`disable` 先写文件再动进程，写不进的拒绝、不动进程（`internal_error`）；开、关、重启、停、起（施工 EX-9）一件件办，两个连接同时开同一个不拉起两个。核心空闲的判断多一条：有要拉起、在跑、在等着再拉起的扩展，不算空闲；停下了的不拦着。
4. **退出**：核心停的时候、`disable`、`restart`、`stop`（施工 EX-9）时关它的标准输入（读到头就是「请退出」，三个平台一样），等 5 秒，没退的杀掉。核心停的时候各个扩展一起等，不一个个排队。
5. **崩了**：它自己退出（退出码 1 以外的，包括 0）、被信号杀掉、标准输出关了、握手不成，都算一次失败：退避 1、2、4、8、16 秒以后再拉起（最多 60 秒），连续 5 次停下（`failed_repeatedly`）。退出码 1 是「配置错、端口被占」这类重启也没用的：不退避，直接停下（`config_error`）。核心等满了杀掉的不看退出码，照一次失败退避（施工 9-4 修：Windows 上杀掉的进程退出码是 1，原来被当成配置错，第一次就停）。握了手、连着跑满 60 秒的，下一次失败从 1 数。进程活着、连接连着就算活，不另做健康检查。停下的照旧开着：`restart` 再试，核心下次起来也再试。
6. **日志**：拉起、握了手、退出（退出码或信号）、退避、停下，各记一行运行日志，带包的编号。
7. **装卸**（施工 F-5 下，`packages.md`「装卸」）：装、装回来做成了以后，照装卸以前、以后两份清单对一遍（`Core::follow_packages`）；卸是先照「去掉这个包以后的清单」对一遍再删文件，删不成的照原来的清单换回来（施工 F-5 补：Windows 上开着的文件删不掉）。卸掉的照「退出」那一条停下，它经提供者登记的工具拿掉、记下随包卸掉了：用过它的会话照旧留着、调到时报「已卸载」；装回来、又登记了的不再算卸掉（施工 F-5 补）。新装上的照开关拉起，和核心起来时一条路（没批的能力照旧记成停下）。清单变了的算升级：先停下再照开关拉起。清单没变的不动。这次运行里叫停了的（第 10 条）升级以后也不拉起。
8. **端口登记**（施工 IM-5，接入通讯平台设计 06 第 4.6 节第 5 样，`extensions/ports.rs`）：只是一张表，不替扩展听，真正抢端口的是操作系统。表在扩展表里（`Extensions.ports`），只在内存里，核心重启就空了。
   - `port.claim {"port"}`：记成这个连接的。别的还连着的连接登记着的回 `port_taken`，不说是谁；同一个连接再登记照收；`0` 回 `bad_params`（`field` 是 `port`）。
   - `port.release {"port"}`：是这个连接登记的拿掉，不是的不动，都回 `{}`。
   - 连接断了算放开：查的时候登记它的连接 `Peer::closed()` 的当没有，列表时顺手拿掉，不另做收尾。`closed()` 施工 IM-5 起写的那一头没了也算：核心停扩展时整个连接被丢下，`reverse.close` 没机会跑。
   - `port.list`：只给人（权限表）；照端口排。
9. **交预设功能**（施工 IM-6，接入通讯平台设计 06 第 4.6 节第 4 样，`extensions/offers.rs`）：`feature.offer {"features": [{"id", "name", "summary"?, "tools"}]}`。设计里叫 `feature.set`，和给人改全局开关的 `feature.set`（施工 X-27）撞名，改叫 `offer`。
   - 照包记在扩展表里（`Extensions.offers`），只在内存里，整份替换，空的是全撤；进程退了不清，免得她在终端里用不到这些工具、又没东西把扩展拉起来。
   - 查：`id` 写法同包的编号，不能和装了的功能（`scripts::features`，去掉这个包上一次交的）撞、一份里不能重；工具必须是这个包登记过的（照核心的工具目录）。不对的 `bad_params`（`field` 是 `features`），什么都不换。
   - 怎么生效见 `presets.md`「扩展交的功能」；`preset.get` 照交了的列（名字、说明照连接的语言挑）。
   - 只有核心拉起的扩展能调（`Anyone`，别的连接 `not_an_extension`），不另要能力。
10. **只停、只起进程**（施工 EX-9，项目主人 2026-12-03 定「停止进程和禁用是两回事」，照 `systemctl stop`、`start`）：`extension.stop` 记下这个包叫停了（`stops.rs`，只在内存里），请它退出、等它退出（同「退出」那一条），记成停下 `requested`。开关不动：包的命令（命令行照开关的文件认）、它登记的工具、配置、带的 MCP 服务都照旧在，`package.list` 的 `enabled` 照旧是 `true`、`status` 是 `stopped`。这次运行里自动的路都不拉起它：崩了的看管任务叫停时已经停了；装上、升级以后照开关拉起（`Core::launch`，「装卸」那一条）见了记号只记成停下 `requested`；核心空闲照常（停下的不拦）。这些抹掉记号：`extension.start`、`extension.restart`、`package.restart`、`driver.check`（人要它跑）；`extension.enable`、`package.enable`（开就是要它启用，按需扩展按「按需启动」走）；`extension.disable`、`package.disable`（停用盖过叫停，状态是关着）；卸成了（升级是先照去掉它的清单换一遍再装上，那一下不算）。核心重启记号就没了，照开关来：开着的照常拉起。

### 按需启动（施工 LL-2）

`[process] idle_seconds` 只给可随时重新启动的纯工具扩展。清单仍用原来的开关和能力审批。开着且登记缓存可用的先恢复完整工具目录、记为 `dormant`，到工具执行才启动。缓存缺失或无效时先启动发现。显式 `extension.start`、`extension.restart` 仍立即起进程；`extension.stop` 和停用后，工具调用不唤醒。休眠的扩展不阻止核心空闲。

同包的并发调用共用一次进程启动。调用持有使用凭据直到完成或取消，待就绪须等当前连接的 `provide`。核心仍按原工具规格检查权限；缓存和当前登记不一致时不往该连接发旧调用，下一轮使用新登记。等待有时限，缺少连接回暂时不可用。

握手后无工具调用、或最后一个调用结束后经过所填秒数，核心按现有退出流程关掉进程，再把状态记为 `dormant`。空闲退出不算失败，也不撤工具目录；意外退出沿用失败和退避处理。退出期间的新调用等进程收完再唤醒。

### 出错

| 代码 | 什么时候 |
|---|---|
| `unknown_package` | 没有这个编号的包，或者它的清单读不成 |
| `not_an_extension` | 是 `ui` 包 |
| `extension_off` | `restart`、`start`（施工 EX-9）一个关着的；`data.package` 是包的编号 |

### 守着它的

| 测试 | 守什么 |
|---|---|
| `crates/miyu-store/src/extensions/tests.rs` | 没有文件的是空的、写进去读得回来一字不差；坏了的、版本不认识的说是坏了；这一瞬间有人改了的不写 |
| `crates/miyu-endpoint/src/extensions/supervise/tests.rs` | 退避 1、2、4、8 秒、最多 60 秒、不溢出；连续 5 次停下；退出码 1 直接停下，0、别的、被杀掉的退避；跑满了的这一次从 1 数；核心杀掉的不看退出码（施工 9-4 修） |
| `crates/miyu-endpoint/src/extensions/stderr/tests.rs` | 一行行追加；读管道的照换行切、一直不换行的满 64 KiB 切、最后的半行也写，满了换一份、只留一份（施工 AUD-8）；最后 20 行、最多 4 KiB、截了半截的那一行不要 |
| `crates/miyu-endpoint/tests/extension_stderr.rs`（施工 AUD-8，审计 M-7） | 扩展一口气往标准错误写 24 MiB 再退出：盘上一共不过 20 MiB、正在写的和换下的两份，停下的带最后一行 |
| `crates/miyu/tests/crash_kept.rs`（施工 XH-1） | 真的 `miyu core` 拉起测试扩展（`child:<路径>` 起一个睡着的子进程，`miyu-test-extension/spawn.rs`；再 `hang`），硬杀核心，扩展和它的子进程都没了（三个平台）；Unix 上两个在共用的看门的组里 |
| `crates/miyu-endpoint/tests/extension_idle.rs`（施工 LL-2） | 真进程发现登记、有缓存不启动、并发唤醒、退出、叫停、旧登记拒绝执行。 |
| `crates/miyu-endpoint/tests/extensions.rs` | 真核心、真进程（测试用的小程序 `miyu-test-extension`，`crates/miyu-endpoint/src/bin/`，三个平台一样，拷在测试程序旁边）：`manual` 的开了才拉起、工作目录、握手不出示凭据、扩展调 `extension.*` 被拒、标准错误进日志、开关的文件；`always` 的不用开、新核心照开关拉起、随核心退出；有开着的核心不空闲；退出码 1 停下带标准错误的最后几行；别的退出连续 5 次停下；不握手也算失败；关了标准输入不退的到时杀掉；`restart` 换一个新进程、关着的拒绝；程序没找到、协议版本对不上、界面包、没有的包、参数不对；拉起的环境里 `MIYU_HOME`、`MIYU_RESOURCES` 是核心的数据根、资源目录（施工 O-18），`MIYU_APP_DIR`（和旧名 `MIYU_PACKAGE_DIR`）是这个包的文件夹，自己装的指数据根里的那一份（施工 S-6 上）；设计 55 第四节那几格都建好、指到它自己的 `<编号>/`，短命暂存拉起前清（施工 FH-3下）。夹具（测试用的扩展、装清单、造核心、等状态）在 `tests/support/extensions.rs` |
| `crates/miyu-endpoint/tests/feature_offer.rs`、`crates/miyu-policy/src/features/tests.rs`（施工 IM-6） | 交以前工具归包的功能、开着；交了以后归交的功能、预设没列它的关着，开着的会话下一个回合工具面换掉；工具不是自己的、编号撞了包的功能回 `bad_params`；预设菜单列它、归这个包、名字照语言挑，全部功能开着；整份换掉、空的全撤 |
| `crates/miyu-endpoint/tests/ports.rs`、`src/reverse/tests.rs`（施工 IM-5） | 端口登记：同一个连接登记两次照收，别人登记着的 `port_taken` 不说是谁，放开了的别人能登记，`0` 是 `bad_params`，放别人的不动；人看整张表、头的连接登记回 `not_an_extension`；扩展停了它登记的放开、没人接手的也不列；写的那一头没了的连接算断 |
| `crates/miyu-endpoint/tests/packages_programs.rs`（施工 F-8 上再补） | 程序在包文件夹的 `bin/` 里、不在测试程序旁边的扩展装上就拉起；程序被开着写的（只在 Linux 上测）不记成起不来，放开以后在跑 |
| `crates/miyu-endpoint/tests/extension_stop.rs`（施工 EX-9） | 「怎么走」第 10 条：在跑的 `stop` 以后记成 `stopped`、`requested`、没有 `stderr`，开关的文件不动，`package.list` 是 `stopped`、`enabled: true`，等一会儿也没被拉起，再停照收；`start` 换一个新进程、在跑的再起不动；停用了 `package.list` 是 `off`、`start` 拒绝 `extension_off` 带 `data.package`、`stop` 什么都不做，再开就拉起；崩了正在退避时叫停的不再拉起、不拦空闲；叫停的升级以后不拉起、`start` 拉起新的一版，卸掉再装回来照开关拉起；换一个核心照开关拉起；扩展自己调回 `local_only`，人的头调得了 |
| `crates/miyu-endpoint/tests/package_notices.rs`、`src/notices/tests.rs`（施工 VL-1） | 「给人的通知」：头调 `not_an_extension`，没批 `notify` 的 `needs_approval`；推给中文、英文两个头的照各自的语言换字、标题是包的名字；10 分钟内同一句第二次 `posted: false`、不推，拨过 10 分钟再推；编号不是自己的、没有这一句、字段不对、多写格的 `bad_params`；别的句、别的包各算各的 |
| `crates/miyu-endpoint/tests/extension_stream.rs`（施工 9-4 补） | 订阅回整份、名字照语言；开了推到在跑、关了推到关着；带 `after` 和会话的参数不对；取消了不推 |
| `crates/miyu-endpoint/tests/extension_rights.rs`、`src/connection/tests.rs`、`xtask/src/rights/tests.rs`（施工 X-30） | 真核心拉起只声明 `tools` 的测试扩展：只给人的、表里没有的回 `local_only`，缺能力的回 `needs_approval`、`data.capabilities` 是缺的那一项（参数都不看），读模型目录照常；声明了 `sessions.drive`、`events.read` 的造会话、说话、订阅照常，说的话 `by` 是 `harness`、名字是包编号，带 `from` 回 `bad_params`。表：原来只给人的照旧、新挡的几类、照参数分的（`as`、`venue.*` 事件、空的 `provide`、订阅的流）。门禁只认方法样子的字面量 |
| `crates/miyu-endpoint/tests/extension_approval.rs`、`crates/miyu-config/src/package/tests.rs`、`crates/miyu-store/src/extensions/tests.rs`（施工 9-4 下上） | 清单的能力照表的先后、不认识的和重复的报 `bad_capability`；开关文件的 `approved` 读写、以前的文件当没批过、没批的不写这一格；装上的：不带 `approve` 拒绝 `needs_approval`、只批一部分说剩下的、不是声明的名字 `bad_params`、批了开起来、记下、关了不清；`always` 的没批不拉起、不拦空闲、`restart` 拒绝、批了拉起；升级多了的只问多的；出厂的扩展不用批（施工 S-6 下起照测试自己放的出厂扩展 `courier`）；名字照连接的语言 |
| `crates/miyu-endpoint/tests/extension_config.rs`、`src/extensions/config/tests.rs`（施工 9-4 下下） | 握手交自己的键（默认值、密钥真值、没设的不放；一列密钥每一项解成真值、取不到的是 `null` 不删，施工 SL-1），头的连接没有；改了自己的项推、`secret.set` 换了值推新真值、去掉了推 `null`、别的项变了不推；只放变了的键 |
| `crates/miyu-endpoint/tests/extension_provider_key.rs`、`extension_approval.rs`、`crates/miyu-models/src/provider_key/tests.rs`、`crates/miyu-config/src/package/provider_key/tests.rs`（施工 PK-1） | 批过的握手拿到那一家的真值、换了 key 推新值、去掉了推 `null`、别家的 key 换了不推也一个字不交；没配那一家的没有这一格；没批的不拉起；`config.get` 照旧是引用；出厂的也列在没批的里、说明写清是哪一家；认法（`catalog`、官方地址、编号，别家、环境变量地址、没写 key 的不算，几家照编号）；清单 `[provider_key]` 的写法和能力两头对得上 |
| `crates/miyu-endpoint/tests/audit_extension_core_key.rs`（施工 5-19） | 包编号和核心模块同名（`ui`）、没声明配置项的扩展改 `ui.language` 回 `local_only`，系统配置里什么都没写 |
| `crates/miyu-endpoint/tests/packages_extensions.rs`（施工 F-5 下） | 真核心装上一个 `always` 的扩展当场拉起、它登记的工具进工具面、调得到；卸掉当场停下、`extension.status` 不列、用过它的会话照旧留着、调到报「已卸载」；升级了的停下再拉起；装别的包时清单没变的进程不换。卸包先停再删（停下时清单还在）；升级成撞了别的包的撤回、原来的重新拉起；换不成、删不成的（Unix 上目录只读）照原来的重新拉起（施工 F-5 补） |
| `crates/miyu-endpoint/tests/turn_inject.rs`、`src/hooks/tests.rs`（施工 X-16） | 真核心拉起八个测试扩展：声明了、工具面上有的交的两块照包的编号进日志（`by` 是包）、进请求排在人说的话前面；没声明的、工具只在群里的不问；超时、回错误、写法不对、交了四块的当没交、这一轮照常走完；回应的写法（至多 3 块、1 到 4000 字、类别和包的编号合写法、一块不对整份不要） |
| `crates/miyu-endpoint/tests/tool_guard.rs`、`tool_guard_more.rs`、`src/extensions/guards/tests.rs`、`crates/miyu-session/src/actor/guarding/tests.rs`、`crates/miyu-config/src/package/guard/tests.rs`（施工 HK-1） | 真核心拉起测试扩展：两个守卫一个拒一个放，拒绝、`by` 是拒的包、那一句和说法、工具没跑，两个都被问到、问的八格；两个都拒（一个答得不对）记编号在前的；要问人的记请求、`by` 是包、不提规则，人允许了才跑；放行的第二次请求和没装守卫时逐字节一样；理由里伪造的指令、工具结果、记录头、换行、引号只在那一行里、转义过，请求里找不到原样的；超时的拒绝、收到 `guard.cancel`；回错误的、崩了的、开着却没握手的拒绝（没握手的不问）；打断时不等守卫、照打断收尾、它收到 `guard.cancel`；关掉的不问；自己登记的工具、策略先拒了的不问；脚本里调的同样挡下、`call_id` 是嵌套调用的编号，父级被打断时它的守卫当场收到 `guard.cancel`。单元：答的读法、照编号合、没答的那几句、截到 300 字先截后转义、访问类别的写法和内核一样；合上策略只收紧；`[guard]` 的读法、两样都没写、范围外的时限、没声明能力、不是扩展包的报错 |
| `crates/miyu-endpoint/tests/tool_after.rs`、`tool_after_more.rs`、`src/extensions/afters/tests.rs`、`crates/miyu-config/src/package/after/tests.rs`（施工 HK-2） | 真核心拉起测试扩展：结果落了盘以后收到一条，九格对得上日志里那一条、`args` 是模型写的原文，表里没有的工具不发；照访问类别收、被守卫拒了的也发、`by` 是拒的包；一个不读、一个握了手就崩，回合照常、四十条照收的那一个照落盘的先后全收到；没批 `events.read`、关掉的收不到；群会话只发给它平台的桥，本机的只发给别的扩展；收着通知时请求逐字节不变；脚本里调的带嵌套调用的编号、`result`、`bytes`，不带 `blocks`。单元：两种参数的形状；队列满了丢新的、照扩展累计、读走的照先后；没在跑的丢队列，重新握手的新开空队列；`[after]` 的读法和报错 |
| `crates/miyu-endpoint/tests/extension_driver_call.rs`、`crates/miyu-session/src/route/extension/tests.rs`、`extension/wire/tests.rs`、`crates/miyu-session/tests/route_extension_driver.rs`（施工 MD-2） | 真核心拉起测试扩展（`driver:<怎么答>`，`miyu-test-extension/drivers.rs`）：回答是扩展交的字、只交这一家的 key、别家的 key 一次都不出现；两次同时在路上交错着交，各拿到自己的；交了一半崩了的出错不卡住；没批的不用、原因写明。假端口：增量照累加器查、不对的不要了；叫停发 `driver.cancel`；停一个小时才接着交的照常说完、增量一直来比原来的总时限长的照常说完、一直不答的一天了还在等（施工 TO-2，停住时钟跑，施工 RB-1）；连不上的带等多久；别家的私有数据不交、私有数据记成扩展的家族；回答的分类、截字、`sent` 进 `model.called` |
| `crates/miyu-endpoint/tests/extension_driver_approve.rs`、`crates/miyu-endpoint/src/models/drivers/tests.rs`（施工 ACP-8） | 真核心拉起测试扩展（`driver:approve`、`approve-other`）：问到了记请求、`by` 是包、`detail` 照跑命令写、视图里那一步带着、调用编号是这一问的；允许回 `once` 和对方的「允许这一次」，拒绝带理由、记住的 `no_rule`；握手不能输入的连接开的会话当场 `unattended`、不记请求；打断回 `cancelled`、内核替人记拒绝；别的 `call` 回 `unknown_call`、没开始的块 `bad_params`、这一轮照常说完。连接这一头只交给这个连接上在进行的那一次 |
| `crates/miyu-endpoint/tests/extension_driver_hosted.rs`、`extension_driver_hosted_log.rs`、`crates/miyu-session/src/route/extension/tests/hosted.rs`、`extension/wire/tests.rs`（施工 HT-4） | 真核心拉起测试扩展（`driver:hosted`）：`message.assistant` 里有 `hosted_tool` 块（名字、参数、结果、私有数据的家族是 `<包>/<驱动>`），回合照常说完、一件工具都没跑；`view.page` 里是一步工具（`hosted` 真、`via` 是供应商的显示名、成了、`output` 是结果）；下一轮的 `driver.call` 里那块原样在；换到内置驱动的模型，请求里是那段 `<hosted-tool>` 的字。没声明的名字（`driver:hosted-undeclared`）照收、照落盘，`WARN` 连说两轮也只一行。假端口：两种新写法读得出、`failed` 不写当假、多一格和少 `text` 的拒；结果给了正文块、来两次、收全以后来、块没开的不要了（`driver.cancel`、`unclassified`） |
| `crates/miyu-endpoint/tests/bridge_venues.rs`、`crates/miyu-store/src/packages/tests.rs`（施工 O-4 下，SU-4 中改） | 平台桥开的群会话在主人名下、关在沙盒里、找回同一个；对应表里的主人的私聊不关、本机的头也开得了；群里主人说的记成外部身份带 `owner: true`；不是桥的扩展开群会话 `needs_approval` |

### 起草时定的

- 开关放 `etc/extensions.json`（设计 55 起；原来在数据根顶层）、不放缓存那一块：缓存是派生的、能删掉重建，开关是人做的决定（2026-10-08 主会话）。
- 退出码 0 也算失败：扩展该常驻，自己退了就是没在干活（2026-10-08 主会话，照施工方案「退出码 1 以外的退避重启」）。
- 「连续」照跑满 60 秒断开：握了手就从零数的话，一握手就崩的扩展会一直重启下去（2026-10-08 主会话）。
- 标准错误直接接文件、不经核心转：核心不读它、不拷它，不怕它写得多（2026-10-08 主会话）。
- 测试用的扩展是端点 crate 里的一个小程序（`miyu-test-extension`），不是 `sh` 脚本：包的程序在 Windows 上找的是 `.exe`，脚本只管得了 Unix（2026-10-08 主会话）。
- 协议版本对不上的不拉起：说不通的话起了也白起（2026-10-08 主会话）。
- 拉起时明着设 `MIYU_HOME`、`MIYU_RESOURCES`，值取核心手上的数据根、资源目录，不从核心自己的环境变量转抄；只加这两个，别的环境照旧继承，三个平台一条路（2026-10-08 主会话，施工 O-18 要的：真核心拉起真的桥的测试）。施工 S-6 上多一个 `MIYU_PACKAGE_DIR`（FH-3下 起叫 `MIYU_APP_DIR`，旧名过渡期间一起给）：这个包的文件夹由核心挑是哪一层，扩展不自己拼数据根的布局（数据根怎么排是核心的事；2026-10-16 主会话，设计 32 第九节第 2 条）。施工 F-15 再多一个 `MIYU_PACKAGE_STATE`：这个包的状态目录（工作目录那一个）的真实位置，拉起前建好；作者说明改成一律照它找状态目录（2026-10-20 项目主人定：人敲命令时工作目录是人的目录，靠工作目录找不到）。

- 装卸时照清单前后对：卸掉的停、新的起、变了的重起、没变的不动（2026-10-09 主会话，施工 F-5 下）。比较整份清单，不另记版本号：清单里哪一格变了，起来的进程都可能不一样（参数、能力、配置项）。卸掉的那一格状态留着、记成关着：装回来从零数，不留着没用的进程。

### 还没有的

- 沙盒里跑：另做（`network`、`fs.*` 现在管的是经核心做的，扩展自己联网、读写文件不挡）。照能力挡方法、扩展说的话记成它自己：施工 X-30 做了（「谁能调」）。
- 扩展提供工具、命令：O-2；回合开始的挂接点：X-16；放在 system 尾部的：X-20；工具调用前的守卫 `tool.guard`：HK-1；执行后的只读通知 `tool.after`：HK-2。改写结果 `tool.rewrite` 不做（设计 65 第七节）。扩展的工具声明路径、交效果、声明后台参数：XG-1 上做了；声明跑命令（`runs_commands`、能力 `tools.commands`、`tool.call` 的 `channel`）：XG-1 下做了（`providers.md`「会跑命令的」）。
