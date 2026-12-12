## 施工单 SF-1：核心的事实出 system

状态：三个提交都做完待合（2026-12-12 写、施工、自己验收，分支 `step/SF-1-事实出system`）。关闭的几句是拟稿，等项目主人过目。项目主人已定方向，经 core1 转。

### 目的

实测（`deepseek-v4.1-flash`，画图题）：system 里除了人格以外只要还有核心自己加的字，模型干活的质量就降；同样的字挪到用户消息那一侧不伤质量。所以 system 只留人格那一侧的字（人设、场所说明、「关于你」、风格锁），核心自己的事实、规则、说明一律走用户那一侧已有的「事实」（`context.injected`）。同时：注入给模型的字要么预设里能开关，要么移除；「无功能」预设的新会话里核心一个字都不加。

### 第 0 步：清点（2026-12-12，照 main `4c40952a0`）

现在进请求的、核心自己加的字，逐块列：原文、进到哪、哪个开关管。「功能」是预设功能菜单里的编号（`shown.rs`、各内置包）。

**system（拼快照时，`miyu-session/src/snapshot.rs` 的 `laid`）**

| 块 | 原文 | 进到哪 | 开关 |
|---|---|---|---|
| 人设、示范对话、角色扮演提示 | 人格的 `prompts/` | system 第 1 块、`demos`、事实 `reminder` | 人格；提示跟 `base-roleplay` |
| 子代理的场所说明 | `core/jobs/subagent-venue.txt` | system 第 2 块（子会话） | 场所说明，留在 system（主人定） |
| 群聊说明 | 场所的包交的 | system 第 2 块（群会话） | 场所说明，留在 system |
| 关于你 | `core/profile.txt` | system | `env-profile`，留在 system（主人定） |
| 项目的附加提示词 | `core/project.txt` 包一层，正文是人写的 | system | **没有开关**：跟着会话在不在项目里、项目写没写，见「拿不准的」第 2 条 |
| 权限规则 | `core/permission-rule.txt` | system 核心的几行第 1 行 | 工具面非空且 `env-permission` |
| 本机路径 | `core/local-paths-rule.txt` | system 核心的几行第 2 行 | `env-workdir` |
| 本机系统 | `core/machine.txt` | system 核心的几行第 3 行 | 工具面非空且 `env-machine` |
| harness 版本 | `core/agent-version.txt` | system 核心的几行最后一行 | `env-harness` |
| 供应商侧工具的说明 | `core/hosted/<工具名>.txt` | system，核心的几行后面一段 | 跟工具：换成了供应商侧工具（「联网服务」选了它，设计 72）才有 |
| 脚本调工具（clicall） | `core/clicall.txt` | system 一段 | 跟工具：工具面上有跑命令的工具和脚本里能调的工具（`base-clicall`、`base-shell`） |
| show 说明 | `software/basesystem/show/system.txt` | system 一段 | 跟工具 `show`（`base-show`），另有配置 `show.system_hint` |
| 技能目录 | `core/skills/open.txt`、`line.txt` | system 第 4 块 | 跟工具：读文件的工具在、找得到技能（技能各自在预设里开关） |
| 知识库目录 | `core/knowledge/` 下的写法 | system 第 4 块 | 跟工具：知识库那两件（`base-knowledge`） |
| 风格锁 | `core/style-lock.txt` | system 最后一块 | 跟角色扮演提示（`base-roleplay`），留在 system（主人定） |
| 扩展、MCP 放的段 | 扩展交的、`core/mcp/instructions.txt` 包一层 | system 尾部 | 跟工具：工具面上有这个包、这个服务的工具 |

**事实（内核注入，`miyu-kernel/src/facts*`）**

| 类别 | 原文 | 什么时候 | 开关 |
|---|---|---|---|
| `env` | `core/facts/env.txt`、`env-time.txt`、`env-cwd.txt` | 回合开始、跨十分钟、换目录 | `env-time`、`env-workdir` |
| `permission` | `permission.txt`、`permission-changed.txt` | 回合开始、切了级别 | `env-permission` |
| `session` | `session.txt` | 第一轮、压缩和撤销以后 | `env-session` |
| `model` | `model.txt` | 第一轮、换了模型和档位以后 | `env-model` |
| `channel` | `core/facts/channel/` | 本机会话回合开始，换了地方才说 | **没有开关**，见「拿不准的」第 1 条 |
| `reminder` | 人格的提示，`reminder-open/close.txt` 包着 | 隔三轮 | `base-roleplay` |
| `preset` | `preset-changed.txt` | 人换了预设的下一轮 | 不是常驻的字，是人做了的事；换成「无功能」那一下也说一次 |
| `reply_cut`、`output_limit` | `reply-cut.txt`、`output-limit.txt` | 回复断了、写到上限 | 发生了的事，不归开关 |

**模块注入（回合开始的挂接点）**：记忆 `<memories>` 和召回（记忆包的功能）、知识库召回（`base-knowledge`）、项目指令 AGENTS 文档（`base-project-docs`）、技能列表变了的 `<skills-changed>`（跟技能目录）、扩展交的（跟扩展）。**回合尾巴**：`session.respond` 的 `tail`（头交的，不是核心的字）。检查点、回合没走完、回报、工具结果里核心写的那些句子是发生了的事和结构，不常驻，不在这一步。

**没有开关管的**：`channel` 事实、项目的附加提示词那一块。照交代不自己加开关，列进「拿不准的」。

### 第一步（提交一）：核心的几行出 system

1. `core/local-paths-rule.txt` 删掉：资源、登记簿那一行、读它的代码（`CoreLines::local_paths`）、测试一起清。
2. 新的内核事实 `host`：`machine.txt`（`{os}` 换好）和 `agent-version.txt`（`{version}` 换好）两句原文不改字，各去掉行尾空白、一句一行、每行以 `\n` 结尾，拼成一块；不并进 `<env>`。机器那句要工具面非空且 `env-machine`，版本那句要 `env-harness`；两句都没有的这一块没有。
3. 新的内核事实 `permission_rule`：`permission-rule.txt` 原文照放（带它自己的行尾）。要工具面非空且 `env-permission`。不塞进 `<permission>` 那两份模板，那两份和它们按级别比的去重不动。
4. 两块的原文造快照时算好，存进快照 `core.facts` 的 `host`、`permission_rule`（`FactTexts`，没有的不写）；内核和别的事实一样在每个边界查（`FactTemplates::boundary`），和有效历史里内核记的同类最近一块逐字节比，一样的不注入：首次带、内容变了（换预设、工具面变了重拼快照）才追加，压缩、清空、撤掉带着它的那一轮以后重带。比的只是 `by` 是内核、类别对得上的那几块：人的正文、模块注入的同名类别不算。
5. 边界上的先后：`host`、`env`、`permission_rule`、`permission`、`session`、`model`，接着照旧是 `channel`、`reminder`、`preset`。第二步的几块以后排在 `host` 和 `env` 之间。组装器不动：事实照旧接在同一条 user 里、触发的那句话前面。
6. 新摆法随快照冻结：快照多一格 `layout`（整数，0 不写）。这一步以后新造的快照写 `1`；`0`（以前造的）照原路：核心的几行拼在 system 里，不注入 `host`、`permission_rule`。换人格、换预设重拼快照照旧快照的 `layout`，压缩、载入、撤销、重启不碰它，所以旧会话一直是旧摆法。旧摆法重拼时少了本机路径那一句（资源删了），只在人自己换人格、换预设时发生，那一下 system 本来就变。
7. system 空了（无人格、没有用户身份、没有场所说明）：三种驱动本来就不发空的 system（`openai-chat` 不出 system 消息、Responses 不写 `instructions`、Anthropic 不写 `system`），不加默认身份句；补测试钉住。

### 第二步（提交三）：full 预设的几段说明出 system（项目主人 2026-12-12 定照做）

1. 脚本调工具（`core/clicall.txt`）、show（show 包的 `system.txt`，`show.system_hint` 开关照旧）、供应商侧工具的说明（`core/hosted/<工具名>.txt`）、技能目录、知识库目录不再拼进新会话的 system，成了内核事实 `clicall`、`show`、`hosted`、`skills`、`knowledge`，启用条件照旧。首次注入的先后：`host`、`clicall`、`show`、`hosted`、`skills`、`knowledge`、`env`、`permission_rule`、`permission`、`session`、`model`、`channel`。
2. 原文记在快照里（`core.facts` 的 `clicall`、`show`、`hosted`，快照原有的 `skills`、`knowledge`），变了就是换快照；内核在每个边界、换快照的那一刻（`swap_policy`）照同一套规矩比（`facts/host.rs` 的 `Note`）：首次发原文；一样的不发；变了发新的完整一份（技能包 `<skills-changed>`，别的照原文）；从有变无发关闭那一句，只发一次；压缩、清空以后照当前的直接发，关着的不说。
3. 技能目录统一成一套：新摆法下回合开始的技能监视不再从尾巴另交，列出来的和快照里的不一样就换快照（`actor/skills.rs` 的 `reskill`，同压缩线那一步的做法），由内核比着注入。旧摆法的会话照旧走尾巴。
4. 摆法不加到 2，并进 `layout` 1：1 只在这条分支的测试里造过，没合进 main、没发版，没有哪个真会话是 1；分开反倒要多维护一种只存在于测试里的摆法。
5. 关闭的几句（拟稿，等项目主人过目，代码先照它实现）：

| 文件 | 原文 | token（o200k） |
|---|---|---|
| `core/facts/off/clicall.txt` | `<clicall>Calling tools from scripts is turned off.</clicall>` | 15 |
| `core/facts/off/show.txt` | `<show>The show tool is turned off.</show>` | 11 |
| `core/facts/off/hosted.txt` | `<hosted-tools>Provider-side tools are turned off.</hosted-tools>` | 16 |
| `core/facts/off/knowledge.txt` | `<knowledge>Knowledge bases are turned off.</knowledge>` | 11 |
| 技能（照旧，`skills/none.txt` 装进外壳） | `<skills-changed>`、`No skills are available now.`、`</skills-changed>` | 16 |

6. 上下文明细、预设预估：`session.context` 里新会话的 `system.core`、`system.clicall`、`system.show`、`system.skills`、`system.knowledge` 不再出现，这些字算在 `messages.facts`；不写会话的预估（`session.context` 不带 `session`）和 `preset.list` 的 `tokens` 把第一轮开头会带的这几块事实一起算进来，挪了位置不变少。字段的形状不变。
7. 头要跟着看的（转网页、终端）：

| 字段 | 原来 | 现在 |
|---|---|---|
| `session.context` 的 `parts[system].children` | 新会话有 `system.core`、`system.clicall`、`system.show`、`system.skills`、`system.knowledge` | 新会话没有这几项（以前开的会话照旧有）；没有人格、没有「关于你」的新会话整个 `system` 都可能没有 |
| `session.context` 的 `parts[messages].children` 里 `messages.facts` | 时间、权限这些小块，十几到几十 token | 多了核心的几行、几段说明、技能和知识库目录，几百 token；不写会话的预估里也有这一项（原来预估里没有 `messages`） |
| `session.usage_parts` 里 `messages.facts` | 同上 | 同上，摊到的份额变大、`system` 变小 |
| `preset.list` 的 `tokens` | system（不算人格）加工具说明 | 再加第一轮开头核心带的事实；数大致不变 |
| 预设菜单的「对话场合」（提交二） | 没有这一项 | `preset.get` 的 `sections`、`features` 里多一项 `env-channel`，名字核心给；头不写死就不用改 |

终端头的 `src/ui/context_box/tests.rs`、网页的 `web-demo/tests/context.test.js` 只是测试数据里写了 `system.core`、`system.skills` 这些编号，界面照核心给的 `label` 画，不用改代码。

### 拿不准的（报项目主人）

1. `channel` 事实没有开关：主人定新开一项 `env-channel`（提交二）。
2. 项目的附加提示词：主人定留在 system，不动。
3. 旧摆法的会话重拼快照时少了本机路径那一句（第一步第 6 条）。

### 提交二：`<channel>` 事实的开关（项目主人 2026-12-12 定）

- 预设「注入环境信息」那一组新增一项 `env-channel`，中文「对话场合」、英文 Conversation setting、日文 会話の場；没写的开着，同组其他项一样，「无功能」预设下关着（`unlisted = "off"`）。极简开发写明开着，和以前一样。
- 关了就不注入 `channel` 那一块（`Gates::channel`）。「无功能」的新会话第一次请求里核心一个字都不加。
- 以前造的快照没记这一项，照开着算，旧会话不变。
- 菜单项是核心给的（`preset.get` 的 `sections`、`features`，名字照包清单），网页、终端的预设菜单不用改。
- 项目的附加提示词留在 system，不动：项目主人定，这是用户自己写的，属于 system 提示词的范畴。

### 不做什么

- 不改人格原文、「关于你」、场所说明、风格锁。
- 不改 `env`、`permission`、`permission-changed`、`session`、`model` 的模板和它们的去重。
- 不加新开关，不改 OS、版本的取值（照快照，造的时候取）。
- 不改协议的形状；`session.context`、`preset.list` 里数落在哪一项变了（第二步第 6、7 条），协议参考跟着写清。

### 验收（零模型请求）

1. 旧快照的会话请求、指纹逐字节不变（含载入、压缩以后）。
2. 新摆法：system 里没有这几句，`host`、`permission_rule` 各恰好一块；无工具的会话只有版本那句。
3. 连续几步、同一个十分钟里的下一轮、跨十分钟：只追加该变的事实；第二步的请求是第一步的前缀延伸。
4. 权限 A→B→A、压缩以后切、撤销以后切，`previous` 照旧；`host`、`permission_rule` 在压缩、清空、撤销以后重带一次。
5. 伪造的同名标签（人的正文、模块注入的同名类别）压不住真的注入。
6. 「无功能」的新会话：system 空、除了人的原话只有 `channel` 那一句（拿不准的第 1 条）。
7. 三种驱动 system 空时不发占位。
8. 变异：新回归测试退回修复前要红（无功能为空、旧会话字节不变、搬出去的字不在 system 各一次）。
9. 登记簿、token 数更新，`cargo xtask prompts` 重新生成，`cargo xtask check` 全过；另跑 `cargo clippy --workspace --all-targets`、`cargo doc -D warnings`。

### 验收结果（2026-12-12，零模型请求）

| 验收 | 证据 |
|---|---|
| 旧快照字节不变 | `miyu-session` `old_layout::an_old_layout_session_keeps_its_system_and_gets_no_new_facts`（载入、两轮：system 照老快照发、没有 `host`/`permission_rule`、第二轮 `first_difference` 是空）；`miyu-policy` `compose::tests::the_new_layout_follows_the_tools_and_the_switches`（旧摆法不写 `layout`、`host`、`permission_rule`，读回来写出去一字不差）；`miyu-assemble` 探针存档（旧摆法）一个字节没动、全过 |
| 新摆法各一块 | `old_layout::a_new_session_carries_the_core_lines_once_as_facts`；`spawn::only_local_sessions_below_the_depth_limit_can_spawn`（主会话、子代理）；`preset_env`（全开、关掉）；`compose::tests::the_new_layout_*` |
| 先后、去重、压缩、撤销、伪造 | `facts::tests::host::*` 五条；`scenario::host_facts::*` 两条（回合中途压缩以后下一次主请求就补上，排在检查点后面） |
| 无功能为空 | `miyu-endpoint` `preset_nothing::nothing_on_sends_only_the_user_s_words`（system 空、一条 user：`channel` 一句和人的话） |
| system 空时不发占位 | 已有的 `openai_chat::an_empty_system_is_not_sent`、`openai_responses::an_empty_system_prompt_is_left_out`、`anthropic::the_system_prompt_is_one_text_block_and_an_empty_one_is_left_out` |
| 变异 | 版本那句不看 `env-harness` → `preset_nothing` 两条红；去掉旧摆法「只有 system 变了不换」 → `an_old_layout_session…` 红；新摆法也拼进 system → `a_new_session_carries…` 红；三次还原后刷新了文件时间 |
| 门禁 | `cargo xtask check` 十三项全 ✓（含 clippy `--all-targets`、`cargo doc -D warnings`、行数） |

| 第二步：几段说明出 system | `statics::tests::*`（新摆法不进 system、先后、关闭那一句；旧摆法照旧拼）；`facts::tests::host::notes_sit_between_the_host_and_the_env_in_their_order`、`a_note_goes_empty_changed_back_and_off_once`、`switching_policies_says_what_changed_at_once`；`skills_changed` 两条（变了只发一次、关了说 none、全由内核发，回合尾巴一块不交）；`knowledge_tools`、`show_line`、`spawn::depth` 照事实改 |
| 跨十分钟 | `facts::tests::host::crossing_ten_minutes_resends_only_the_env` |
| 第二步的变异 | 伪造标签照任何来源比 → `forged_tags_do_not_hold_back_the_real_ones` 红；包过外壳的认不出 → `a_note_goes_empty…` 红；clicall 新摆法也拼进 system → `spawn::depth` 红；技能变了不换快照 → `skills_changed` 两条红；还原后刷新了文件时间 |

查出来的一处：旧摆法的会话载入以后第一轮会照现在的料重拼一份快照，拼出来的 system 少了本机文件的路径那一句、版本也可能变了，原来的判断（「只有 system 不一样」照样换）会换一次快照、断一次缓存。补了：旧摆法的、没人改什么、只有 system 不一样的不换（`actor/persona.rs`）。

### 风险

- 新会话的第一条 user 多了两块（约 60 token），压缩以后重带：system 少了同样多，压完的总量不变。
- 写快照的人多认一格 `layout`：没写的读成 0，以前的程序读到写了的会话照 `serde` 的规矩忽略它、按旧摆法拼不出来，只影响回退到旧版核心的情形。
