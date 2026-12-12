## 施工单 SF-2：新会话的 system 只留人格

状态：做完待合（2026-12-13 写、施工、自己验收，分支 `step/SF-2-system只留人格`）。关闭那一句、新开关的名字是拟稿，等项目主人过目。项目主人已定方向，经 core1 转。SF-1 的续作，做法、测试写法照 `SF-1-事实出system.md`。

### 目的

SF-1 以后新会话的 system 里还剩人格以外的几样：「关于你」、场所说明、MCP 服务的说明。项目主人定：system 里只留人格原文、项目的附加提示词（人自己写的）、角色扮演人格的风格锁（人格机制），别的照 SF-1 的规矩挪到用户那一侧的事实里；原文一个字不改，只挪位置。

### 第 0 步：清点（2026-12-13，照 main `36df5cdb3`，快照 `layout` 1）

新会话 system 里的每一块（`miyu-session/src/snapshot.rs` 的 `laid`，照拼的先后）：

| 块 | 原文 | 谁给的 | 什么时候有、会不会变 | 开关 |
|---|---|---|---|---|
| 人设 | 人格的 `prompts/persona.md` | 人格 | 有人格的会话；改了人格文件下一轮换 | 人格 |
| 子代理的场所说明 | `core/jobs/subagent-venue.txt` | 核心 | 独立子代理（有 `lineage`）；造会话时拼，不变 | 没有 |
| 群聊的格式说明 | `core/venues/group.txt` | 核心（不是软件包：桥只在 `venue.session` 说 `kind` 是 `group`） | 群会话；造会话时拼，不变 | 没有 |
| 关于你 | `core/profile.txt` 拼人写的三项 | 核心的模板、人写的值 | 本机会话、桥写了 `profile` 的场所会话；造会话时钉下，换人格、换预设照旧 | `env-profile`（造会话时） |
| 项目的附加提示词 | `core/project.txt` 包人写的 | 人 | 会话在项目里、项目写了；挪进挪出下一轮换 | 没有（主人定不动） |
| 风格锁 | `core/style-lock.txt` | 核心 | 带角色扮演提示的人格 | 跟 `base-roleplay` |
| 扩展放的段 | 扩展经 `system.append` 交的原文 | 扩展（如表情包） | 工具面上有这个包的工具；扩展说了下一轮换 | 跟工具（包的功能） |
| MCP 服务的说明 | `core/mcp/instructions.txt` 包服务交的 `instructions` | 核心的外壳、服务的原文 | 工具面上有这个服务的工具；只跟工具面一起变 | 跟工具（`mcp-<服务名>`） |

fork 子代理没有场所说明：快照就是父会话那一份，它是谁由交代前面的 `fork-directive.txt` 说（消息，不在 system）。私聊、本机会话没有场所说明。

### 要拍板的、拿不准的

1. **扩展放的段**（`system.append`）还在 system：它是写给扩展作者的公开协议（`docs/*/reference/extensions.md`、`dev/` 教程都写着「放进系统提示词」），挪了就是改第三方的契约，不是只挪位置。这一步不动，报项目主人。
2. **场所说明的开关**：现在没有。推荐在「注入环境信息」那一组新开一项 `env-venue`，中文「场所说明」、英文 Venue notes、日文 場の説明；没写的开着，「无功能」下关着，极简开发写明开着。照 `env-channel` 那次做（第二步）。
3. **「关于你」关了以后不说一句**：项目主人只要了 MCP 的关闭句；「关于你」换成关了它的预设时不注入、也不说，以前说过的留在历史里（同 `env` 那几块关了的做法）。

### 第一步：「关于你」出 system

1. 新摆法 `layout` 2：快照多一种摆法，`miyu_policy::LAYOUT` 改成 2。`with_profile` 在 2 起只记进快照、不拼进 system。
2. 新的内核事实 `profile`：原文是快照的 `profile`（去掉末尾空白、以一个换行结尾），预设关了 `env-profile` 的没有（造会话时本来就不拼；换预设关了的这时也不注入）。照 SF-1 的 `Note` 比：首次发、变了发新的一份、压缩清空撤销以后重发；没有关闭句。
3. 事实的先后：`venue`、`profile` 排在最前（人格那一侧的字，原来紧跟人设），然后照 SF-1：`host`、`clicall`、`show`、`hosted`、`skills`、`knowledge`、`mcp`、`env`、`permission_rule`、`permission`、`session`、`model`、`channel`。内核 `Statics` 多一格 `lead`（排在 `host` 前面的几块）。

### 第二步：场所说明出 system，加开关

1. `with_venue`（子代理、群聊共用）在 2 起不拼进 system，原文记进快照 `core.facts.venue`。
2. 新的内核事实 `venue`：原文去掉末尾空白、以一个换行结尾，排在 `profile` 前面；子代理的放在它收到的任务前面（任务是第一轮触发的那句话，事实都在它前面），群会话放在第一轮开头，压缩、清空以后重发。场所说明一个会话里不变，没有关闭句。
3. 开关 `env-venue`（拿不准的第 2 条）：`base-env` 包清单多一项，`Shown` 多 `venue`，关了不注入。以前造的快照没记这一项，照开着算。
4. 裸的快照（整理会话、顾问）连 `core.facts.venue` 一起去掉。

### 第三步：MCP 服务的说明出 system

1. 有：现在服务交的 `instructions` 拼在 system 尾部（施工 X-39）。
2. 键 `mcp:<服务名>` 的那几段在 2 起不拼进 system，照旧记在快照的 `appended` 里（会话照它钉、照工具面换，规矩不变）。键的开头挪到 `miyu-policy`（`appended::MCP_KEY`），会话那一层照它认。
3. 新的内核事实 `mcp`：几个服务的那几段照服务名排、一段一行拼成一块（一个类别一块，内核只认类别比；服务名可到 32 个字，拼成类别名会超长）。服务起来、工具上了工具面的下一轮开头（换快照的那一刻）发；变了发新的完整一份；一段都没有了说关闭那一句，只说一次。
4. 关闭那一句（拟稿，等项目主人过目）：`core/facts/off/mcp.txt`，`<mcp-instructions>MCP servers are turned off.</mcp-instructions>`。`OffTexts` 多 `mcp`，空的不写（`layout` 1 的快照字节不变）。

### layout 怎么处理

开 `layout` 2，1 照旧。理由：常量事实是造策略时照快照现算的（`Snapshot::statics`），不存在快照里；改动并进 1 的话，已经造好的 1 会话载入以后 system 里照旧拼着「关于你」、场所说明，事实里又多注入一份，请求变了，换预设重拼时 system 也会变。1 已经在 main 上两天（SF-1 12-12 合），主人本机可能装过 main 的包，不能当只有测试数据。2 的判断一律写 `layout >= 2`，1 和 0 走原来的路。

### 提交

三步合成一个提交（仓库规矩「这一步的改动合成一个提交」）：三步共用同一套机制（`layout` 2、内核的 `Statics`、`statics.rs`），改的是同几个文件的同几处，拆开以后中间两个提交要各造一份只在提交里存在的半成品、各过一遍门禁，换不来什么。

### 不做什么

- 不改人格原文、项目的附加提示词、风格锁、扩展放的段。
- 不改任何原文，只挪位置；除了 MCP 的关闭句不加常驻的字。
- 不改协议的形状；`session.context` 新会话里 `system.venue`、`system.group`、`system.profile` 不再出现，算在 `messages.facts`。

### 验收（零模型请求）

1. 旧快照（0）和 1 的会话载入以后请求逐字节不变：`old_layout` 补一条 1 的。
2. 新摆法：system 只有人设（和项目、风格锁）；`venue`、`profile`、`mcp` 各恰好一块，先后对；第二轮是第一轮的前缀延伸。
3. 压缩（含回合中途自动压缩）、撤销以后重发；换预设关掉、再开；伪造的同名标签压不住。
4. 「无功能」：有「关于你」资料、有场所的新会话第一次请求里也只有人的原话。
5. fork 子代理第一次请求是父会话的前缀延伸，不重发；独立子代理的场所说明在任务前面。
6. MCP：服务起来下一轮发、换了说明工具面变的那一轮发新的、关了说一句。
7. 变异：新测试退回修复前要红。
8. 登记簿、token 数、`cargo xtask prompts` 重新生成，`cargo xtask check` 全过；另跑 Windows 的 clippy。

### 验收结果（2026-12-13，零模型请求）

| 验收 | 证据 |
|---|---|
| 1 的会话字节不变 | `miyu-session` `persona_only::a_layout_one_session_keeps_its_system_and_gets_no_new_facts`（造 1 的快照、载入、两轮：system 照快照发、没有 `venue`/`profile`/`mcp`、第二轮没有不同）；`miyu-policy` `statics::tests::persona_only::layout_one_keeps_them_in_the_system_byte_for_byte`（1 照旧拼、不写 `venue`、不写 MCP 的关闭句，读回来写出去一字不差）；0 的照旧由 `old_layout` 两条守着 |
| 新摆法各一块、先后 | `persona_only::a_new_child_carries_the_venue_and_the_profile_once_as_facts`（system 只有人设，场所说明、「关于你」最前、任务最后，各一次，第二轮前缀延伸）；`statics::tests::persona_only::only_the_persona_and_the_extension_stay_in_the_system`（扩展的段还在 system、MCP 的不在，事实先后 `venue`、`profile`、`host`、`mcp`、`permission_rule`）；`spawn::depth`、`group`、`bridge_venues`、`spawn`（端点）照事实改 |
| 压缩、撤销、伪造 | `facts::tests::lead::*` 四条（先后、一样的不发、压缩以后重带、关了不说再开不重发、伪造的压不住）；`scenario::host_facts::compacted_in_the_middle_of_a_turn_the_lead_comes_back_first`（回合中途压缩以后补上、先后不变）；撤销沿用 SF-1 `facts::tests::host::compaction_and_revert_bring_them_back` 的同一条比法（`Note::due`） |
| 换预设 | `miyu-endpoint` `persona_only::the_profile_is_a_fact_that_follows_the_preset_switch`（full → 关了「用户身份」的 → full：「关于你」只注入一次，没有关闭句）；`statics::tests::persona_only::the_switches_leave_out_the_venue_and_the_profile` |
| 无功能 | `preset_nothing::nothing_on_sends_only_the_user_s_words`（写了「关于你」，照旧只有人的原话）；`miyu-session` `persona_only::nothing_on_a_child_or_a_group_adds_no_facts`（子会话、群会话，内核一块事实都不注入） |
| fork | 已有的 `fork_subagent`、端点 `fork` 测试照过：fork 的快照就是父会话那一份，日志里带着父会话注入过的，不重发 |
| MCP | `mcp_instructions::instructions_are_a_fact_before_the_user_s_words`、`instructions_change_only_with_the_tool_face`（工具面没变不发、变了发新的一份）、`a_service_turned_off_is_said_once`、`a_cached_catalog_brings_its_instructions`；`mcp_resources::a_server_with_only_resources_brings_its_instructions` |
| 变异 | 「关于你」不看摆法拼进 system → 3 条红；场所说明不看开关 → 2 条红；MCP 的段拼进 system → 2 条红；排在最前的挪到 `host` 后面 → 4 条红；1 的快照也交这几块 → 2 条红。五次都拷回原文件并刷新了时间 |
| 门禁 | `cargo xtask check` 十三项全 ✓（第一遍「测试」里 `miyu` 的 `stopping_create` 在满负荷下红过一次，单跑三次都过，重跑整套全过）；`cargo clippy --target x86_64-pc-windows-gnu --workspace --all-targets -D warnings` 过 |

### 风险

- 新会话第一条 user 多了这几块：system 少了同样多，压完的总量不变；只是挪了位置。
- 写快照的人多认一种 `layout`：回退到旧版核心读 2 的会话照 1 拼不出来，同 SF-1。
