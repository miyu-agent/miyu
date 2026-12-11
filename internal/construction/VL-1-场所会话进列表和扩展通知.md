# VL-1　软件包声明了的场所会话列进会话列表，扩展能发通知

状态：已完成，等项目主人验收（2026-12-11）。

## 目的

项目主人 2026-12-11 定（经 core1 转），语音助手做实了以后提的两件，核心不认识任何一个包：

1. 软件包在清单里声明 `[connection] sessions`（分语言的组名），它的平台上的场所会话就列进本机的会话列表，带 `listed_by`，头照组名分一组、只读地看（VW-1 的那一套），发话照旧拒 `venue_session`。同一步拿掉核心里认语音助手的那几行（`venues::VOICE`、`owner_builtin` 的判法），改成清单声明 `[connection] owner`。
2. 扩展能经 `notice.post` 给人发通知：新能力 `notify`，装的时候批；核心照包、照那一句限流，照连接的语言换成字，推给订了 `notices` 的头。总线的公认名字多一个出错码 `quota`。

## 补（同一天）：主人的头在语音会话里能操作

项目主人 2026-12-11 追加定（经 core1 转）：语音会话不能 `/clear` 很怪。清单既声明了 `sessions`、又在这个平台上声明了 `owner` 的（现在只有语音助手），它没关起来的场所会话，人的头做的都当成那个主人做的；没声明 `owner` 的（QQ 群这类）照旧只读。

- 核对过：人的头碰到 `venue_session` 只在三处，`methods/session.rs` 的 `send`、`commands.rs` 的 `speaker`（内置命令、模板、MCP 提示词共用）、`commands/catalog.rs`；改名、置顶、删、导出、换配置不拦主人本人（不关）的场所会话（`connection/checks.rs`）。删了的挪进回收处，`venue.session` 的 `find` 只看还在的会话，找不到就另造（测试里删了再找，`created: true`、编号不同）。
- 定下的：人的头是「没有包的连接」（`Caller.package` 是空的，命令那一路在 `RunParams.person`）；不带 `as` 时照 `as` 是那个主人走 `venues::speaker`（本人、带 `via`）。`!` 开头的照旧 `shell_not_allowed`、`cwd` 照旧只给本机会话：主人这次说的是说话、命令、会话表上的操作。MCP 提示词、整页命令原来只认本机会话的，改成平台上的人说的（带 `as`）才不给。列表那一项多 `operable: true`：有声明的主人、日志第一条没关起来才写（只给这种平台读一次第一条）。
- 蓝图：`venues.md` 新的一节「主人的头在场所会话里」、「在哪」、「起草时定的」，`protocol.md` 的 `session.list` 第 1 条；设计 18 第十一节、Q16，设计 20 第九节；参考文档 `sessions.md`、`venues.md`、`dev/manifest.md`。
- 验收：`cargo test -p miyu-endpoint --test all -- the_owner_s_head`：语音会话列表写 `operable`、QQ 的不写；说话记成本人、`via` 是 `voice:owner`；`/clear`、命令目录、改名、删都成，删了再找另造一个；QQ 的说话、`/clear`、命令目录都 `venue_session`。退回 `as_owner`（照旧拒）这一条在说话那一步红。

## 动手前核对的

- 场所会话挡在三处：`list.rs` 的 `local`（`session.list`、订阅回应），`listing.rs` 的 `entry`（`sessions.changed`），`spawn.rs` 的 `sessions` 工具和 `history`。人的头打开关着的场所会话只读（`sessions/peek.rs`），主人本人的私聊不关，发话不带 `as` 的回 `venue_session`（`methods/session.rs`）。这几道都不动，只放宽前两处的挑法。
- 核心里认语音的只有 `venues.rs` 的 `VOICE`、`voice_owner`、`owner_in` 的那一支、`binding` 的那一支，和 `packages/fill.rs` 的 `owner_builtin`。别的 `voice` 都是通用的语音消息（`sent` 的 `voice`、`voice_max_ms`、`core/venues/voice.txt`、`provide/voice.rs`），和语音助手无关。
- 通知原来只有定时任务的两种，广播的是写好的一整行（`schedules/notices.rs`），转发时不看连接的语言。包的说法照 PK-H1 的约定放在包文件夹的 `human/<语言>.json` 的 `said`，编号 `software/<包>/<名字>`，查法在 `provide/said.rs`。

## 定下的（技术细节，照推荐定）

1. `[connection] owner` 写一个平台身份（例如 `"voice:owner"`）：短名字的写法，第一个 `:` 前面是这个包 `platform` 里的一个、后面不空，不合的 `bad_platform`（`detail` 是 `connection.owner`）。它在那个平台的场所里就是主人，不用写进对应表；别的平台的场所里照外人。`venue.binding` 问它，只有接这个平台的桥问才答 `true`。规矩同原来的 `voice:owner`，只是从写死换成照装着的包的清单读。
2. `package.list` 的 `connection` 照旧写 `owner_builtin: true`，改成照清单写没写 `owner` 判：头不用改。
3. 列进会话列表的场所会话：场所编号的平台前缀，是装着的（`system_packages`，关了的也算，同 `platforms_of_package`）、清单写了 `sessions` 的包的一个平台。几个包声明同一个平台的，照包编号排在前的那个。子会话、分叉出来的支线照本机会话一样列（带 `parent`），`oneshot`、`dream` 照旧挑。列的时候现算，以前的会话不用迁。
4. 列表那一项多 `listed_by: "<包编号>"`，本机会话不写，字节不变。`package.list` 的 `connection` 多 `sessions`：照连接的语言挑的组名，没写的不带。
5. 通知搬进自己的模块 `crate::notices`，核心拿着它，唤醒表拿一份克隆。广播照旧是字：写好的一整行照原样转；包的通知广播的是「`package` 换行 JSON」，转发时照这个连接这一刻的语言换成字（同 `backstage::mine` 的做法）。
6. `notice.post {key, fields?}`：`key` 是 `software/<自己的包>/<名字>`，照包的英文那一份查，有这一句、字段和占位一个不多一个不少、值都是字（同 PK-H1 的 `human`）。不是扩展的连接 `not_an_extension`，没批 `notify` 的 `needs_approval`，参数不对 `bad_params`（编号不对的 `data.field` 是 `key`，字段对不上的是 `fields`）。同一个包同一句 10 分钟内只推一次，挡下的回 `{"posted": false}`，不算出错；推了的回 `{"posted": true}`。间隔写成模块顶上的常量 `EVERY`，同别处的上限。时刻照唤醒表的钟（测试能拨）。
7. 推送 `notice {"kind": "package", "package", "title", "text", "at"}`：`title` 是包的名字、`text` 是那一句，都照连接的语言；到推的时候包没了、那一句没了的不推，记一行 `WARN`。托盘认领的规矩不变。
8. `quota` 只是协议文档里的一个出错码：核心不认总线方法的出错码，照旧转成 `method_failed` 带 `data.code`。

## 蓝图改哪几节

- `venues.md`：「是什么」的「不在本机的头上」、「对外的样子」加「清单声明的主人」、最后一段「不在本机的头上」改成声明了的列进会话列表；「在哪」「起草时定的」。
- `packages.md`：格式里 `[connection]` 两格、`package.list` 的 `connection`、`bad_platform`、测试表。
- `extensions.md`：能力表二十四个、`notify`；「谁能调」加一行；新的一节「给人的通知」；测试表。
- `protocol.md`：方法表 `notice.post`，`session.list` 的回应、第 1 条，「会话列表的推送」那一句，推送表 `notice`。
- `schedules.md` 第七节：通知挪到 `notices.rs`、多一种 `package`。
- `methods-v1.txt` 加 `notice.post`。
- 设计 `18-通讯平台.md` Q16、第十一节照重开条件改；`20-语音.md` 第三节出错码、第九节主人和会话列表。
- 参考文档 `sessions.md`、`packages.md`、`venues.md`、`bus.md`、`extensions.md`、`pushes.md`、`connection.md`，作者文档 `dev/manifest.md`、`dev/extensions.md`，用户手册 `guide/packages.md` 的能力表，中英两份。

## 不做什么

- 不改 `sessions` 工具、`history`：她照旧看不到场所会话。
- 不放宽只读：列进来的照旧只能看，人的头发话照旧 `venue_session`。
- 不改语音包、im、头的仓库（下面「别人要跟的」）。
- 通知不存盘、不补发，同原来。

## 别人要跟的

- 语音包：`voice-assistant` 的清单写 `[connection] owner = "voice:owner"`、`sessions = {…}`，`[package] miyu` 写到这一版；不写 `owner` 的，钉到这一版核心以后 `voice:owner` 不再是主人，语音会话会关进沙盒。要通知的包声明 `notify`，额度用完回 `quota`。
- 网页、终端：会话列表照 `listed_by` 分组，组名照 `package.list` 的 `connection.sessions`；`notice` 多一种 `kind: "package"`，照 `title`、`text` 弹。

## 验收

- `cargo test -p miyu-config --lib connection`：`sessions` 读成分语言的字，`owner` 只收自己平台的身份，写错的报 `bad_platform`、报在那一行。
- `cargo test -p miyu-endpoint --test all -- listed_venues`：声明了的平台的场所会话列进 `session.list`、带 `listed_by`，没声明的不列；推送里一样；她的 `sessions` 工具照旧不列；`package.list` 的 `connection.sessions` 照语言挑。
- `cargo test -p miyu-endpoint --test all -- voice_owner`：清单写了 `owner` 的桥报那个号是主人，别的平台的桥报不算；同一个平台没写 `owner` 的，`voice:owner` 照外人。
- `cargo test -p miyu-endpoint --test all -- package_notices`：没批 `notify` 的 `needs_approval`，头调 `not_an_extension`，编号不是自己的、没有这一句、字段不对的 `bad_params`；推送照连接的语言换字；10 分钟内同一句第二次 `posted: false`，拨过 10 分钟再推。
- 退回看见红：`list` 只认本机、`entry` 只认本机、`owner_in` 认写死的 `voice`、不检查 `notify` 的，各自的测试红。
- 门禁全过。

## 风险

- 写了 `owner` 的包，它的平台上那个号的私聊不关沙盒：只能写自己平台的号，装的时候照旧要批 `act_for_external`；平台桥本来就碰得到它那几个平台的全部场所会话。
- 语音包没跟上就钉了这一版核心的，语音会话关进沙盒（见「别人要跟的」）。
- 转发通知时每条读一次包的 `human/<语言>.json`：限流以后一句 10 分钟一次，量很小。
