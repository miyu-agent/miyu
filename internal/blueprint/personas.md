## 人格（核心那一半）

### 是什么

人格管「她是谁」：人设、示范对话、角色扮演提示，以后还有声音、记忆的默认范围、能查的知识库（`16-人格与预设.md`）。一个人格是一个目录，三层叠起来：出厂的、装着的软件包带的（施工 P-11 上，设计 `31-软件包.md` 第十节）、你的（数据根的 `root/personas/`，协议里写 `home`）。造会话时照这一刻的文件拼进策略快照，之后钉在会话上（Y5）。

- 出厂一个人格都不带（施工 PE-9，2026-12-01 项目主人定，16 Y11 再改定）：原来出厂包 `base-persona-engineer` 带的软件工程师 `software-engineer` 撤了，出厂包里没有带人格的包。`persona.default` 出厂不设，新会话、子代理没选人格的是无人格，不加兜底。Miyu 是项目主人自己的人格，放在他的数据根里，不进仓库（Y10）。
- 核心不读场所规则：场所会话用哪个人格，由通讯平台的桥照场所规则算好，经 `venue.session` 交来（`18-通讯平台.md` Q1、第四节）。

状态：图纸，施工 P-1（上）做了（2026-10-07 主会话；方向照人格与预设走查，项目主人同一天定；场所会话的人格由桥交来和通讯平台的会话对过）。空人格、会话带上人格施工 P-1（下）做了（2026-10-07）。角色扮演提示和风格锁施工 P-1（补）做了（2026-10-07；方向是 J10 和项目主人 2026-10-07 定的「风格锁只给有角色扮演提示的人格」，技术细节主会话定）。改了文件下一个回合换上施工 P-1（再补）做了（2026-10-07，K3、走查 B8）；预设随 P-2；新建、改、删随 P-3（`base` 施工 P-3 上做了、P-3 补撤了：2026-10-08 项目主人看了界面定的，不要以谁为底）。

### 在哪

| 文件 | 管什么 |
|---|---|
| `crates/miyu-policy/src/persona.rs` | 两份字怎么读：`persona.toml` 的名字、说明、记忆的默认范围（R-3 下），`prompts/examples.md` 的示范对话；写错的写明哪个文件第几行（纯逻辑） |
| `crates/miyu-policy/src/compose.rs`、`snapshot.rs` | 人设进 system 第一块，示范对话进快照的 `demos`，组装时排在 system 后面、历史前面；角色扮演提示拼成快照的 `reminder`，有它的 system 最后带风格锁（施工 P-1 补） |
| `crates/miyu-store/src/personas.rs` | 三层在哪、怎么叠、列出编号、包里被盖住的（施工 P-11 上） |
| `crates/miyu-endpoint/src/personas.rs` | 造会话时照默认找人格、`persona.list`、`persona.get` |
| `crates/miyu-endpoint/src/personas/delete.rs`（施工 PE-1 从 `write.rs` 挪出来） | `persona.delete`：删你那一层；你那一层没有的 `nothing_to_delete`（施工 PE-9 撤掉了连包卸掉） |
| `crates/miyu-endpoint/src/personas/glance.rs`（施工 V-16） | 图的版本、头像的候选主色记在 `var/cache/personas/pictures.json`：照位置、大小、修改时刻认，对得上的不读图，换了图重算；坏了、删了照空的算 |
| `crates/miyu-endpoint/src/settings.rs` | 配置项 `persona.default`（`config.md`） |

### 对外的样子

**目录**：

```text
<资源目录>/personas/<编号>/      出厂的，只读
<包文件夹>/personas/<编号>/       装着的软件包带的，只读（施工 P-11 上）
personas/<编号>/                 你的（数据根下）
├── persona.toml                 名字、说明、记忆的默认范围
└── prompts/
    ├── persona.md               人设
    ├── examples.md              示范对话
    └── reminders.md             角色扮演提示（施工 P-1 补）
```

1. 编号就是目录名：小写字母开头，小写字母、数字、`-`、`_`，最多 64 个（和配置里的名字一个写法）；不能是 Windows 的设备名（`con`、`prn`、`aux`、`nul`、`com1`～`com9`、`lpt1`～`lpt9`，`miyu_fs::windows_reserved`，施工 WN-1）：Windows 上建不出来，编号要能跨机器用，三个系统一律拦。
2. 同名的后面的叠在前面的上面：`persona.toml` 逐项盖（同一格里逐种语言盖），`prompts/` 里的文件同名替换、没写的沿用。只有一个空目录也算有这一层。
3. 每样都可以没有：测试用的样本（软件工程师，`internal/designs/samples/personas/engineer/`）只有 `persona.toml` 的名字和 `prompts/persona.md`。
4. `prompts/reminders.md`（施工 P-1 补）：整份是一条提示，照原样（例如旧版 Miyu 的 `miyu.hint.md`）；去掉末尾空白是空的，算没有。有它的人格每 3 轮在触发的那句后面多一块提示，system 最后多一句风格锁（`26-提示词.md` J10、第四节第 7 块）。
5. 资源目录里没有 `personas/`（施工 P-4 下，2026-10-08 项目主人：「软件默认不自带任何人格，人格允许为空」，`16-人格与预设.md` Y11 改了）：原来出厂的软件工程师 `engineer`、空人格 `none` 撤掉了。施工 PE-1（2026-10-31）起出厂包 `base-persona-engineer` 带过一个软件工程师 `software-engineer`，施工 PE-9（2026-12-01 项目主人定，Y11 再改）撤了：出厂又一个人格都不带，引导照常带人建自己的人格，`persona.default` 出厂不设。软件工程师挪成测试用的样本 `internal/designs/samples/personas/engineer/`：要人格的测试把它装进临时数据根的 `root/personas/`（`miyu_session::testkit::install_sample_persona`），照旧用编号 `engineer`。以前造的、钉着 `engineer`、`none` 的会话照快照里冻结的接着用（「怎么走」第 6 条）。

**`persona.toml`**：

```toml
[persona]
name = "美羽"
summary = "My own persona."
subagent = true

[knowledge]
bases = ["notes"]
```

几张表，都可以不写（`[appearance]` 见下面「主题色、背景图」）：

- `[persona]` 里的 `subagent`（施工 P-10 补，2026-10-17 项目主人定）：派子代理时能不能挑它，`true`、`false`，不写是不能（同池的 `subagent`）；上一层写了的盖下面的，写错报 `bad_subagent`。界面上叫「子代理可选」。
- `[persona]` 里只有 `name`、`summary`、`subagent`（P-3 上那几个小时里写进去的 `base` 不再另外认，同别的不认识的键，施工 AUD-3，2026-11-13 项目主人定：还没发版，旧兼容的都去掉）：各是一句字（施工 P-3 补，2026-10-08 项目主人定：名字只存一份、不分语言）。名字去掉前后空白不能是空的；说明可以是空的字，就是没有说明，盖住下面那一层的（施工 P-3 再补，2026-10-08 项目主人：「为什么说明不让为空？」），`*.get`、`*.list` 给 `null`，要回到下面那一层的照 `unset`。以前写成语言到一句话的表（`zh`、`en`、`ja`）的照样认，照连接的语言挑；出厂的几个照旧这么写，界面照连接的语言显示。上一层写了的整格换掉。界面上 `summary` 叫「简单描述」（2026-10-17 项目主人定，不另加字段），详细的写进人设 `prompts/persona.md`（界面上叫「具体人格提示词」）；派子代理挑人格时名字和它一起给模型看（施工 P-10，`tools/subagent.md`）。
- 没有 `[memory]` 了：施工 R-3 下加的 `[memory] scope`（记忆的默认范围）施工 FH-1 去掉（设计 55 第六节第 3 条），记忆一律跟着人格、开会话时能关；写了的照不认识的表报 `unknown table [memory]`，不做旧版兼容。
- `[knowledge]` 里只有 `bases`（施工 K-1 下，`knowledge.md`「怎么走」第六条，19 N11）：用这个人格的会话只查得到列着的、在的那几个知识库，一列知识库的编号（写法同人格的编号）；写了空的列表一个都查不到。不写是查全部。上一层写了的整格换掉。写错的报 `bad_knowledge_bases`（不是一列、编号不合写法）。

别的表、别的键、别的值报错，写明第几行：`unknown table [<表>]`、`unknown key <表>.<键>`、`knowledge must be a table`、`persona.name must be text`。声音、知识库随它们的软件包，到时候再加。

**`prompts/examples.md`**（照旧版 `miyu-dialogs.md` 的写法）：

```text
user: 在吗
assistant: 在

user: 192 乘以 45 呢？
assistant: 8640
```

- `user:` 或 `assistant:` 开头起一条，不分大小写；后面不带开头的行接在这一条后面，空行不算。
- 要从人说的开始、一问一答交替、她答的结束；每一句去掉前后空白，不能是空的。
- 进请求：每轮一条 user、一条 assistant，各一块文字，排在 system 后面、历史前面，算进 `stable`（`kernel/request.md`）。不落日志、不被压缩。

**配置**：`persona.default`，名字，出厂不设（施工 P-4 上：原来是 `engineer`），写在配置里，以后开的会话照它（`config.md`）；指着没有的人格当没设。

**协议**（`protocol.md`）：

- `session.create` 的 `persona` 不写的照默认找；`venue.session` 多一格 `persona`，只在造会话时用。
- `persona.list`、`persona.get`；原因码 `persona_invalid`。

### 怎么走

1. **新会话用哪个人格**（施工 P-4 上，2026-10-08 项目主人：「人格允许为空」「只去掉预设的默认人格」）：开会话时指定的（`session.create` 的 `persona`；场所会话是桥交来的 `venue.session` 的 `persona`），写 `null` 的明着无人格；不写的照这一刻的 `persona.default`；都没有的是无人格。预设不再参与。明着写了没有的人格照旧拒绝 `unknown_persona`；`persona.default` 指着没有的当没设，造无人格的会话，记一行 `WARN default persona not found`（配置是以前写的，人格可能后来删了）。同一个命令编号再来，照上一次造的那个，不再找。
   - **无人格的会话**：快照不写 `persona`、没有人格的指纹，system 里只有核心自己的那段，没有示范对话、角色扮演提示、风格锁；`session.created` 不写 `persona`，会话列表、`subscribe` 的回应没有这一格；记忆照样有（施工 P-12，2026-10-17 项目主人定，改掉 P-4 上的「无人格记忆不生效」）：范围照人格的会话一样定，跟着人格的落在无人格自己那一间（`memory.md`「范围」），无人格的会话共用它；无人格不是人格，`persona.list` 里没有它，也没有可改的文件；知识库不跟人格走，照样能查（知识库那条线做）。回合开始只看预设改了没有。
   - 第一个人格由头的第一次引导（OOBE）带人建，走 `persona.set` 不写编号新建（2026-10-08 项目主人：「在 oobe 的时候引导别人创建人格」）。
2. **找**：在三层里照编号找、叠好。编号不合写法：`bad_params`；哪一层都没有：`unknown_persona`，指着没有的默认人格也一样，不悄悄换成别的；文件写错：`persona_invalid`，`data.problem` 写明哪一层、哪个文件第几行（例如 `home prompts/examples.md:2: user and assistant must take turns`）；读不了：内部出错，记一行运行日志。找好了才造会话，什么都没找成的什么都不造。
3. **拼快照**：人设原样进 system 第一块，后面接场所说明、核心的几行（`26-提示词.md` 第四节）；示范对话进快照的 `demos`。没有示范对话的快照里不写这一格，以前造的会话、软件工程师的快照字节和以前一样。角色扮演提示拼成快照的 `reminder`（包装的开头、原文、收尾，`policy.md`「拼」第 4 条），有它的 system 最后空一行接上风格锁；内核回合开始时第 1、4、7……轮注入它，组装排在触发的那句后面（`kernel/request.md`「事实」，施工 P-1 补）。没有它的快照不写这一格，system 一字不变。会话的预设没开 `roleplay` 的（开发预设就没开，施工 P-2 中，`presets.md`），角色扮演提示不进快照，也就没有风格锁；人格的指纹照旧算原来的字。
4. **子会话**照她派的时候挑的人格一样找、叠；没挑的无人格（施工 P-4 上，原来是软件工程师）。
5. **记忆**（和记忆的会话对过，`17-记忆.md` L16）：只有一份，人格那一间照人格分，用哪一层的人格都一样。群里的她和终端里的她因此用同一份记忆，隐私靠每一条的听众过滤。
6. **钉在会话上**：`session.created` 记下人格的编号（施工 P-1 下），会话列表、`subscribe` 的回应照它写 `persona`，头显示用的是谁；拼好的快照存成 blob，载入照快照，不再读人格目录。文件改了，以后造的会话用新的；已经开着的会话下一个回合换上（施工 P-1 再补，K3，`kernel/session.md`「换策略快照」）：每个回合开始，执行器照人格的编号把几层重新找一遍，人设、示范对话、角色扮演提示的指纹和快照里的不一样，就照新的重拼、换上，日志里一条内核记的带 `policy` 的 `session.policy_changed`，前缀在这一轮断一次。名字、说明不进快照，记忆的范围钉在会话上，都不跟着换。人格写错了的照旧用原来的，记一行运行日志；人格的文件没了的（以前钉着出厂人格、后来撤掉了的）照快照里的接着用，不报（施工 P-4 上）；P-1 再补以前造的快照没有指纹、程序升级过核心的字的会话，也照旧（新开的会话照新的）。
   - **人中途换人格**（施工 P-13，设计 16 Y5；自动压缩条件施工 AC-1）：`session.configure` 的 `persona`，全局和会话都允许自动压缩且有内容可压时，先压缩一轮；否则跳过压缩。下一个回合照新人格重拼快照；会话列表、`subscribe` 的回应照换成的写。记忆、知识库照新人格（`memory.md`「换了人格」），细节见 `protocol.md` 的 `session.configure` 第 7 条。
7. **`persona.list`**：几层里所有的编号（目录名不合写法的、不是目录的不算），照编号排，一个一个找；名字、说明照这个连接的语言挑，这种语言没写的照 `en`、`zh`、`ja` 的先后，都没写的是 `null`；写错了的只带 `problem`（照这个连接的语言说）和知道第几行的 `line`（施工 P-3 再补）。
8. **`persona.get {persona}`**：叠好的 `persona.toml` 各种语言原样给，人设、示范对话、角色扮演提示来自哪一层（没有的是 `null`，角色扮演提示施工 P-1 补），示范对话几轮。提示词原文不经协议交出去。
9. **`miyu check`**（施工 8-30，`cli/check.md`）：每一层里每个人格的 `persona.toml`、`prompts/examples.md` 各查各的，上面一层盖住了照样报；给人看的那一句照 `persona-problems/<code>`，照连接的语言。

### 改（施工 P-3 下、P-3 补）

- `persona.set`、`persona.read`、`persona.delete`（`protocol.md`）：只写你那一层的人格目录。不写编号的是新建，编号由核心起 `persona-<n>`（2026-10-08 项目主人定：新建不填编号），一次带上名字、人设、示范对话、角色扮演提示；改出厂的、包带的就是建同名覆盖、只写改了的（16 第四节 Y3）。
- 只给人要看的（2026-10-08 项目主人：「什么来自、基于，都是毫无意义的设计，你设计的时候必须考虑用户需要什么」）：名字、说明一句字，人设、角色扮演提示有没有字，示范对话几轮、一对一对的原文，删了会怎样（`remove`）。来自哪一层、以谁为底都不往协议上露；层只留在核心里，`miyu check` 照旧分层报。
- `persona.toml` 照 `changes` 改（`crate::toml_changes`，同预设）；提示词整份换，`unset` 删你那一层的，空的字就是这一段是空的；示范对话另收一对一对的（`persona::write_examples` 写成文件的写法，写了读不回原样的拒绝）。写之前照改完的叠一遍（`Personas::find_with`：你那一层的几份照改完的算，删掉的当没有，没改的读盘），写错的什么都不写，拒绝里带照连接语言的一句（`data.message`）。
- 提示词防覆盖（终端的会话要的）：`persona.read` 给原文和你那一层这一份的版本，`persona.set` 带回来当 `expect`。写盘照配置文件的规矩，一份一份写，只试一次：几份里写到一半撞上手改的，前面写了的不撤、回 `persona_conflict`（重来时前面那几份已经是改完的样子，不再写）。
- 删：整个目录挪进 `trash/personas/<编号>.<删的时刻，毫秒>/`（`miyu_store::trash::personas`），里面多一个 `deleted_at`；核心起来时和会话一起清，满 7 天的真删。开着的会话照旧用快照里的；默认人格指着它的，以后开会话照旧拒（不悄悄换）。你那一层没有的删不掉（「软件包带的」第 3 条；在 `crates/miyu-endpoint/src/personas/delete.rs`）。
- 运行日志 `INFO persona saved`、`persona deleted`。不推 `persona.changed`：两个头都是每次打开重新读。

### 头像（Y13，施工 P-5 做了，2026-10-10；网页、终端对过）

1. **在哪**：人格目录里的 `avatar.png`、`avatar.jpg`、`avatar.webp` 之一，和 `persona.toml` 放在一起。照人格的层叠走：哪一层有就用最上面那一层的，同一层有好几张的照 `png`、`jpg`、`webp` 的先后挑一张，记一条警告。
2. **什么样的图**：PNG、JPEG、WebP，照内容认（同 `blob.put` 第 4 条），不照扩展名；最大 1 MiB，宽、高都不超过 1024。头传之前自己缩到 512 以内。SVG 不收：它能带脚本。
3. **换**：`persona.set` 多一格 `avatar`：
   - `{"blob": "<内容哈希>"}`：先 `blob.put` 传上来，再交它的哈希。核心照内容再认一遍，合规矩的先完整拷到人格目录的临时文件并改名就位，同扩展名直接覆盖，不同扩展名在就位后再删旧名字（施工 P-21）；拷贝或改名失败时删掉临时文件，旧图原样留着；下一次写或删时顺手清掉上次中断留下的 `.<字段>.<扩展名>.tmp`。
   - `{"unset": true}`：删掉你那一层的，回到下面那一层的；下面没有的就是没有头像。
   - 可以带 `"expect": "<版本>" | null`，同提示词的：对不上 `persona_conflict`。
   - 只改头像的 `persona.set` 可以不写 `changes`、`prompts`。
4. **拒绝**：blob 不在存处里 `unknown_attachment`；不是这三种图 `avatar_not_image`；太大、太宽太高 `avatar_too_big`，`data` 带 `{"bytes", "width", "height", "max_bytes", "max_side"}`；`blob`、`unset` 不是正好一个的 `bad_params`。先查完所有图的格式、大小和 `expect` 再写盘：任何一项拒了或版本冲突，设置、提示词和前面的图都不动（施工 P-21）。写的时候先拷进临时文件、改名就位，再删旧扩展名。
5. **读**：`persona.avatar {"persona"}`，回应 `{"avatar": <版本>, "media_type", "data": <base64>}`；没有头像的回 `null`；没有这个人格 `unknown_persona`。
6. **列出来**：`persona.list` 的每一格、`persona.get` 多一格 `avatar`：头像的版本，图的字节的 SHA-256 前 16 位十六进制；没有的是 `null`。头照版本换缓存。
7. 删人格（`persona.delete`）连头像一起挪进回收处。

### 主题色、背景图（Y15，施工 P-6，2026-10-10；网页对过）

1. **主题色**：`persona.toml` 的 `[appearance] seed`，一个 `#rrggbb`，大小写都认，读出来一律小写。照 `persona.toml` 逐项盖的规矩叠。核心不算配色，头照它算；没写的，头用头像的候选主色 `seeds` 的第一个（第 4 条，施工 P-6 补；以前是头自己从头像取色）。
   - `persona.set` 多一格 `seed`：`"#rrggbb"` 写进你那一层，`{"unset": true}` 删掉那一层的，回到下面那一层的。只改主题色的可以不写 `changes`、`prompts`，新建时也可以只写它。写错的、`changes` 里同时改 `appearance.seed` 的 `bad_params`。`changes` 照样能改 `appearance.seed`，值写错的照文件写错算 `persona_invalid`。
   - 文件里写错（不是 `#rrggbb`）是 `persona_invalid`，`problem` 的 `code` 是 `bad_seed`；`[appearance]` 里多了别的键是 `unknown_key`。
   - `persona.list` 的每一格、`persona.get` 多一格 `seed`，没有的是 `null`。
2. **背景图露出多少、焦点**（施工 P-7，2026-10-11 项目主人定、网页转来）：`[appearance] background_opacity` 是 0 到 100 的整数（百分比，背景图露出多少），`background_focus` 是 `[x, y]` 两个 0 到 100 的整数（百分比，同 CSS 的 `background-position`：背景图不裁，窗口变宽变窄都尽量露着这一处）。一个人格各一份，照逐项盖的规矩叠。没写的是没有，头照自己的默认画（网页露 20、焦点居中），核心不填默认值。
   - `persona.set` 多两格 `background_opacity`、`background_focus`：值写进你那一层，`{"unset": true}` 删掉那一层的。只改它们的可以不写 `changes`、`prompts`，新建时也可以只写它们。写错的（不是 0 到 100 的整数、焦点不是两个数）、`changes` 里同时改了同一项的 `bad_params`。`changes` 也能改 `appearance.background_opacity`、`appearance.background_focus`（焦点照两个数的数组写）。
   - 文件里写错是 `persona_invalid`，`problem` 的 `code` 是 `bad_background_opacity`、`bad_background_focus`。
   - **模糊多少**（施工 P-7 补，2026-10-19 网页的会话要的）：`[appearance] background_blur` 是 1 到 100 的整数，模糊的程度由头换算；没写的是不模糊（0 不收：不模糊就是不写）。叠法、`persona.set` 的写法、`changes`、`persona.get`、`persona.list` 都同上两项；写错的代码 `bad_background_blur`。
   - **深色背景图的焦点**（施工 P-18，2026-12-11 项目主人定：浅色、深色两张图各有自己的焦点，透明度、模糊两张共用）：`[appearance] background_dark_focus`，写法、叠法、`persona.set`、`changes`、`persona.get`、`persona.list` 都同 `background_focus`；文件里写错的代码也是 `bad_background_focus`，`detail` 是 `appearance.background_dark_focus`。
   - `persona.list` 的每一格、`persona.get` 多这两格，没有的是 `null`。
2. **背景图**：同头像的第 1 到 7 条，换成这几处：
   - 文件名 `background.png`、`background.jpg`、`background.webp`；`persona.set` 的 `background`；读 `persona.background {"persona"}`，回应 `{"background": <版本>, "media_type", "data"}`；`persona.list`、`persona.get` 的 `background` 是版本。
   - 最大 5 MiB，宽、高都不超过 4096。5 MiB 是 `blob.put` 收图的上限：再大的传不上来。网页传之前缩到长边 2560。
   - **动图和视频**（施工 P-19，2026-12-11 项目主人定：「这是用户自己的选择。我认为视频和动图都支持。」）：背景图（浅色、深色都算）另收动图（GIF 不管几帧、`VP8X` 带动画位的 WebP、`IDAT` 以前有 `acTL` 的 APNG）和视频（第 4 到 8 个字节是 `ftyp` 的 MP4，EBML 头的 `DocType` 是 `webm` 的 WebM），照文件头认（`miyu_tool::picture::{animated, video}`，`personas/picture/format.rs`），视频不解码。动图、视频最大 100 MiB（施工 P-20，2026-12-12 项目主人选的方案 A：主人 1080p60 的录屏 8 秒就 32 MB，原来跟着附件的 20 MiB 放不下几秒；常量 `miyu_tool::attachment::BACKGROUND_LIMIT`，和附件的 `LIMIT` 分开）；动图边长照旧 4096，视频不量。文件名照格式：`background.gif|mp4|webm`（深色的接 `_dark`），同一层照 PNG、JPG、WebP、GIF、MP4、WebM 的先后挑。`blob.put`、分块上传存动图不缩（缩了只剩第一帧）。头像照旧只收静态的三种。
   - **怎么传**（施工 P-20）：头带 `blob.open` 的 `purpose: "persona_background"` 分块传，`size` 照 100 MiB 查；`blob.close` 只读开头认、不缩，存成背景的暂存（`blobs/tmp/background-<哈希>`，不进共用的存处，只给 `persona.set` 用）。不带的照普通附件传（20 MiB），`persona.set` 照旧认。核心从传到铺不把整个文件读进内存：`blob.close` 改名进位置；`persona.set` 查格式只读开头（最多 5 MiB），写进人格目录照文件拷；读图照人格图片的缓存给版本和整个内容哈希（`glance.rs`，第一次一块块算）。
   - **回收**（施工 P-20）：背景的上传用掉了（`persona.set` 整个成了以后）删掉暂存，没用掉的 24 小时以后、再开这种上传时删；人格目录里换掉、删掉的旧文件照旧删。共用存处里的 blob 一个都不删：会话、附件可能引用着同一份内容。
   - **读回去**（施工 P-19、P-20）：`persona.avatar`、`persona.background`、`persona.background_dark` 的回应 `{"<那一格>": <版本>, "media_type", "size", "blob", "data"}`：`blob` 是人格目录里那一张的内容哈希（不另存进共用的存处），头照 `blob.get` 分块读（存处里没有的，人的连接照人格目录里现在的图读，`personas/media.rs`），网页照 `/blob` 地址直接放；`data`（整张 base64）只给不超过 5 MiB 的图，视频、更大的动图不带（一行装不下）。扩展不带 `session` 的 `blob.get` 只读得到自己存的，`blob` 那一格对扩展读不到。播放、静音、减少动态效果、后台暂停是头的事。
   - 拒绝是 `background_not_image`、`background_too_big`，`data` 同头像的 `{"bytes", "width", "height", "max_bytes", "max_side"}`（`max_bytes` 照这一种的上限；视频没有 `width`、`height`、`max_side`，施工 P-19）。头像、背景图、主题色一起改的，先查两张图，有一张不合规矩的什么都不写。
   - **深色背景图**（施工 P-18，2026-12-11 项目主人定）：一个人格可以另有一张深色时用的背景图，可以不设。文件名 `background_dark.png`、`background_dark.jpg`、`background_dark.webp`，照层叠走；`persona.set` 的 `background_dark`（写法同 `background`，可以带 `expect`）；读 `persona.background_dark {"persona"}`，回应 `{"background_dark": <版本>, "media_type", "data"}`，没有的 `null`；`persona.list`、`persona.get` 的 `background_dark` 是版本。上限、格式和背景图的一样，拒绝也是 `background_not_image`、`background_too_big`（给人看的字只说「背景图」，不分浅深）；几张一起改的照头像、背景图、深色背景图的先后查，有一张不合规矩的什么都不写。读图单开一个方法，不在 `persona.background` 上加参数：几种图都是「方法名的后半 = 回应里版本那一格 = `persona.set` 的那一格 = 文件名的开头」（`personas/picture.rs` 的 `Picture::field`）。
3. 只铺对话区、怎么铺、怎么配字的颜色是头的事（网页图纸 `web.md`「主题」）。照明暗挑哪一张也是头的事，核心照实给两张的版本和焦点，不填退路（施工 P-18）。推荐的挑法：浅色时用 `background`、没有的用 `background_dark`；深色时用 `background_dark`、没有的用 `background`；焦点跟着图走，用了哪张就用哪张的焦点。只设了深色的，浅色时也铺它（和「没设深色的用浅色」对称）。
4. **头像的候选主色**（施工 P-6 补，2026-10-14 项目主人定：头像取色归核心，壁纸取色归头）：
   - `persona.list` 的每一格、`persona.get`（`persona.set` 的回应同它）多一格 `seeds`：从头像挑的最多 4 个候选，小写的 `#rrggbb`，打分最高的排第一。没有头像的、头像读不了、解不开的是 `null`；全透明的头像是空的列表。
   - 挑法在 `miyu-seeds`（模块层）：照 `image` 的 `thumbnail` 等比缩到边长 128，不透明度不到 200 的像素不算，MD3 的 Celebi 量化成 128 种，Score 挑最多 4 个（太灰、太少见的滤掉，一个都不合格的给 Google 蓝 `#4285f4`）。和终端原来取头像主色的做法一样，同一个头像的第一个候选不变。
   - 算一次要整份读图、解图（debug 编的核心解一张 577 KB 的 JPEG 0.77 秒，release 0.04 秒），所以版本和候选主色记在 `var/cache/personas/pictures.json`（施工 V-16）：照图的位置、大小、修改时刻认，三样都对得上的照记下的给，换了图重算写回；核心重启以后第一次 `persona.list` 不再现场算。`persona.list` 整个在阻塞线程里算。
   - 两个头算壁纸的候选经门面 `miyu_client::seeds` 用同一份（`client.md`），同一张图在哪里挑出来的都一样。网页原来用的 JS 版量化里有随机数，同一张图每次挑的会抖，和 Rust 版也对不上，所以一律在这里算。
   - 选哪个由头写进人格的 `seed`（第 1 条的 `persona.set`），两个头看到的是同一个；配色是不是跟随头像、怎么生成配色还是头的事。
   - 同一张图只算一次：照图的字节的哈希记在核心进程里，换了图哈希就变，记满 64 张整个清掉。读盘、解图在阻塞线程里做。

### 软件包带的（施工 P-11 上，设计 `31-软件包.md` 第十节）

1. 包文件夹里的 `personas/<编号>/`，和别的层一个样子，清单里不写。读成了的装着的包都算，不看包开没开；出厂的包在前、装上的在后，同一层照编号（核心的 `packages::folders`）。
2. 一个编号只认一份（`miyu_store::layers::covered`）：出厂的有的，包里的不认（设计 31 定了的 J）；几个包都有的，认排在前面的。不认的那几份 `miyu check` 报 `persona_covered` 警告，说被谁盖住（同技能的 `skill_covered`）。
3. 改照旧写你那一层，`remove` 照「你那一层有、下面还有」给 `restore`。包里的那一份删不掉，卸包才没了：你那一层没有的，`persona.delete` 回 `nothing_to_delete`，`remove` 是 `null`。施工 PE-1 加过的例外（只带这一个人格的出厂包，删人格就是卸这个包）随施工 PE-9（2026-12-01 项目主人定）撤了：出厂包里再没有带人格的包。来自哪一层照旧不往协议上露。
4. 卸了包，你那一层的改动留着照旧能用，只是没了包那一层；核心记一笔是哪个包留下的，`miyu check` 报 `persona_left` 提示，重装这个包不算撞名、那一笔划掉（施工 P-11 下，`packages.md`「冲突」）。
5. 装的时候编号和别的包、出厂、你那一层的撞了不装（施工 P-11 下，`package_conflict` 写 `layer`）。

### 出错

| 情形 | 原因码 |
|---|---|
| 编号不合写法 | `bad_params` |
| 哪一层都没有 | `unknown_persona` |
| `persona.toml`、`examples.md` 写错 | `persona_invalid`，`data.problem` |
| 读不了（权限、坏盘） | `internal_error`，运行日志 `WARN persona unreadable` |

### 守着它的

| 测试 | 守什么 |
|---|---|
| `crates/miyu-endpoint/tests/persona_avatar.rs`（施工 P-5） | 头像换上、读回、删了回到下面那一层、版本对不上不动、不合规矩的拒绝且什么都不写、新建时带头像 |
| `crates/miyu-endpoint/tests/persona_seeds.rs`（施工 P-6 补） | 头像挑出的候选和 `miyu-seeds` 算的一样、最多 4 个、`persona.get`、`persona.list` 都带；没有头像的是 `null`；换了头像跟着换（`persona.set` 的回应和再读到的）；只有 PNG 开头、解不开的有版本没有候选 |
| `crates/miyu-seeds/src/tests.rs`（施工 P-6 补） | 见得多的排第一、最多 4 个、少的也在候选里；透明的不算、全透明的没有候选；灰的给 Google 蓝；图的字节照 `thumbnail` 缩到 128 再挑、同一张图挑的一样、不是图的读不成；`#rrggbb` 小写 |
| `crates/miyu-endpoint/tests/persona_appearance.rs`（施工 P-6） | 主题色大写写成小写、列出来带着、删了回到下面那一层、写错的和重复改的拒绝且什么都不写、只写主题色能新建；背景图比头像的上限大也收、读回、版本对不上不动、删了回到下面那一层、不合规矩的拒绝（`data` 带量到的和上限）且一起改的主题色也不写 |
| `crates/miyu-endpoint/tests/persona_big_background.rs`（施工 P-20） | 只有带 `purpose` 的上传能过 20 MiB（正好 100 MiB 的能开、多一个字节拒，写别的用途 `bad_params`）；22 MiB 的视频只在人格目录里，暂存用掉就删，读回的 `blob` 经 `blob.get` 读得回原样、共用存处里没有；换三次只剩最新的一个、换掉的读不到；塞进存处的 100 MiB 多一个字节的拒 |
| `crates/miyu-endpoint/tests/persona_picture_atomic.rs`、`crates/miyu-endpoint/src/personas/picture/tests.rs`（施工 P-21） | 换图时源文件缺失或改名失败（如目标是非空目录）不丢旧图、不留 `.tmp`（背景图、头像、`account.set_avatar` 均测）；两张图一起写第二张 `expect` 冲突时第一张图、设置、人设正文都不动；换不同扩展名后只剩新图、哈希一致，并清掉上次中断留下的 `.tmp` |
| `crates/miyu-endpoint/tests/persona_motion_background.rs`（施工 P-19）、`crates/miyu-tool/src/picture/motion/tests.rs` | 大过 5 MiB 的 GIF、MP4、WebM 存成浅色、深色，文件名照格式；读回的 `blob`、`size`、`media_type` 对，`blob.get` 读得回原样，视频、超过 5 MiB 的不带 `data`，小的静态图带；文字、MKV、截断的 MP4 头拒 `background_not_image`；动图边长超了拒 `background_too_big`（上限 20 MiB）；头像交 GIF 照旧拒；认动图（两帧的 GIF、动态 WebP、APNG，一帧的、截断的不算）、认视频（MKV 不算）；`miyu-tool` 的 `attachment/tests.rs`：6 MiB 的动图原样存、一帧的照静态图的上限 |
| `crates/miyu-endpoint/tests/persona_dark_background.rs`（施工 P-18） | 深色背景图换上、读回、浅色那张不动、列出来带着、版本对不上不动、删了回到下面那一层、不合规矩的拒绝（代码同背景图）且什么都不写、只设深色能新建；深色焦点写、经 `changes` 改、删，写错的、和 `changes` 撞了的拒绝，文件里写错的照连接的语言说键名；读没有的人格 `unknown_persona` |
| `crates/miyu-policy/src/persona/tests.rs`、`persona/tables/tests.rs`（施工 K-1 下挪出去的几张表） | `persona.toml` 三种语言、写错的几种写明第几行（`[memory]` 照不认识的表，施工 FH-1）、P-3 上写的 `base` 是不认识的键（施工 AUD-3）、读不成 TOML 也说第几行；`[knowledge] bases` 读得出、空的列表、不写是没有、上一层整格换掉，写错的四种（施工 K-1 下）；逐种语言叠；示范对话照旧版写法读（大小写、冒号后的空格、接着的行、空行）、写错的七种写明第几行；示范对话进请求在 system 后面历史前面、`stable` 数对、软件工程师的快照里没有 `demos` |
| `crates/miyu-endpoint/tests/persona_set.rs`（施工 P-3 下、补、再补） | 不写编号新建、读原文和版本、一对一对的示范对话、防覆盖、空的字、删提示词、写错的什么都不写还带一句、参数不对、删了挪进回收处（`protocol.md` 测试表）；写错的一项（旧的 `base` 也是，施工 AUD-3）列表里照连接的语言说、带行，改它的整条不收、文件不动 |
| `crates/miyu-store/src/trash/personas/tests.rs`（施工 P-3 下） | 挪进回收处整个目录不变、多 `deleted_at`、原处没了、同一个编号删两次各是各的、不在的报错；清的时候正好满的删、没满的留、读不出删的时刻的留并报出来、没有回收处什么都不做 |
| `crates/miyu-store/src/personas/tests.rs` | 三层逐项、逐文件叠、包那一层在出厂和你的中间、出厂的和排在前面的包盖住别的包（施工 P-11 上）、来自哪一层；空目录也算有这一层；没有的、编号不合写法的、是文件不是目录的；写错的写明哪一层；列编号不重复、照编号排 |
| `crates/miyu-endpoint/src/personas/tests.rs` | 名字照语言挑、退回的先后 |
| `crates/miyu-endpoint/src/personas/glance/tests.rs`（施工 V-16） | 看一次记在盘上、换个进程照记下的给（图读不了也给）；大小变了、大小没变修改时刻变了都重算；先只要版本、后来要候选主色的补算；图不在的没有 |
| `crates/miyu-endpoint/tests/personas.rs` | 你那一层的人格进 system、示范对话排在前面；不写人格照默认；没有的、编号不对的、写错的拒绝，默认人格指着没有的也拒，什么都不造；场所会话带人格造、找回时不看、新场所指着没有的不造；`persona.list`、`persona.get`；角色扮演提示排在人说的那句后面、第二轮不再注入、system 带风格锁，软件工程师都没有（施工 P-1 补） |
| `crates/miyu-policy/src/compose.rs` 的测试 | 角色扮演提示拼成一块、存得回来、造出的策略注入它；空白的算没有、软件工程师的快照不写这一格；风格锁只接在有提示的 system 最后（施工 P-1 补） |
| `crates/miyu-kernel/src/facts/tests/reminder.rs`、`session/tests/scenario/reminder.rs` | 第 1、4、7 轮；压缩、撤销以后重来；模块的同类块不算；中途切级别不注入；载入以后接着数；没有的快照什么都不多（施工 P-1 补） |
| `crates/miyu-assemble/src/render/tests/reminder.rs` | 内核回合开始时注入的提示排在触发后面、别的事实照旧在前面；以后的请求里位置不变；触发不在这一段的照先后；模块的同类块不挪（施工 P-1 补） |

### 起草时定的

- 编号的写法用配置里的名字那一种（带 `_`），和以前资源目录认的一样，出厂的 `engineer` 照旧（2026-10-07 主会话）。
- 读法同配置文件：只有你写数据根，顺着链接读，不另走安全打开（2026-10-07 主会话）。
- 指着没有的人格不悄悄换成默认：通讯平台出厂的场所规则因此不写 `persona`，主人在自己的规则里写（2026-10-07 和通讯平台的会话定）。
- 不做开场白（2026-10-07 项目主人定，16 Y2）。
- 角色扮演提示照搬手写的那一份，不做旧版从人设自动蒸馏（J7）；隔几轮是内核的常量 3，不给旋钮；包装照新版带标签的事实拆成开头一行、收尾一行（2026-10-07 主会话，施工 P-1 补）。

### 还没有的

- 预设关掉角色扮演提示（开发预设）：P-2。
- 预设、`unlisted`、装了没开的那一行：P-2。
- 记忆的默认范围、能查的知识库、声音：R-3（下）、知识库、语音。
