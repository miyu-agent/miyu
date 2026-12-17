## 场所会话与外部身份（核心那一半）

### 是什么

通讯平台的桥（接入通讯平台，施工 S-6 下起在自己的仓库，现在叫 `miyu-agent/miyu-im`，原名 `miyu-onebot`）把平台上的人接进会话。核心不认识 QQ，只给几样通用的东西（`18-通讯平台.md` 第十六节 Q27）：

- **主人对应表** `external.bindings`：配置里一张平台身份的表，写了非空值的身份就是主人（值写什么都算，im 写 `owner`）。是不是主人，核心查它认，不信桥的一面之词。
- **场所会话**：一个场所（一个群、一个私聊）一个主线会话，桥用 `venue.session` 找回或者造。
- **代表外部的人说话**：`session.send` 多一格 `as`，桥说明这一句是平台上的谁说的、他在场所里是什么身份、桥担不担保他可信。代表别人认不出主人：认主人是核心自己查表。桥担保的可信（施工 SEC-9）只管关起来的会话里这一轮进不进沙盒，不给主人才有的那些。
- **场所会话的沙盒开关**（施工 SEC-10）：关起来的会话每个一个，默认开；桥在 `venue.session`、`session.configure` 里写 `sandbox: false` 关掉以后，这个会话每一轮不管谁叫的都照会话的级别跑。平台声明了主人的，开关关着时人的头也能当那个主人操作它；造的时候就关掉的派得了子代理（施工 VL-4）。
- **不在本机的头上**：场所会话不进 `session.list`、`sessions.changed`，跨会话的工具也不列它们（`18-通讯平台.md` 第十一节）。软件包在清单里声明了 `[connection] sessions` 的平台例外（施工 VL-1）：它的场所会话列进会话列表、带 `listed_by`，只读地看。
- **清单声明的主人**（施工 VL-1）：平台桥的清单 `[connection] owner` 写一个自己平台上的平台身份（语音助手写 `voice:owner`），它在那个平台的场所里不用写进对应表就是主人。核心不认识哪个包、哪个平台。

状态：图纸，施工 O-3 做了（2026-10-07 主会话；形状给通讯平台的会话对过，对应表的写法、对应表改了怎么找回由项目主人同一天定）。由施工 O-3 做，斜杠命令施工 O-6 做了（2026-10-07 主会话；命令名、`/stop` 停到哪由项目主人同一天定）。`venue.binding` 施工 O-31 前、`venue.sessions` 施工 O-32 前做了（通讯平台的会话写、核心审）。

### 在哪

| 代码 | 管什么 |
|---|---|
| `crates/miyu-config/src/key.rs` | 键的占位多一种 `<external>`：平台身份，照短名字的写法 |
| `crates/miyu-endpoint/src/settings.rs` | `ExternalSettings`：`external.bindings.<external>`，项目配置不能写 |
| `crates/miyu-kernel/src/origin.rs` | `Person` 多 `via`（私聊里经哪个平台身份认出来的本人）；`External` 多 `owner`（对应表认出是主人的才写 `true`）、`role`（桥报的场所里的身份） |
| `crates/miyu-store/src/index.rs`、`index/row.rs` | 索引一行多 `venue`，版本 3 |
| `crates/miyu-endpoint/src/venues.rs` | `venue.session`：照场所加关不关找回或者造；`as` 怎么认、记成谁（照对应表和会话关不关）；`venue.binding`：问一个平台身份是不是主人（施工 O-31 前） |
| `crates/miyu-endpoint/src/sessions/peek.rs`、`crates/miyu-endpoint/tests/owner_views_venue.rs`（施工 VW-1） | 主人只读地看关着的场所会话：只读方法的白名单 `READS`、判法 `peeks`（第 4 道、`blob.get`、`session.shown` 共用）；人的头订阅、读页、取图成，发话、重做、换配置 `session_not_found`，接别的平台的桥读的也碰不到；协议方法表里表外的逐个拒 |
| `crates/miyu-endpoint/src/venues/owners.rs`、`crates/miyu-endpoint/tests/voice_owner.rs`（施工 VA-1，VL-1 改成照清单读） | 清单声明的主人：装着的包清单 `[connection] owner` 写了的平台身份；只在它那个平台的场所里算，`venue.binding` 只对接那个平台的桥答是主人。测试：声明了的是本人、别的平台的桥报这个号照外人、同一个平台没声明的照外人（原来写死的 `voice` 不再算） |
| `crates/miyu-endpoint/src/list/shown.rs`、`crates/miyu-endpoint/tests/listed_venues.rs`（施工 VL-1） | 会话列表里的场所会话：声明了 `sessions` 的平台 → 包、它在这个平台上声明的主人；`session.list`、订阅的回应、`sessions.changed` 照它挑、写 `listed_by`、`operable`。测试：声明了的列、带 `listed_by`，没声明的不列、不推，`package.list` 的 `connection.sessions` 照语言挑；声明了主人的，人的头说话记成本人（`via` 是那个号）、`/clear`、命令目录、改名、删都成，删了再找另造一个新的，列表写 `operable`；只声明了 `sessions` 的照旧 `venue_session`、不写 `operable` |
| `crates/miyu-endpoint/src/list/shown.rs` 的 `Shown::heard`、`list.rs` 的 `scan_kept`、`listing.rs` 的 `entry`，`crates/miyu-endpoint/tests/listed_venues.rs`、`src/list/tests/indexed.rs`（施工 VL-3） | 没有过对话的场所会话不列、不推：没说过话的不在 `session.list`、订阅的回应里，本机的空会话照列；推出来的每一项都已经有第一句话；索引那一行是说话以前写的，补到末尾照样列得出来 |
| `crates/miyu-endpoint/src/venues.rs` 的 `as_owner`、`commands.rs` 的 `speaker`、`commands/catalog.rs`、`methods/session.rs` 的 `send`（施工 VL-1 补） | 人的头不带 `as` 在能当主人操作的场所会话里说话、说命令、列命令目录 |
| `crates/miyu-endpoint/src/venues/operable.rs`、`sessions/confined.rs` 的 `reachable`、`crates/miyu-endpoint/tests/venue_operable.rs`（施工 VL-4，VL-5 补） | 能当主人操作的判法（平台声明了主人；没关起来，或者关着但沙盒开关这一刻关着），开关照索引那一行补到日志末尾的读；第 4 道、`as_owner` 共用。测试：桥造关着、关掉沙盒的会话，人的头说话记成外部身份带 `owner`，命令、换配置、改名成，写 `sandbox` 回 `needs_approval`；桥开回开关推一条不带 `operable` 的，说话、命令、删 `session_not_found`；再关掉推一条带 `operable` 的，删得了；没声明主人的平台关了开关照旧 `session_not_found`。VL-5 补：人的头说的那一句在下一次请求里是 `[时:分] live:owner (owner): 在吗`；桥照 `seal_after: 1` 分出来的支线跑完一轮封存，推一条不带 `operable` 的，再发 `session_sealed`，列表里父会话照旧 `operable`、支线不写 |
| `crates/miyu-endpoint/tests/venue_find_confined.rs`（施工 VL-3） | 「场所加关不关」找回：同一个场所关着的、没关起来的都有时各找各的，找不到一样的另造；主人删了没关起来的那个，再找另造一个，不拿关着的顶上；关着的那个原样留着，人的头删它回 `session_not_found` |
| `crates/miyu-endpoint/src/venues/sessions.rs`（施工 O-32 前） | `venue.sessions`：列出桥接的平台的场所会话，每个场所一个 |
| `crates/miyu-endpoint/src/venues/plugins.rs`（施工 O-60） | `venue.plugins`：桥说一个场所开着哪些场所插件，整份替换，只管自己平台的场所 |
| `crates/miyu-session/src/plugins.rs`（施工 O-60） | `VenuePlugins`：每个场所开着的场所插件（内存里），工具面、快照怎么照它筛，回合里调到刚关掉的怎么判 |
| `crates/miyu-session/tests/venue_plugins.rs`、`crates/miyu-endpoint/tests/venue_plugins.rs`（施工 O-60） | 没说过的不给、开了下一轮给、关了下一轮没有、这一轮里刚关掉的再调回暂时不可用；没写 `plugin` 的照旧；本机会话不看；`plugin` 写错的 `bad_tool`；别的平台的、名字写错的 `bad_params`；本机的头 `needs_approval` |
| `crates/miyu-endpoint/src/venues/message.rs`、`crates/miyu-kernel/src/event/venue.rs` | `session.send` 的 `venue` 怎么查、记成什么（施工 O-13 上）；合并转发 `forwards` 的写法和上限（施工 O-34） |
| `crates/miyu-endpoint/src/appending.rs` | `events.append`：种类、大小、格怎么查，记成谁（施工 O-13 上） |
| `crates/miyu-endpoint/tests/venue_binding.rs`（施工 O-31 前） | `venue.binding`：桥问是主人的、没写的；写错的、多写格的、一次问几个的 `bad_params`；本机的头 `needs_approval`；只读 |
| `crates/miyu-endpoint/src/settings/tests.rs` | 主人对应表这一项在起来时就认 |
| `crates/miyu-endpoint/tests/platform_tools.rs`、`crates/miyu-config/src/package/links/tests.rs`（施工 IM-3） | 清单写两个平台：`tg:` 的群工具面有 `tg_send`，本机也给的 `qq_send` 也有（施工 IM-7），只给群和私聊的 `qq_poke` 没有，`qq:` 的群反过来，本机的会话都有；预设关了这个包，`tg:` 的群里 `tg_send` 照给、`qq_send` 不给；`qqnote`（没下划线）、`note` 哪里都给；两个平台的场所都能 `venue.plugins`，别的平台的 `bad_params`；主人第二个平台的私聊归主人、桥碰得到、列得出；软件包列表另带 `platforms`。列表空的、重复的、写法不对的、不是字的 `bad_platform` |
| `crates/miyu-endpoint/tests/venue_sessions.rs`（施工 O-32 前） | `venue.sessions`（两、三份核心先后起在同一个数据根上）：列得出、从新到旧；删了的、别的平台的、桥自己造的本机会话不列；从回收处拿回来的旧的、对方写进对应表另开以后关着的旧的不列；对应表里删掉了照列；多写格的 `bad_params`；本机的头 `needs_approval`（施工 SU-4 中改） |
| `crates/miyu-endpoint/src/venues/records.rs` | `venue.records`：照会话日志和快照里的时区渲染判官看的记录（施工 O-24） |
| `crates/miyu-endpoint/src/venues/records/read.rs`、`records/pass.rs`（施工 V-39 上；怎么放、骨架在 `sweep.rs`、`sweep/bones.rs`，施工 SP-2 挪出去和问话列表共用，V-43 挪到 `miyu-store`） | 判官的记录边读边记：一遍读下来只留要显示的最后几条、撤回和引用的编号；撤销过的照样交给真的有效历史，前面谁都碰不到的那一截收下就放；放早了的再读一遍、骨架认不得的整份读（下面第 3 条）；只解判官要的种类（施工 V-39 上补，`read.rs` 的 `ONLY`） |
| `crates/miyu-endpoint/src/venues/records/recent.rs`（施工 V-44） | 判官的记录窗：载入着的会话旁边留着判官回答要的那几样（记录总数和最后 128 条、撤回、引用能指到的编号），追加的事件落了盘顺手更新（`miyu_session::Onlooker`），照它答；撤销、恢复、撤回排着的话、答不了的照边读边记的整份读，作废了的下一问顺手重建（下面第 3 条） |
| `crates/miyu-endpoint/src/venues/records/tests/`（施工 V-39 上） | 以前的整份读法照抄当准绳：照种子造的三千段群会话（撤销、恢复、撤回排着的话、很早的触发和引用、压缩），每一条当要判的、几样窗口和放法，新旧一个字节不差；撤销、撤回的下界以前的那一截前后原样都在；分几段的真文件、坏行、半行、序号断、段名不对、没有的报一样的错，先后一样；读的时候日志还在长的只看头一遍读到的。施工 V-39 上补：新的喂每一行只解判官要的种类读成的，准绳照旧全解；生成器另造工具结果、注入的事实、不认识的种类、暂停着没发出去的请求、照回合里到的回报接着开的下一轮、种类写在正文后面的；真文件另和 V-39 上的读法（每一行全解，`tests/old.rs` 的 `Full`）比；不要的种类正文合 JSON、不合写法的照读（V-39 上报坏了），外壳坏了、正文不是合法 JSON、要的种类正文不合写法的照报。施工 V-44（`tests/recent.rs`）：照种子造群会话（一半长段不撤），一批批写进日志、交给记录窗，中间随时问判官（最新的、往前几条、很早的、没有的，窗口各样），照端点的 `answer` 答的和整份交给有效历史挑的逐字比；窗留多少多半调小，逼出挤掉、不够、撤回多过上限、作废重建、建窗时日志还在长（补读、交得慢）的几种；引用的哈希撞了的（窗里的、读回的）退回整份读。种子数（施工 CI-2）：三千段的对照平时每份只比前四十段、真文件 15 份、记录窗 250 段；`MIYU_RECORDS_FULL` 三千段每样窗口都比、真文件 150 份、记录窗 6000 段，CI 的 randomized 那一项设 |
| `crates/miyu-endpoint/tests/venue_voice_limit.rs`、`crates/miyu-session/tests/caller.rs` 的 `a_reported_voice_limit_…`、`crates/miyu-kernel/src/session/tests/voice_limit.rs`（施工 VM-2） | 造的时候没报 `voice_max_ms` 的会话，找回时报了：记一条只写它的 `session.policy_changed`、`by` 是桥，之后的 `tool.call` 带上；再报一样的、不报的什么都不记；开着的会话当场换，重新载入照日志算回来；内核撤掉的回合里报的也算，分叉照分叉点那一刻的 |
| `crates/miyu-endpoint/tests/venue_judge.rs` | `venue.records` 的写法、写错的、没有的会话（施工 O-24） |
| `crates/miyu-endpoint/src/responding.rs` | `session.respond`：参数怎么查，交给内核的 `Respond`（施工 O-14 上）；`session.note`：交给内核的 `Note`，事实的查法两边共用（施工 O-14 补） |
| `crates/miyu-endpoint/tests/respond.rs` | 照旁听的几条开一轮、`triggers` 排好去重、事实接在后面；写错的什么都不记；`not_ambient`、`already_answered` 带上是哪几条；同一个编号再发只算一次（施工 O-14 上） |
| `crates/miyu-endpoint/tests/note.rs` | 空闲时记下、不带回合编号、不开回合，下一轮的请求里排在触发前面；正在跑一轮时带回合编号；空的、太多的、写错的什么都不记；同一个编号再发只算一次（施工 O-14 补） |
| `crates/miyu-endpoint/tests/venue_records.rs` | `venue` 原样记下、旁听的不开回合、写错的什么都不记；`events.append` 收的三类、回应带序号、不带回合编号，拒的几种；扩展只能写自己的包那一段（`bridge_venues.rs`）（施工 O-13 上）；带的东西的 `size` 原样记，负的、小数、字、多写 `duration` 的拒（施工 O-33） |
| `crates/miyu-endpoint/tests/venue_forward_index.rs`（施工 O-61） | 转发里带的东西的 `index` 原样记、没写的不写；写在 `venue.media` 里的、0、负数、不是整数的 `bad_params`，什么都不记 |
| `crates/miyu-endpoint/tests/venue_quoted.rs`（施工 QT-1） | `venue.quoted` 原样记下；没写 `reply_to`、套 9 层、名字空白、缺 `text`、空的转发列表、写了 `shown`、多写格的 `bad_params`、什么都不记；条数和字节数没有另外的上限（施工 O-34 补），以下几种消息核心都会收下：加上被引用的这一条共 101 条、被引用的这一条里面套 200 条、正文 21000 字节、合起来超过 40 KiB、套 8 层 |
| `crates/miyu-endpoint/tests/venue_forwards.rs`（施工 O-34） | `venue.forwards` 原样记下，只有转发、正文空的照旧 `empty_message`、什么都不记；套 9 层、名字超长或带换行或空白、空列表、`more` 写 0 或负的、空的 `nodes`、多写格、带的东西写错的 `bad_params`；条数和字节数没有另外的上限（施工 O-34 补），以下几种消息核心都会收下并原样记录：一个转发 250 条、合起来 300 条、套在里面的转发 100 条、一条正文 21000 字节、合起来超过 40 KiB、套 8 层 |
| `crates/miyu-endpoint/tests/venue_shown.rs`（施工 O-35） | `venue.media` 的 `shown` 是真的原样记、假的不写；带的东西全是交了原图的、正文空、没有附件的 `empty_message`；转发里写了 `shown`、写的不是真假的 `bad_params`；都什么都不记 |
| `crates/miyu-endpoint/tests/bridge_trusted.rs`、`venues.rs` 的 `as_trusted_is_kept_on_externals_and_not_on_the_owner`、`respond.rs` 的 `direct` 那两格（施工 SEC-9） | 桥在群里写了 `as.trusted` 的记成外部身份带 `trusted`，对应表里的主人照旧带 `owner`，没写的不带；不是布尔的 `bad_params`、什么都不记；`session.respond` 收 `direct`，不是布尔的 `bad_params`；人的头往关着的群会话发 `as.trusted`、照记下的几条开轮都 `session_not_found`；主人的私聊里对应表认出的本人照旧记成本人、不带 `trusted`，别的号照记 |
| `crates/miyu-endpoint/src/venues/sandbox.rs`（施工 SEC-10） | 场所会话的沙盒开关：谁能写（接这个平台的桥），交给内核的 `SetSandbox`；`venue.session`、`session.configure` 共用 |
| `crates/miyu-endpoint/tests/venue_sandbox.rs`（施工 SEC-10） | 桥找回群会话时报 `sandbox: false`：记一条只写它的 `session.policy_changed`、`by` 是桥，之前群友叫的一轮要执行命令的工具照「这里不能跑命令」拒，之后群友叫的一轮交到扩展手里；再报一样的、不报的什么都不记。桥用 `session.configure` 改已有的群会话同样当场生效、一样的不记，不是布尔的 `bad_params`；主人本人的私聊写了不理、什么都不记；人的头改关着的群会话 `session_not_found`，改本机的会话、主人本人的私聊（`session.configure`、`venue.session`）`needs_approval` |
| `crates/miyu-endpoint/src/venues/bridge.rs`（施工 SU-4 中） | 平台桥照包认：核心拉起的、清单写了 `[connection] platform` 的；它接的平台 |
| `crates/miyu-endpoint/src/list.rs` | 列会话、推会话列表时跳过场所会话 |

### 对外的样子

**主人对应表**（配置，2026-10-07 项目主人定按编号的表）：

```toml
[external.bindings]
"qq:10001" = "owner"
"qq:10002" = "owner"   # 小号
```

| 键 | 类型 | 默认 | 层 | 项目配置 | 生效时机 |
|---|---|---|---|---|---|
| `external.bindings.<external>` | 名字（写什么都算主人） | 没有 | 系统 | 不能写 | `now`：下一句照新的认 |

- 键是平台身份，照短名字的写法（1 到 128 字节，没有控制字符），裸着写不下的照 TOML 加引号。主人有几个号写几行。
- 值写什么都算主人（im 写 `owner`），空的当没写。

**问对应表**（施工 O-31 前，2026-10-10 核心定；通讯平台的桥挡在场所里做的事要的，`providers.md`「在场所里做的事」）：`venue.binding {"id": <平台身份>}`，回应 `{"owner": <布尔>}`：这个号在主人对应表里（是主人）的是真。

1. 一次只问一个号；只读，对应表照旧。照这时的配置答（对应表改了，下一次问照新的）。
2. 只给平台桥（核心拉起的、清单写了 `[connection] platform` 的包的扩展，`venues/bridge.rs`）；别的连接照没批 `act_for_external` 回 `needs_approval`。
3. `id` 写错的（不合短名字的写法，例如空的）、多写格的、少写的回 `bad_params`。

**清单声明的主人**（施工 VL-1，2026-12-11 项目主人定：核心里不留认语音助手的那几行，改成清单声明；以前写死的是施工 VA-1 的 `voice:owner`）：平台桥的清单 `[connection] owner = "<平台身份>"`（`packages.md`「格式」）。

1. 写的是这个包自己平台上的号：第一个 `:` 前面是它 `platform` 里的一个，读清单时查（不合的 `bad_platform`）。
2. 在那个平台的场所里（场所编号的平台前缀和它的一样），这个号不用写进对应表就是主人：私聊不关沙盒、说的话记成本人（带 `via`），群里记成带 `owner` 的外部身份，同对应表里的。别的平台的场所里照外人。
3. `venue.binding` 问它：接那个平台的桥问答 `true`，别的桥问答 `false`。
4. 照装着的包（`system_packages`，关了的也算，同平台桥的认法）每次现读。`package.list` 的 `connection` 照它写 `owner_builtin: true`（`packages.md`）。

**列场所会话**（施工 O-32 前，2026-10-11 和通讯平台的会话对过形状：桥起来就订阅，不等每个场所来一条消息才找）：`venue.sessions {}`，回应 `{"sessions": [{"session": <编号>, "venue": <场所>}, …]}`，从新到旧（照会话编号，就是照造的先后）。只给这两格。

1. 主会话里，每个场所只看最新的那一个（场所不是 `local` 的，删了的、导进来的只读存档都不算，存档的施工 DM-2）；场所编号的平台前缀（第一个 `:` 前面那一段）在这个包清单 `[connection] platform` 里（施工 IM-3 起能写几个）的列。平台只认前缀，不算解读场所编号。对方后来写进对应表、另开了不关沙盒的那一个，这个场所最新的就是它；对应表里删掉了也照列（谁关沙盒等对方再来一句由 `venue.session` 照对应表算）。
2. 不分页：一个平台的场所是桥进过的群和私聊，桥起来时一次要全。
3. 只给平台桥，别的连接回 `needs_approval`（同 `venue.binding`）。多写格的回 `bad_params`。只读。

**`venue.session`**（命令）：找回或者造一个场所的主线会话。

| 参数 | 类型 | 说明 |
|---|---|---|
| `venue` | 字符串，必写 | 场所编号，短名字的写法，例如 `qq:private:10001`。核心不解读 |
| `kind` | 字符串，必写 | `private` 或 `group` |
| `peer` | 字符串 | 私聊的对方，平台身份，`private` 必写，`group` 写了是参数不对 |
| `cwd` | 字符串，可以不写 | 造的时候用；找回的不看 |
| `persona` | 字符串或 `null`，可以不写 | 造的时候用哪个人格（施工 P-1 上，`personas.md`）：桥照场所规则算好交来，核心不读场所规则；写 `null` 的明着无人格，不写的照默认人格，没设的无人格（施工 P-4 上：预设不再管默认人格）。找回的不看。明着写了没有的人格回 `unknown_persona`，什么都不造 |
| `preset` | 字符串，可以不写 | 造的时候用哪个预设（施工 P-2 上，`presets.md`）：同 `persona`，桥照场所规则算好交来；不写的照 `preset.default`。找回的不看。指着没有的回 `unknown_preset`、写错的回 `preset_invalid`，什么都不造 |
| `profile` | 布尔，不写是假 | 造的时候带不带你写的「关于你」（施工 P-9，`prompts.md`「关于你」）：桥照场所规则算好交来，主人本人的私聊这类才写 `true`；群聊不写。关起来的会话写了也不带。找回的不看 |
| `images` | 布尔，不写是 `true` | 这个场所显示得了图片吗（施工 X-25）：语音这类显示不了的写 `false`，清单写了 `needs = ["images"]` 的包在这个会话里整包当没开（工具不进工具面、回合开始不问、`system.append` 那一段不拼，也不列进「装了没开」那一行，`presets.md`「怎么走」）；记进 `session.created`，造的时候定、以后不变，子会话照父会话的。QQ 不写。找回的不看 |
| `voice_max_ms` | 正整数，可以不写 | 这个平台一段语音至多多少毫秒（施工 SD-1，say 交付方案「im」一节：QQ 暂定 60000，私聊、群都带；Telegram 没有时长上限不写）：记进 `session.created` 的 `voice_max_ms`，这个会话派给扩展的 `tool.call` 带最新的，`say` 合成长了的不交、回出错让她重说。写 `0` 的 `bad_params`（`data.field` 是 `voice_max_ms`）。找回的也看（施工 VM-2，2026-11-18：主人机器上的主群、私聊早就造好了，找回时不看就一直没有上限）：和记过的不一样（含造的时候没报的）内核记一条只写 `voice_max_ms` 的 `session.policy_changed`，`by` 是报的桥，命令编号是 `<这条请求>/voice`，之后派的调用照新的；一样的、没写的什么都不记，照记过的。记不成（日志只读、会话停了）照样回找到的会话，记一行 `WARN venue voice limit not recorded` |
| `sandbox` | 布尔，可以不写 | 这个会话的沙盒开关（施工 SEC-10，2026-12-03 项目主人定，`venues/sandbox.rs`）：`false` 是关掉，这个会话每一轮不管谁叫的、怎么叫的（群友、判官、看一眼、定时都算）都照会话的级别跑（`kernel/session.md`「这一轮谁叫的」），SEC-9 的 `Trust` 不再决定关不关；`true` 是开着，照这一轮谁叫的判。造的时候不写的开着，写 `false` 的记进 `session.created` 的 `sandbox`。找回的也看：和记过的不一样内核记一条只写 `sandbox` 的 `session.policy_changed`，`by` 是报的桥，命令编号是 `<这条请求>/sandbox`，当场生效（已经交给链的调用不追溯，下一次派工具起照新的）；一样的、没写的什么都不记，照记过的。来回都能换（不同于 `voice_max_ms` 的只设不去）。只看关起来的会话：主人本人的私聊本来就照级别跑，写了不理、什么都不记。只有接这个平台的桥写得了（和 `as.trusted` 同一道担保），别的连接写了回 `needs_approval`；不是布尔的 `bad_params`。记不成照样回找到的会话，记一行 `WARN venue sandbox not recorded`（日志写不进的会话也开不了轮）。已有的会话桥也能随时经 `session.configure` 的 `sandbox` 改（`protocol.md`），同一套规矩。平台声明了主人的，开关关着时人的头能当那个主人操作这个会话，列表跟着写 `operable`（「主人的头在场所会话里」，施工 VL-4）；造的时候写了 `false` 的，工具面有 `subagent`（`agents.md` 第一条第 5 条），后来才关掉的不补 |
| `titles` | 布尔，不写是 `true` | 这个会话自动起标题吗（施工 O-43）：机器人的会话这类不要标题的写 `false`，记进 `session.created`，这个会话从此不自动起标题（`kernel/session.md`「起标题」），人手改照旧改得了。找回的不看 |

回应：`{"session": <编号>, "created": <布尔>}`（桥要认陌生人照 `venue.binding`）。

1. 先定关不关：`private`、`peer` 在主人对应表里的是主人本人，不关，主人这边的连接（本机的头）也开得了；别的（群、陌生人的私聊）关进沙盒，只有平台桥开得了，别的连接回 `needs_approval`。关不关记进 `session.created` 的 `confined`，载入时照它关，不另存。
2. 照「场所加关不关」找：主会话里，`session.created` 的场所是它的、关不关一样的最新的那一个；删了的、导进来的只读存档不算（施工 DM-2：迁移把旧会话导成存档，编号比什么都新，原来找回到存档上，群里说话、打 `/new` 都被 `archived` 拒掉；现在找不到别的就另造，存档照旧在存档区可翻可搜）。对应表改了、关不关变了的，找不到就另造：旧的留着（2026-10-07 项目主人定）。两种都有的场所（例如对方后来才写进对应表，以前关着的那个还在；或者主人把没关起来的那个删了，只剩关着的），该不关的只找没关起来的、该关的只找关着的，从不拿另一种顶上；关着的那个不删、不挡新会话，人的头删不了它（`session_not_found`，删归桥），施工 VL-3 补测试守着。
3. 找不到就造：场所照写，没人能确认（`attended` 是假：要确认的一律拒绝，工具面没有 `ask_user`），工作目录照 `cwd`，没写的、太宽的是主人的默认工作区。2026-10-08 定的「多收可选的 `workspace`」就是这一格，不另加。本机的头的会话列表照旧不列场所会话。
4. 同一个命令编号再发：交回上一次的那一个（和 `session.create` 一样）。去重照命令编号，不分连接：桥照「平台、登录的账号、消息编号、平台给的时刻」拼编号，不和头的撞。

**主人对应表认本人**：只在不关沙盒的会话里认，这个号说的话（`as`）记成主人本人（带 `via`）；关着的会话（群、陌生人的私聊）里主人说的是外部身份带 `"owner": true`（`venues/speaker`）。

**平台包不过预设**（施工 IM-4）：接平台的包在自己平台的场所会话里整包开着，预设关不掉它（`presets.md`「接平台的包在自己平台的场所会话里」）。平台自己的开关（场所插件 `venue.plugins`、平台后台的功能开关）照旧管。

**平台专用的工具**（施工 IM-3，接入通讯平台设计 07 第 4.6 节第 1 样）：接平台的包登记的、名字以 `<平台>_` 开头（平台是它清单 `[connection] platform` 里的一个）的工具是那个平台专用的（`miyu_tool::Tool::platform`，登记时定）。场所会话造工具面时只给场所平台对得上的：`tg:` 的群里不给 `qq_*`；本机的会话都给（终端里替人发消息）。本机也给的（登记的 `venues` 带 `local`）别的平台的场所也给（施工 IM-7，2026-12-08 项目主人定：在 Discord 的频道里也查得了 QQ 的聊天），照会话种类的那道筛照旧（群里要 `group`、私聊要 `private`）；它们照预设开关，不沾「平台包不过预设」的光（`miyu_policy::PresetFile::keeps_elsewhere`）。只给群和私聊的（引用、@、戳一戳）照旧只给本平台。不带平台前缀的照旧都给。工具面造会话时定，场所不变，不用每轮重筛。

**`session.send` 的 `as`**：

```json
{"session": "…", "text": "在吗", "as": {"external": "qq:10001", "role": "member"}}
```

| 格 | 说明 |
|---|---|
| `external` | 平台身份，必写 |
| `role` | 桥报的这个人在场所里的身份：`manager`、`member`，不写的是 `member`。斜杠命令照它判谁能用（O-6） |
| `trusted` | 布尔，不写是假（施工 SEC-9，2026-12-03 项目主人定）：桥担保这个人可信，例如它的白名单成员（名单在桥那里，核心不知道）。记进外部身份的 `trusted`（写的时候就记下，以后名单改了不跟着变）；关起来的会话里，触发这一轮的全是可信的人（主人本人、带 `trusted` 的）直接叫她的，这一轮照会话的级别跑（`kernel/session.md`「这一轮谁叫的」）。群主、群管理员这类平台上的身份不算，桥不写。不是布尔的 `bad_params` |

- 主人不靠 `role` 认：照对应表认，记在外部身份的 `owner`、本人的 `via` 里。`role` 没有 `owner` 这一种，以后也不加：桥报的身份只能降权。
- `trusted` 和平台身份是同一个担保（施工 SEC-9）：能把 `as` 写进关起来的会话的只有接这个平台的桥（「谁能写 `as`」第 3 条和第 4 道，`protocol.md`「关着的场所会话只给桥」），它本来就担保这一句是谁说的（报成对应表里的号就是主人）。它只让关起来的会话里这一轮照级别跑，主人才有的那些（换工作区、记忆认主人、提供者的工具挡人的 `owner`）不给；没关起来的会话（主人本人的私聊）里对应表认出的本人照旧记成本人，不带它。

1. 只给场所会话：本机的会话写了 `as` 是参数不对。反过来，场所会话只收带 `as` 的：不带的回 `venue_session`（「这是通讯平台的场所会话，本机的头不能直接说话」）。主人定了群会话在终端里看不到、也不能打字（`18-通讯平台.md` 第十一节、Q16），只在列表里不列，拿着编号照样发话就是一条后门。桥发的每一句都带 `as`（主人的私聊也带，`external` 是主人的号），不挡桥。施工 Y-2 上起人的头连订阅都碰不到群会话（关在沙盒里的，见下面「不在本机的头上」）。
2. 记成谁（`message.user` 的 `by`）：
   - 不关的私聊、这个号在对应表里：本人，`{"kind":"person","via":"qq:10001"}`。
   - 别的：外部身份，`{"kind":"external","venue":<会话的场所>,"id":"qq:10001","role":"member"}`；这个号在对应表里的（群里的主人），另记 `"owner": true`：写的时候就记下，以后对应表改了，以前谁说的不跟着变（记忆照它认主人，`17-记忆.md` L16）。桥写了 `trusted` 的另记 `"trusted": true`（施工 SEC-9），同样写的时候记下。
3. 谁能写 `as`：本机连接都能（本人本来什么都能做，代表外部的人只会更低，施工 O-3）；核心拉起的扩展要声明 `act_for_external`，没声明的回 `needs_approval`（施工 X-30，`extensions.md`「谁能调」）。
4. 同一个命令编号再发只生效一次，核心重启以后照样（`04-核心协议.md` 第六节第 1 条）：桥照「平台、登录的账号、消息编号、平台给的时刻」拼编号（接入QQ 仓库的 `chat.md` 第七条第 1 条），断线重发、平台重发都靠它。

**场所的格**（施工 O-13 上，接入QQ 仓库的 `docs/blueprint/chat.md` 第七条第 2 条，2026-10-09 和通讯平台的会话又对过）：`session.send` 多一格可选的 `venue`，只跟着 `as` 来，原样记进 `message.user` 的 `venue`：

| 格 | 写法 | 是什么 |
|---|---|---|
| `msg` | 字，必写，1 到 128 个字符 | 平台的消息编号 |
| `reply_to` | 字，同上，可以不写 | 引用的那一条的平台编号 |
| `name` | 字，最多 64 个字符，可以不写 | 发的人此刻在这个场所里叫什么（群名片，没有的用昵称）；名字会变，每条各记各的 |
| `my_name` | 字，最多 64 个字符，可以不写 | 她此刻在这个场所里叫什么（群名片，空的用昵称；私聊也填昵称；施工 E-1 修三，2026-10-26 项目主人定由桥交、核心和记忆的会话定形状）；同 `name` 的规矩：去掉前后空白不空、没有控制字符，超长、写错 `bad_params`；名字会变，每条各记各的，原样记进 `message.user` 的 `venue`。记忆认她的时候和人格的名字一起算（`memory.md` 第六条第 6 款）；群里那一行、判官看的记录都不用它 |
| `place` | 字，最多 64 个字符，可以不写 | 这个场所此刻叫什么（群名；私聊不写，核心不查是群还是私聊；施工 E-4 上，2026-10-27 项目主人定「她看得到每条记忆在哪儿发生的」、核心和记忆的会话定形状）；同 `name` 的规矩：去掉前后空白不空、没有控制字符，超长、写错 `bad_params`；群名会变，每条各记各的，原样记进 `message.user` 的 `venue`。只给记忆：记下时存进 `ext.memory.saved` 的 `place`（`memory.md`「对外的样子」）；渲染她上下文的地方（群里那一行、群聊近况、判官看的记录）都不读它，请求一个字节都不因它变 |
| `mentions` | 平台身份的列表，可以不写 | @ 了谁；@ 了谁的名字桥写在正文里 |
| `mentions_me`、`mentions_all` | 布尔，不写是假 | @ 了她；@ 了全体成员（不算 @ 她） |
| `media` | 列表，可以不写 | 带的东西，每项 `{kind, id, name?, size?}`：`kind` 是 `image`、`file`、`voice`、`video`、`sticker`，`id` 平台的编号（懒下载，不进内容块），`name` 文件名、表情的字（最多 200 个字符），`size` 多少字节（非负整数，平台说了的才写；施工 O-33，群里的一行照它写大小，`kernel/request.md`「群里的一行」），`shown` 真假（可以不写，不写是假；施工 O-35，2026-10-11 核心审过）：这一样的原图已经当附件交进来了，O-35 起造的私聊会话写记号时跳过它、编号照旧连着数；它不算内容（全是交了原图的、正文空、没有附件的 `empty_message`）。假的不记，以前记的没有，字节不变。转发里的 `media` 不能写 `shown`（写了 `bad_params`）；`index` 正好反过来，只在转发里有（下面 `forwards`），写在这里的 `bad_params`；群里的一行这一步不看它（桥只给私聊填）。不收时长：平台的段里没有（2026-10-11 主会话、核心定，不为以后写） |
| `forwards` | 列表，可以不写 | 合并转发的内容（施工 O-34，2026-10-11 核心审形状时定）：照正文里转发的先后，每项 `{nodes, more?}`。`nodes` 至少 1 条，每条 `{name, text, media?, forwards?}`：`name` 转发里那个人当时的名字（同上面的 `name`：去掉前后空白不空，最多 64 个字符，没有控制字符），`text` 那一条的正文（可以是空的，长度没有上限，换行照收、渲染时转义），`media` 同上面的 `media`，每项另可以写 `index`（施工 O-61，2026-10-29 主会话和桥对过定）：正整数，桥照 `fetch_media` 的数法给的编号（同一条消息里接着它自己带的东西往下数，照展开的先后，套着的转发也算），写了的记号标 `#编号`、照它取，没写的只写记号；0、负数、不是整数的 `bad_params`；核心只照记的写、不自己数，不查重（重了是桥的事）；以前记的没有，字节不变。`fetch_media` 怎么取由桥定、说明在桥的包里，`forwards` 套在里面的转发（同样的形状）；`more` 桥没放进来的条数，只在大于 0 时写。转发最多可以套 8 层（`venue.forwards` 是第一层）。这个上限只用来保护栈：因为检查和渲染都是一层套一层递归进行的，如果转发套得太深，递归会用光栈；正常的转发不会达到 8 层。一个转发里的条数、整条消息合起来的条数、`name` 和 `text` 的字节数、一条 `text` 的字节数都没有另外的上限（施工 O-34 补，2026-11-19 项目主人定：合并转发不设置影响体验的上限，因为这里不是需要熔断保护的地方）。唯一的限制是连接上一行最多 1 MiB（`protocol.md`「帧」）：如果一条消息连同它的转发写成一行超过 1 MiB，核心按「帧」一节的规则拒绝。写了空列表的、`more` 写 0 的 `bad_params`（没有转发就不写这一格）。核心不拿正文里 `[forward]` 的个数对转发的条数（人也打得出这几个字）。转发不算内容：带转发的消息正文里要有占位（桥写 `[forward]`），只有转发、没有字也没带东西的照旧 `empty_message`（2026-10-11 核心审时定：O-34 以前造的私聊会话不写转发那几行，这样一条渲染出来是没有块的 user）。怎么渲染见 `kernel/request.md`「合并转发」 |
| `quoted` | 对象，可以不写 | 引用的那一条的内容（施工 QT-1，2026-11-14 im 要的）：桥在这一条引用了一条的时候取出来交（im 只要有引用就填；施工 QT-2 起不管她会话里有没有那一条都写出来，项目主人 2026-11-16 定），群聊、私聊都收，形状和 `forwards` 里的一条完全一样 `{name, text, media?, forwards?}`，查法同那一条（名字、正文、`media` 的 `index`、不能写 `shown`）；里面的转发从第一层数，最多 8 层；条数和字节数与 `forwards` 一样，没有另外的上限（施工 O-34 补）。要带着 `reply_to`，不带的 `bad_params`。原样记进 `message.user` 的 `venue`；没有的不写，以前记的没有，字节不变。渲染见 `kernel/request.md`「群里的一行」：只在这一条以前的日志里没有被引用的那一条时写 |
| `poke` | 布尔，只写 `true` | 戳一戳（施工 VP-1，2026-11-17 im I-248 要的、项目主人定写法）：QQ 的拍一拍改名「戳一戳」（双击她的头像），桥当成戳的人发来的一条空消息交进来，带它的 `text` 可以是空的（内核认它当内容，`session/send.rs`）；写 `false` 的 `bad_params`。她看到的那一句照造会话时冻下的 `core/venues/poke.txt`（`kernel/request.md`「群里的一行」）。别的规矩（限流、判官、并行支线、重发不判）照一条普通的话，桥照「冲她来」交 |
| `poke_text` | 字，最多 64 个字符，可以不写 | 戳一戳的后缀（施工 VP-1）：平台上那个人自己设的半句（QQ 的「的小脑袋」），不可信，渲染时转义接在那一句后面。只跟着 `poke` 来，单写的 `bad_params`；同 `name` 的规矩：去掉前后空白不空、没有控制字符，超长 `bad_params`（im 已经洗过、截到 64） |
| `ambient` | 布尔，不写是假 | 旁听：只记下，不开回合，回合进行中也不排进这一轮。会话的历史收成了槽时，旁听的一句不放回历史，也不推迟收起（施工 LW-36，`kernel/session.md`「闲下来收成槽」第 5 条） |
| `asleep` | 布尔，不写是假 | 睡着时收到的（桥照样带 `ambient`）；群聊近况不收它（O-13 下） |
| `backfill` | 布尔，不写是假 | 补拉回来的（施工 O-40，设计 18 第十一节）：桥断线时漏掉、重连以后从平台补回来的，只进聊天记录（`history` 搜得到）。要带着 `ambient`，不带的 `bad_params`；同睡着时收到的，群聊近况、判官看的记录都不收它 |
| `sent` | 时刻，可以不写 | 平台给的时刻（施工 O-40），写法同事件的 `at`（`2026-10-20T04:30:00.000Z`），不合的 `bad_params`。日志照记下的先后追加，序号不因它往前挪；`history` 显示、照时刻筛都照它 |
| `show_ids` | 布尔，不写是假 | 渲染这一条时写不写发的人的平台身份（施工 O-13 中）：桥照这时的场所规则每条带上，规则改了从下一条起照新的 |

写错的、不带 `as` 的：`bad_params`，什么都不记。

**判官看的群聊记录**（施工 O-24，接入QQ 仓库的 chat.md 第六条 `Ask.records`、`Ask.current`，形状 2026-10-09 和通讯平台的会话对过）：`venue.records {session, msg, count, grow?}`，回应 `{"records": "…", "current": "…", "count": N}`（`grow`、`count` 施工 O-44）。

1. `msg` 是要判的那一条，必须是这个会话里带 `venue` 的 `message.user`；`count` 1 到 100。写错的、`msg` 不对的 `bad_params`；没有这个会话的 `session_not_found`。
   - `grow`（施工 O-44，接入通讯平台 2026-10-21 要的）：可选，至少 1，`count + grow` 不过 100，不合的 `bad_params`。写了的，之前的记录起点照步长对齐：一共 n 条时从第 `max(0, (n − count) / grow × grow)` 条起（整除），条数在 `count` 到 `count + grow − 1` 之间。来了新消息起点不动，满一步才往前挪，判官的请求前缀一段时间不变，缓存命中得上。没写的照旧是最近的 `count` 条。回应的 `count` 是之前的记录实际有几条（`miyu_assemble::group::Window`）。
2. `current` 是那一条的一行；`records` 是它之前的群里的话，一行一条（每行以换行结尾，没有的是空的），照日志的先后，从新往旧取 `count` 条：场所的 `message.user`（旁听的、开过回合的都收，睡着时收到的、补拉回来的不收），`venue.delivered` 写成 `[you]` 行（判官看不到她的回复，主线的也收）；`msg` 以前记下的撤回照样标。
3. 写法和她看到的一行同一个函数（`miyu_assemble::group::records`），照会话快照里钉下的时区和字；快照里没有的（私聊）照核心这时的时区和出厂的字。合并转发那几行（施工 O-34）同样写在那一条下面：群会话照快照的 `core.forward`，O-34 以前造的没有就不写（和她看到的一样）；快照里没有群会话的字的照这时的。照会话日志读（同 `view.page`，不为判官载入会话），撤掉的、撤回的不算，压缩换出去的照样算；会话载入着的照记录窗答（施工 V-44，见本条末尾）。边读边记（施工 V-39 上）：日志照 `read_range` 从头一块块读，事件照先后交给留着一切的有效历史（`History::whole`，撤销、恢复、撤回照内核的规矩算，不另写一份），有效历史攒到两千来条、最近一次撤销以后已经开过新的一轮或压缩过的，前面谁都碰不到的那一截收下就放：要判的那一条以前的记录数一数、留最后 `count`（写了 `grow` 的 `count + grow − 1`）条，撤回、引用能指到的编号记下；只渲染要显示的那几行。谁都碰不到照「骨架」算：边读边记每一轮最早的一条、`turn.started` 的触发、人话的回合和命令编号、`turn.ended`，读到撤销、撤回时算它最早可能碰到第几条（撤的每一轮、触发、照触发认的上一轮、同一个命令一起发的；撤回列的那几条）。头一遍留最后 256 条，有一次碰得比留的还早的照记下的每一次的下界再读一遍；骨架认不得的（撤的那一轮日志里没有、触发是还没有的序号）、引用的那一条读回来对不上的，照以前整份读。头一遍照旧整份自检，再读、读回引用、整份读都只要头一遍读到的那一截（读的时候还在往后写的，后写的不要）。看到的字、`count`、报错和先后同以前。只解判官要的种类（施工 V-39 上补）：日志照 `read_range_only`（`store.md` 第 7 条）读，判官自己看正文的（`session.created`、`message.user`、`venue.delivered`、`venue.recalled`、回合的开头和结尾、撤销、恢复、撤回排着的话、压缩）和有效历史照种类认的全解，`message.assistant`、`model.called` 只解撤销看的几格，工具结果、注入的事实这些只认出外壳（序号、种类、回合、谁、命令编号），正文不解；行完整、序号连着、段名照旧自检。不要的种类的正文被外人改得不合写法、仍是合法 JSON 的，判官不再报 `session_broken`（2026-11-03 项目主人拍板接受），下次打开这个会话照样报出来；别的报错不变。记录窗（施工 V-44，2026-11-03 项目主人批：每个开着的群会话常驻约 1 MB 换判官 CPU）：会话载入着的（群聊桥一直订阅着场所会话），判官头一回问照上面的读法答，同一遍顺手收一份「记录窗」挂在会话上：读到的第一条、记录（第 2 条收的那几种）一共几条和最后 128 条、撤回（序号、编号、谁撤的，最多 2048 条）、引用能指到的编号的哈希 → 最后一条的序号（最近 3584 个）；读的时候又写进来的照日志补读那一截再挂上。之后会话每写进去一批（`session/actor.md` 第 5 条第 12 款）顺手更新。照窗答的条件：`msg` 在留着的最后 128 条里，要显示的几条都在窗里，引用的编号记着的那一条在 `msg` 以前（在窗里的直接用，不在的照序号读回那一条、再对一遍编号）、或者从没挤掉过编号（窗里没有就是日志里没有）；答出来的字、`count`、报错和照日志读的一样。追加的里有撤销、恢复、撤回排着的话（有效历史改了前面的）、序号接不上、撤回多过上限的，窗当场作废放掉，下一问照日志读、顺手重建；答不了的照日志读。没载入的会话照旧只读日志，不为判官载入。和只读日志的差别只在会话载入着、日志被外人改坏的时候：照窗答的不再读到坏行、不报 `session_broken`（下次打开这个会话照样报）。V-40 的群日常（600 条、四成问判官）判官一次 6.9 亿指令降到约 0.03 亿，整段核心 1700 亿降到约 40 亿（`internal/construction/V-44-判官记录窗.md`）。
4. 引用（施工 O-41，照旧版判官看的，2026-10-21 和通讯平台的会话对过）：`current` 那一条引用了别的，`reply-to: msg=编号` 后面空一格写引用的那条的发的人和内容，照日志里那一行的写法（名字、`id=`、身份同那一行；内容同一行正文的截法、转义，带的东西照记号；她发的写 `[you]`）：`reply-to: msg=8805 小林: @Miyu 在吗`。认 `msg` 以前日志里最后一条这个编号的，睡着时收到的、补拉回来的也认；日志里没有的照旧只写编号，不另加一句；带着引用的内容（`venue.quoted`，施工 QT-1）的一律在 `reply-to` 那一行下面缩进写出它，写法同她看到的一行（施工 QT-2，项目主人 2026-11-16 定：日志里有没有那一条都写）；日志里也找到了那一条的，编号后面照旧写它、下面也写（两样都写：编号后面那一段带着她自己发的 `[you]`）。`records` 里的行、她看到的一行编号后面照旧只写编号（前缀不变），带着引用的内容的同样写在下面。只看那一行自己带的，判官的三条路（有效历史、边读边记、记录窗）用不着另外记什么。群名核心不记，不写。
5. 判官带人格（2026-10-09 项目主人定，出厂开，能按场所关）：桥照订阅回应里的 `persona` 用 `persona.read {persona, prompt: "persona"}` 读现在文件里的那一份，开关是群聊内核的出厂参数 `judge.persona`（通讯平台的会话 O-23 补）；`venue.records` 不管人格，形状不变。

**照记下的几条开一轮**（施工 O-14 上，接入QQ 仓库的 chat.md 第七条第 3 条第 1 项，形状 2026-10-09 和通讯平台的会话对过）：`session.respond {session, to, facts, tail?, direct?}`，回应 `{"events": [...]}`（`turn.started` 和事实的序号，同 `session.send`）。

1. `to`：序号的列表，最多 64 条，核心照序号排好、去重；`facts`：可以不写，每块 `{kind, text}`，`kind` 照事实类别的写法，`text` 最多 4 KiB，原样记成 `context.injected`，排在触发前面。写错的 `bad_params`，什么都不记。
   `to` 可以不写或是空的（施工 O-64，通讯平台到点看一眼私聊要的：私聊里没有旁听记下、没回的消息，`session.send` 又得假扮人说话），这时 `facts` 至少一块，两样都空的 `bad_params`。闲着的先记下事实（不带回合编号），由最后一块开一轮，同后台命令的回报开的回合：`turn.started` 的 `trigger` 是它、没有 `triggers`，渲染在内核的事实后面，群会话里也不带近况；正在跑一轮的照第 3 条并进去，`turn.joined` 的 `triggers` 是空的。私聊、群、本机的会话都收；扩展这样调要 `act_for_external`，同 `session.note`（施工 R3S-3，2026-11-02 项目主人定）。
2. 记成谁同下面的 `events.append`。同一个命令编号再发只算一次，回应和头一次一样。
3. 正在跑一轮的并进这一轮（施工 O-14 下）：事实和一条 `turn.joined {triggers}`（带回合编号）当场记下，下一步就听到，这一轮没再请求就结束的接着开一轮，打断时不退回、不接着开。`to` 里有不是这个会话里旁听的 `message.user` 的 `not_ambient`，有已经当过触发的 `already_answered`，`data.messages` 是不合的那几条。
4. 开的那一轮 `turn.started` 带 `triggers`，那几条在回合开始的地方渲染（群会话里一行一条），以后的群聊近况不再收它们。
5. `direct`：布尔，不写是假（施工 SEC-9）。桥担保 `to` 那几条都是直接叫她的（例如终端管理员、白名单成员 @ 她、叫她的名字，判官不过问的那一路）；判官判出来要回的、看一眼捎上的、概率开的不写。关起来的会话里，`to` 全是可信的人（主人本人、`as` 带 `trusted` 的）、又写了 `direct` 的，这一轮（并进去的，这几条）照会话的级别跑；别的照旧关着，并进正在跑的一轮的，这一轮从这一刻起照关着判（`kernel/session.md`「这一轮谁叫的」）。没有 `to` 的写了也不算。不进日志；不是布尔的 `bad_params`。

**记几块事实**（施工 O-14 补，2026-10-09 和通讯平台的会话对过，它的退信要的：她的话发不出去，下一步知道）：`session.note {session, facts}`，回应 `{"events": [...]}`（事实的序号）。

1. `facts` 1 到 16 块，写法同上面的 `facts`，原样记成 `context.injected`。写错的 `bad_params`，什么都不记。记成谁同下面的 `events.append`；同一个命令编号再发只算一次。哪个会话都收。
2. 不开回合、不打断、不叫醒。正在跑一轮的带这一轮的回合编号，下一次请求就看到，撤销这一轮跟着撤；这一轮没再请求就结束的，下一轮开头看到。空闲的不带回合编号，下一轮开头看到，排在那一轮的触发前面。
3. 不并进 `events.append`：那条路记的一律不带回合编号，在一轮里来的退信该跟着这一轮。

**桥记的事件**（施工 O-13 上，接入QQ 仓库的 chat.md 第七条第 3 条第 2 项）：`events.append {session, kind, body}`，回应 `{"seq": n}`。记成不带回合编号的事件，任何时候都收，不开回合、不打断；会话的历史收成了槽时，这一条不放回历史，也不推迟收起（施工 LW-36，`kernel/session.md`「闲下来收成槽」第 5 条）；记成谁：核心拉起的扩展是那个包（模块），本机的头是主人。

1. `ext.<包>.<名字>`：`<名字>` 一段或几段、点隔开，每段小写字母开头，只有小写字母、数字、`_`、`-`；整个种类最多 128 个字符；`body` 是 JSON 对象，序列化以后最多 16 KiB。核心拉起的扩展的连接，`<包>` 必须是它自己的前缀（施工 PN-1，设计 48 第二节：清单的 `prefix`，没写的是包编号）；本机的头都收。哪个会话都收。不渲染，撤销、压缩都不动它。
2. `venue.recalled`：`{msg, by}`，被撤的平台编号、谁撤的平台身份。
3. `venue.delivered`：`{line, turn, to, msg, text, images?}`，哪条线的会话编号、哪一轮的回合编号、回的人（平台身份的列表）、平台编号、正文、图的内容哈希。
4. 第 2、3 条只收场所会话的；格多了、少了、写法不对的，和第 1 条不合的，都 `bad_params`，什么都不记。O-13 下照它们渲染撤回的标记和 `[you]` 行。

**场所插件**（施工 O-60，2026-10-24 项目主人定、核心主会话转来：禁言、踢人这类管理工具只在群主开了的群里给）：`provide` 的工具可以写 `plugin: <名字>`（`extensions.md`「`provide`」），名字写法同包的编号。

1. 场所会话（场所不是 `local` 的）里，写了 `plugin` 的工具只有那个场所开着这个插件才进工具面；没说过的场所一件都不给，核心、桥重启以后也是。本机会话不看这个标记。同一个包里没写 `plugin` 的照旧。
2. 桥说哪些开着：`venue.plugins {"venue": <场所>, "on": [<名字>, …]}`，回应 `{}`。整份替换，空的（或不写 `on`）是全不给。只在核心的内存里记，不落盘：桥连上以后对每个场所发一次。
3. 下一个回合开始照它重筛工具面，开、关都破一次前缀缓存。快照的 `plugin_tools` 记下给了的那几件（`policy.md`）。
4. 这一轮里刚关掉的，模型再调回「暂时不可用」（`unavailable`），工具不跑；下一轮工具面上已经没有它，再调是内核的「不在工具面上」。
5. 只给平台桥，别的回 `needs_approval`（施工 SU-4 中）。场所编号的平台前缀要在这个包清单 `[connection] platform` 里（施工 IM-3 起能写几个），别的平台的、清单没写平台的回 `bad_params`（`field` 是 `venue`）；名字写法不对的 `bad_params`（`field` 是 `on`）；场所编号写错的、多写格的 `bad_params`。

**斜杠命令**（施工 O-6，`protocol.md` 的 `command.run`）：桥把人打的原文连同 `as` 交过来，核心认、判谁能用、执行，回执那一句也由核心照语言写好，桥原样发出去。

1. 头一批两个：`/clear`（别名 `/reset`）清空她看到的上下文；`/stop` 全停：打断这一轮，排着的话留在聊天记录里、不回、不撤回，再停掉她派出去的后台命令和子代理。终端、网页、通讯平台同一套名字。施工 9-7 下加 `/workspace <路径>`：换会话在哪个目录干活（`protocol.md` 的 `command.run` 第 5 条）。
2. 谁能用：私聊里对应表认出的本人、群里对应表里有的外部身份（带 `owner` 的）、`role` 是 `manager` 的；别人 `command_not_allowed`。本机的会话本来就是本人。`/workspace` 动的是沙盒能写的地方，只有本人（私聊里认出的、群里带 `owner` 的）能用，管理的人 `owner_only`。
3. 执行了的记一条 `command.ran`（原文、正名），聊天记录看得到谁在什么时候清过、停过；被拒的什么都不记。命令编号照 `session.send` 的拼法，同一个只生效一次。

**不在本机的头上**：她的 `sessions` 工具、`history` 读别的会话，跳过场所不是本机的会话（场所是 `local` 的才算本机的）。`session.list`、`subscribe` 的 `sessions`、推送 `sessions.changed` 也跳过，软件包声明了的平台上的除外（下面「会话列表里的场所会话」）。施工 Y-2 上起（2026-10-23 项目主人定：场所会话只读、不从头上交互，看、删放在平台自己的后台）拿编号也碰不到：带 `session` 的方法办之前统一查碰不碰得到（`protocol.md`「关着的场所会话只给桥」），关在沙盒里的场所会话（群、陌生人的私聊），人的头发话、重做、换配置、删都回 `session_not_found`，只有接这个平台的桥碰得到；施工 VW-1 起（2026-11-12 项目主人定「查看会话只看不发」）人的头只读地看得到：订阅（连补发）、读页、问话跳转、取图这些只读的方法放行（表在 `sessions/peek.rs`，默认拒，`protocol.md`「关着的场所会话只给桥」）；主人本人的私聊不关，头和桥都碰得到（`connection/checks.rs`）。删场所会话归桥（`session.delete` 对扩展要 `sessions.drive`），平台的后台照它给主人删。

**会话列表里的场所会话**（施工 VL-1，2026-12-11 项目主人定，照 `18-通讯平台.md` Q16 的重开）：软件包在清单里写 `[connection] sessions = { en, zh, ja }`（分语言的组名，`packages.md`「格式」），它的平台上的场所会话列进本机的会话列表。

1. 列哪些：场所编号的平台前缀，是装着的（`system_packages`，关了的也算）、清单写了 `sessions` 的包的一个平台。几个包声明同一个平台的照包编号排在前的那个。子会话、分叉出来的支线照本机会话一样列（带 `parent`）；`oneshot`、`dream` 照旧挑。
2. 那一项多 `listed_by: "<包编号>"`：头照它分组，组名取 `package.list` 的 `connection.sessions`。本机的会话不写这一格，字节不变。
3. `session.list`、订阅 `sessions` 的回应、`sessions.changed` 同一份挑法（`list/shown.rs`），列的时候现算，以前造的会话不用迁。
4. 照旧只读：人的头订阅、读页这些只读的方法放行（VW-1），发话照旧 `venue_session`，关着的照旧 `session_not_found`。她的 `sessions` 工具、`history` 照旧不列。下面「主人的头在场所会话里」那一种例外。
5. 没有过对话的不列（施工 VL-3，2026-12-14 项目主人定：对应表后来加了主人的号，以前关着的那个空会话挂在列表里，人的头只能看、删不了）：只有造会话那一条和核心自己记的事实的场所会话，不进 `session.list`、订阅的回应、`sessions.changed`。判法只看索引那一行已经算好的几格（`list/shown.rs` 的 `Shown::heard`）：人说过话（`last_spoken`）、有第一句话（`preview`）、调过模型（`tokens`）三样都没有的不列。这一道看照日志算的格，要在这一行补到日志末尾以后再挑（`list.rs` 的 `scan_kept`）。来了第一句，会话报「变了」，那一次推送就把整项推出来。本机的会话不管说没说过都列。没关起来的也一样：桥刚造好、还没人说话的主人本人的会话先不列。

**主人的头在场所会话里**（施工 VL-1 补，2026-12-11 项目主人定：语音会话不能 `/clear` 很怪；施工 VL-4，2026-12-17 项目主人定：直播间这类关着的会话关掉沙盒以后照主人自己的会话用）：声明列进来的那个包，在这个平台上还声明了 `[connection] owner` 的（语音助手、直播间这类），它的两种场所会话里，人的头（没有包的连接）当成那个主人在这个平台上做的（`venues/operable.rs` 的 `operator`）：没关起来的（主人本人的那一个）；关着、沙盒开关这一刻关着的（造的时候写了 `sandbox: false`，或者后来关掉、没再开回来）。

1. `session.send` 不带 `as`：照 `as` 是那个主人记（`venues.rs` 的 `as_owner` → `speaker`：没关起来的是本人，带 `via`；关着的是外部身份带 `owner`、`role` 是 `member`、不带 `trusted`，同桥报那个主人），不再 `venue_session`。群会话里这一句没有平台消息（没有 `venue`），请求里写成没有编号的一行 `[时:分] <平台身份> (owner): 内容`，她分得出是主人说的（施工 VL-5，`kernel/request.md`「群里的一行」）。`!` 开头的照旧 `shell_not_allowed`，`cwd` 照旧只给本机会话，前缀要变了不问（同场所会话）。
2. `command.run`（内置命令、模板、MCP 提示词，`commands.rs` 的 `speaker`）、`command.catalog` 带这个会话：照那个主人认，本机会话能用的都能用（关着的会话里只给本人的那几条照旧不给）。
3. 改名、置顶、删、导出、换配置、打断、重做撤销这些会话表上的操作：主人本人的场所会话原来就碰得到（不关的会话，`connection/checks.rs`）；关着、开关关着的，第 4 道照同一个判法放行（`sessions/confined.rs` 的 `reachable`，读写都放，`schedule.add` 的 `target.session` 跟着放），和主人本人的那一个一样。沙盒开关照旧只有接这个平台的桥写得了，人的头写 `sandbox` 回 `needs_approval`。删了以后，桥下次 `venue.session` 找这个场所找不到（挪进了回收处），另造一个新的。
4. 列表那一项多 `operable: true`（`list/shown.rs` 的 `operable`：有声明的主人，会话没关起来或者开关这一刻关着，又没封存），头照它放开输入框；只读的不写，封存了的不写（施工 VL-5：桥照 `session.fork` 的 `seal_after` 分出来的支线跑完就封存，之后什么都发不进，照索引那一行的 `sealed`；封存那一条和那一轮的 `turn.ended` 同一批，跟着一轮结束推的那一条 `sessions.changed` 就不带 `operable` 了）。关没关着、开关关没关照会话列表索引那一行（`confined`、`unsandboxed`，`store/index.md`），没载入的会话也不用整份读日志；第 4 道和 `as_owner` 照 `list::one` 补到日志末尾的那一行读，只在关着、平台声明了主人时读。桥换开关时会话报「变了」，推一条 `sessions.changed`，`operable` 跟着变。
5. 开关开回来，关着的那一个照旧只读：人的头说话、说命令、删这些写的方法都 `session_not_found`（第 4 道挡），只读的照 VW-1 看。只有一种例外：第 4 道放过去以后、`as_owner` 判以前的那一刻开关刚好开回来，这一句回 `venue_session`。
6. 扩展（有包的连接）不带 `as` 的照旧 `venue_session`：桥要代表人说话照旧带 `as`；扩展碰不碰得到照旧（`reaches` 不变）。没声明 `owner` 的平台（QQ 这类）关了开关也照旧只读。语音助手订阅着这个会话，人从头上说的、她答的照样念出来（项目主人知道并接受）。

### 起草时定的

- 对应表按编号的表，不是表的列表：配置系统改得少（2026-10-07 项目主人定）。
- 关不关变了另造：旧会话里的话是在外部的信任下说的，整个转给不关的会话，等于让它继承主人的权限。
- 核心不解析场所编号：是不是私聊、对方是谁，桥照实报；核心只在私聊时拿对方查对应表，群不查。`kind` 所以由桥报。
- 场所会话不收不带 `as` 的话：回专门的原因码 `venue_session`，不混在参数不对里，头看得出是哪一种拒绝（2026-10-07 通讯平台的会话提、主会话定）。
- `role` 记进 `by`：由桥担保，和平台身份同一个担保。
- 斜杠命令单开一个方法 `command.run`，不混在 `session.send` 里：头不用自己认命令，认不出的核心回 `unknown_command`，桥照原话回人（2026-10-07 项目主人定单开一步）。清空的命令叫 `/clear`、别名 `/reset`；`/stop` 是全停，排着的留在历史里不回（同一天项目主人定）。
- 群、陌生人私聊的会话关进沙盒（照对应表认对方是不是主人）：主人在群里说的是外部身份带 `owner`，不是本人。桥照包认（核心拉起的、清单写了平台的），没批 `act_for_external` 的 `needs_approval`；桥认陌生人照 `venue.binding`。
- 关进沙盒的会话里，主人本人、桥担保可信的人直接叫她的那一轮照会话的级别跑（施工 SEC-9，2026-12-03 项目主人定：主人在群里叫她跑命令也被挡，不合理）。可信的名单在桥那里，经 `as.trusted` 每一句报，不另开一张核心的表（项目主人定白名单是 im 的名单）；看一眼、判官、概率开的、定时的这类没有人直接叫的照旧关着，经 `session.respond` 的 `direct` 分（核心分不出哪一轮是判官开的）。会话的 `confined` 照旧是「这个会话默认关着」，不换。
- 两样都声明了的平台，人的头当主人操作（施工 VL-1 补，2026-12-11 项目主人定）：只读的语音会话连 `/clear` 都不能用。只放给有声明的主人、没关起来的会话：群这类有外人的照旧只读；照旧经 `speaker` 记成主人，同桥报主人一样，不另造一种身份。
- 关着的会话，沙盒开关关着时也放给人的头（施工 VL-4，2026-12-17 项目主人定）：开关关掉就是主人认了这个会话照会话的级别跑，主人要能直接上去处理问题。说的话照桥报那个主人的样子记（外部身份带 `owner`），不当本人：会话照旧关着，记忆照旧是场所听众。跟着开关这一刻的，开回来照旧只读。
- 群会话里人的头替主人说的那一句写成没有编号的一行（施工 VL-5，2026-12-17 主会话定）：只认带 `owner` 的外部身份、不带 `command` 的，旧日志里别的没有 `venue` 的话（定时、子代理、模板展开的这些）一个字节不变；不另造身份、不补一个假的平台编号。
- 场所会话列不列进会话列表由包在清单里声明，主人也由清单声明（施工 VL-1，2026-12-11 项目主人定）：核心不认识语音助手，换别的只在本机用的平台（比如别的语音、桌面助手）不用改核心。只列、不放开交互：混在终端里打字会乱的理由照旧成立（Q16）。
- 场所会话的沙盒开关（施工 SEC-10，2026-12-03 项目主人定）：每个会话一个、默认开，im 在会话卡片上给主人改。关掉的会话不管谁叫的都照级别跑，`Trust` 照旧算、照旧记，只是不再决定关不关。只有接这个平台的桥写，和 `as.trusted` 同一道担保。`venue.session`、`session.configure` 都收（im 只在桥起来后第一次来消息时调一次 `venue.session`，改卡片走 `session.configure` 才当场生效）。和语音上限不同，这一格来回都能换。没关起来的会话（主人本人的私聊）写了不理而不是拒：它本来就照级别跑，桥不用分开处理。分叉出来的支线照分叉点那一刻的；造的时候关掉了沙盒的会话派得了子代理（施工 VL-4，`agents.md` 第一条第 5 条），子会话照派出去那一刻的。
