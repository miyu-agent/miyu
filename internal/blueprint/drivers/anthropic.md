## Anthropic 的消息接口

状态：2026-10-02 起草，2026-10-03 主会话审过（改了第 2 处打点的说法、思考强度第 1 条、加了「保留思考的校验」；拍板的两题都定了，见「起草时定的」第 17、18 条）。施工 8-12 做完了（2026-10-03，项目主人验收通过；真模型在 DeepSeek 的兼容接口上实测过，缓存打点命中、保留思考的校验待官方 key，见施工单）：这一页照做好的样子写，施工时定的记在「施工时定的」。施工 AN-1（2026-12-17）：发回去的思考被当成绑在别的对话上拒了的，认出来、去掉重发一次（「出错分类」）。

### 是什么

驱动家族 `anthropic`：把统一的请求（`kernel/request.md`）编码成 Anthropic 消息接口 `/messages` 的请求字节，带上显式的缓存打点，把回来的 SSE 流解成内核的四种增量，出了错分成几类。Anthropic 官方、opencode Zen 上的 Claude 和几个走这种写法的模型（目录里 `provider.npm` 是 `@ai-sdk/anthropic` 的）说这一种。和 `openai-chat` 一样，三样都是纯函数，同样的输入字节一样；真正发请求的是 HTTP 执行器（`http.md`）。

这一家的缓存是契约型（`08-上下文投影.md` 第六节）：写进缓存要另付钱，不打点就不缓存。所以这一页最要紧的是「缓存打点」那一节。

### 在哪

| 代码 | 管什么 |
|---|---|
| `crates/miyu-drivers/src/anthropic.rs` | 家族名、路径、版本、顶层怎么写、输出上限、打点怎么接、要哪些 blob、`unmarked`（只在 `testkit`）、认不认思考被拒（`bound`，施工 AN-1） |
| `crates/miyu-drivers/src/driver.rs` | `Anthropic` 和它的 `impl Driver`、`impl Decode` |
| `crates/miyu-drivers/src/anthropic/messages.rs` | 每条消息怎么写：块、合并相邻同角色的、工具调用和结果、思考块回传 |
| `crates/miyu-drivers/src/anthropic/marks.rs` | 缓存打点放在哪几块 |
| `crates/miyu-drivers/src/anthropic/effort.rs` | 思考强度换成 `thinking`、`output_config` |
| `crates/miyu-drivers/src/anthropic/wire.rs` | 线上的 JSON 结构 |
| `crates/miyu-drivers/src/anthropic/decode.rs` | 解码：事件、块、签名、`stop_reason`、流里的错 |
| `crates/miyu-drivers/src/anthropic/hosted.rs` | 服务端工具（施工 HT-5）：结果的字、私有数据 `{"use","result"}` 怎么拼、上限 `PRIVATE_BYTES`，编码时读不读得懂、写回哪两块 |
| `crates/miyu-drivers/src/anthropic/usage.rs` | 用量归成四项 |
| `crates/miyu-drivers/src/anthropic/models.rs` | 列模型：`GET /models?limit=1000` 读出模型名和窗口 |
| `crates/miyu-drivers/src/media.rs` | 图片、文件发不了时换成的字（占位、替它看的图、文本文件、带名字的图片的标签）、要哪些 blob：从 `openai_chat/messages.rs`、`openai_chat.rs` 挪出来，几个驱动共用，openai-chat 的样本一个字节不变 |
| `crates/miyu-drivers/src/sse.rs`、`classify.rs`、`texts.rs`、`text_file.rs`、`base64.rs` | 和 openai-chat 共用（`drivers/openai-chat.md`） |

每个文件不超过 500 行。

### 对外的样子

**`Anthropic`** 实现 `Driver`（`crates/miyu-drivers/src/driver.rs`），执行器照它调，和 `OpenAiChat` 一样由路由挑好端点以后造（`route/base.rs`）：

| 方法 | 做什么 |
|---|---|
| `family()` | `anthropic` |
| `blobs_needed(请求, Call)` | 同 openai-chat 第 11 条：user、tool 消息里的图片（能看图时）、每一个文件 |
| `encode(请求, Call, blob)` | 编码，交回 `Encoded`：`path` 是 `/messages`；`messages` 是 `messages` 数组里每条线上的消息的位置（system 不在里面，不算） |
| `blobs_whole`、`fragments` | 同 openai-chat（施工 V-38）：照原样发的图片、PDF 只要大小、base64 记成一段 `Fragment::Base64`，发的时候才读出来编；`encode` 是它拼起来的整份字节 |
| `fragments_memo` | 同 openai-chat（施工 V-42，`openai-chat.md`「留着编好的历史」）：一条消息留角色和一块块（不带打点），合并相邻同角色、缓存打点每次照这一次的位置现排；system、工具面照字比，打点照这一次的补 |
| `decoder()` | 一次响应一个解码器，`feed`、`done`、`finished`、`finish` 的意思同 openai-chat |
| `classify(Failure)` | 出错分类，共用 `classify::classify`，另认思考被拒（`Classified::bound`，施工 AN-1；见「出错分类」） |
| `auth(key)` | `x-api-key: <key>`、`anthropic-version: 2023-06-01`，照这个先后。没有 key 的不问它，版本头也不带 |
| `models_path()` | `/models?limit=1000` |
| `parse_models(字节)` | 读 `{"data":[{"id":…,"max_input_tokens":…},…],"has_more":…}`：`id` 是模型名，窗口是 `max_input_tokens`（不是正整数的当没报）；名字不是字、是空的跳过。`has_more` 不看：一页 1000 个，官方的模型远没有这么多。不是 JSON、没有 `data` 数组的报 `model list not readable: …` |

`Anthropic::new(DriverTexts)`：只有占位的几句，没有开关。这一家的写法只有一套，不像 openai-chat 要照供应商分。

**`Call`** 照旧（`drivers/openai-chat.md`）。`max_output` 这一家一定要写，路由替它填（「怎么走：编码」第 1 条）。

常量：`FAMILY` = `anthropic`，`PATH` = `/messages`，`VERSION` = `2023-06-01`，`FALLBACK_MAX_TOKENS` = 8192。

### 怎么走：编码

1. **顶层**，照这个先后，别的字段一概不发：`model`、`max_tokens`、`system`（第 2 条）、`tools`（第 8 条）、`messages`、`"stream":true`、温度（「温度」一节，`Call.temperature` 有、思考没开着才写，施工 8-22）、思考强度（「思考强度」一节：`thinking`、`output_config`，有才写）。紧凑的 JSON，结构体照声明的先后写，参数格式原样照抄。
   - `max_tokens`：`Call.max_output`；没有的写 `FALLBACK_MAX_TOKENS`。路由替这一家填 `Call.max_output`：一次性入口写了的照它，没写的照真发的那个模型资料的最大输出（`models.md`「模型的资料」）；资料也没有的才轮到 8192。openai-chat 照旧不填。
   - 不发：`metadata`、`temperature`、`tool_choice`（默认就是 `auto`）、`stop_sequences`、顶层的 `cache_control`（自动缓存，见「缓存打点」第 6 条）、任何 `anthropic-beta` 头。
2. **system**：`[{"type":"text","text":<system>}]`，写成一块的数组，好打点。空的不发这一格。
3. **消息先合并**：统一的请求里的 user、tool 都写成线上的 `user`，assistant 写成 `assistant`。相邻两条线上的角色一样的，合成一条：后一条的块接在前一条后面。一串 tool 消息因此合成一条 user（这一家要一次调用的结果都在同一条里），tool 后面跟着的 user（上一次没等到回复，后来的话）也合进去，接在结果后面。一块都没有的消息不发（这一家不收空的 `content`），它前后两条要是同一个角色也照上面合。
4. **user** 的块，一块一块写，不拼：
   - 字：`{"type":"text","text":…}`，原样，不补换行（事实块自己带着换行）。空的一块不写：这一家不收空字。
   - 图片：`Call.inputs.images` 是真的、媒体类型是 `image/jpeg`、`image/png`、`image/gif`、`image/webp` 之一的，写 `{"type":"image","source":{"type":"base64","media_type":…,"data":…}}`；别的照 openai-chat 第 9 条换成字（占位、替它看的图的转述、带名字的占位），一段字写成一块 `text`。带名字的图片前后的标签各是一块 `text`。
   - 文件：照 openai-chat 第 9 条的先后。能读 PDF 的写 `{"type":"document","source":{"type":"base64","media_type":"application/pdf","data":…},"title":<文件名>}`；文本文件照字（开头、内容、收尾三段接成一块 `text`）；别的写占位。只有路径的附件（施工 AT-1）照 openai-chat 第 9 条写成一句，一块 `text`。
   - 思考、工具调用、不认识的块不写。
5. **assistant** 的块，照原来的先后：
   - 正文：一块一块写 `text`，空的不写。
   - 思考：私有数据是这个驱动的，里面有 `signature` 的写 `{"type":"thinking","thinking":<字>,"signature":<签名>}`（字是空的也写：这一家默认不给思考的字，只给签名）；里面有 `redacted` 的写 `{"type":"redacted_thinking","data":<它>}`。别家的、没有私有数据的、只有字没有签名的（说到一半断了的）不写：发回去没签名的思考，这一家报 400。被拒过、记下不再回传的那一段（「出错分类」第 2 条，施工 AN-1）组装时已经去掉了私有数据，照「没有私有数据的」不写。
   - 工具调用：`{"type":"tool_use","id":…,"name":…,"input":…}`。`id`：私有数据是这个驱动的、里面有字符串 `id` 的用它；没有的用内核分的 `call_<序号>_<第几个>`（别家的编号不用：可能带这一家不收的字）。`input`：参数原文是一个 JSON 对象的一个字节不改，别的写 `{}`。
   - 供应商侧工具：私有数据是这个驱动的、是 `{"use":{…},"result":{…}}`（两格都是 JSON 对象）的，在它原来的位置照原样写回两块，先 `use` 后 `result`，一个字节不改（施工 HT-5，「解码」第 6 条；结果里加密的内容缺了、改了这一家报 400）。别的（别家的、没带私有数据的、私有数据读不懂的）在它原来的位置写成一块 `text`，和前后的正文各是各的块，不拼；那一段字照 openai-chat 第 4 条（`DriverTexts::hosted_tool`，施工 HT-2），末尾不带换行（这一家不收以空白结尾的最后一条 assistant）。写回的两块是普通的内容块：照常合并、能打点（留着编和整份编逐字节相同，施工 V-42）。
   - 图片、文件、不认识的块不写。
6. **tool**：`{"type":"tool_result","tool_use_id":…,"content":[…],"is_error":true}`，`is_error` 只在统一的请求里 `error` 是真的时候写。
   - `tool_use_id` 和对应那次调用的 `id` 一样。
   - `content` 里一块一块照 user 的写法：字、图片、PDF 都放在结果里面，不挪到后面（这一家的结果收图；收 PDF 要实测确认，见「要实测确认的」）。所以 openai-chat 的 `tool-attachments.txt`、`tool-attachments-only.txt` 这一家用不上。
   - 一块都没有的，写一块 `no-output.txt` 那一句。
7. **接着写**：不会。这一家 4.6 起的模型不收结尾是 assistant 的请求（prefill），开着思考的也不收。带着 `continuation` 记号的请求照原样发，靠被打断的那一句提示（`05-内核接口.md` 第七节）。
8. **工具面**：`[{"name":…,"description":…,"input_schema":<参数格式原样>}]`，照统一的请求的先后。工具面是空的、历史里也没有工具调用的，不发 `tools`；历史里有调用的，发 `[]`（要实测确认这一家收不收）。
9. **替它看的图**：同 openai-chat 第 9 条。看不了图的，有转述、快照里有那三句标签的写成标签、转述、收尾一块 `text`；看得了图的不看 `described`。
10. **`Encoded.messages`**：合并以后每条线上的消息在 `body` 里的起止。

### 缓存打点

规则只有一条来源：前缀即契约。同一个会话里，相邻两次请求的 tools、system、已经发过的每一条消息逐字节一样，打点只告诉这一家「到这里存一份」。

1. **打几处，打在哪**，照这个先后算，同一块只打一次，最多 4 处：
   1. **工具和 system 的末尾**：system 那一块；system 是空的打在最后一件工具上；两样都没有的不打。
   2. **稳定区的末尾**：统一的请求 `stable` 大于 0 的，前 `stable` 条消息（示范对话）写出的最后一块。合并以后一条线上的消息可能装着几条统一的消息，空的消息不写块，所以照写出的块算，不照第几条线上的消息算。`stable` 是 0 的不打（和第 1 处是同一个位置）。
   3. **上一次请求的末尾**：稳定区以后最后一条 assistant 前面那一条线上消息的最后一块。稳定区以后没有 assistant 的（会话的第一次请求）不打。
   4. **这一次请求的末尾**：最后一条线上消息的最后一块。最后一块是 `session.respond` 带的那一句的（施工 RT-1，`kernel/request.md`「组装」第 8 条），打在它前面那一块上：那一句下一步就没有了，存到它前面的那一份下一步第 3 处正好接上；它单独成了一条的，打在上一条的末尾。
2. **打在哪一块**：那一条消息里最后一个能打的块：`text`、`image`、`document`、`tool_use`、`tool_result`。思考块（`thinking`、`redacted_thinking`）不能打，往前找；整条都没有能打的，这一处不打。
3. **怎么写**：块的最后一格加 `"cache_control":{"type":"ephemeral"}`，5 分钟的。一份请求里打点的写法只有这一种。
4. **为什么是这四处**：第 1、2 处是会话里不变的前缀，策略不变就一直读得到；第 4 处让下一次请求从这里读；第 3 处是保险：这一家每个打点最多往回找 20 块，这一次新加的块超过 20 块（一长串事实、很多张图）时，第 4 处找不到上一次存的那一份，第 3 处正好落在上一次存的地方，照样读到。一串连着的 `tool_use`、一串连着的 `tool_result` 在这一家只算一块。
5. **打点会挪，不算改写**：第 3、4 处每次请求往后挪，上一次打过的块这一次可能没有了打点。缓存的键不含打点，前缀照样命中。查线上的前缀延伸时（请求形状探针、随机日志，`crates/miyu-assemble/tests/support`）先去掉打点再比：`anthropic::unmarked(&Encoded)` 去掉每一处 `,"cache_control":{"type":"ephemeral"}`、重算每条消息的位置，只在 `testkit` 开关打开时编进去。这一串字在 JSON 的字符串里出现不了（引号都转义了）。
6. **不用自动缓存**（顶层的 `cache_control`）：它只放一处，位置由服务端定；显式的四处我们自己定、样本里看得见。有的兼容接口不认顶层那一格。
7. **怎么让同一个会话相邻两次请求的前缀逐字节一样**：
   - 统一的请求本身只追加（内核不变量，`08-上下文投影.md` 第七节）；编码是纯函数，字段先后固定，紧凑 JSON，工具的参数格式、调用的参数原文一个字节不改。
   - 工具调用的编号用私有数据里存的原值，思考块连同签名原样回传：同样的历史出同样的字节。
   - 不发会变的东西：时间、随机数、请求编号都不进请求；`metadata.user_id` 不发。
   - 合并相邻同角色的只看统一的请求，同样的消息合出同样的字节。上一次的最后一条 user 这一次又接了几块的（上一次没等到回复），只在那一条后面接着长，前面的块不动。
   - 思考强度、`max_tokens` 照这一轮冻结的配置和模型资料，一轮里不变。`max_tokens` 不在缓存的键里，变了也不掉。
8. **前缀会在哪里断**，都是有原因的，不另记：
   - 工具面、system 变了（策略在回合开始时换，`02-内核.md` K3）：整个缓存重来。
   - 换了模型（缓存按模型分）、换了 key 而它在别的 workspace：整个重来。池钉住、key 钉在会话上（`models.md` 第一条第 6 条、第三条）就是为了少遇到它。
   - 思考强度变了（换档、开关）：对话部分重来，有的模型连工具、system 也重来。强度只在回合开始照配置变，是人自己改的，认这一次的钱（`models.md`「驱动要守的约定」第 13 条）。
   - 对话里第一次出现图片的那一次：照官方文档，图片「有没有」会让对话部分的缓存重来一次，以后照常。要实测确认。
   - Opus 4.5、Sonnet 4.6 以前的模型和 Haiku 4.5 开着思考时，新一轮人说话会让服务端剥掉上一轮的思考块，从那里往后不命中。这是服务端的行为，请求字节没变。
   - 压缩、撤销：统一的请求这一层就登记了的改写（`08-上下文投影.md` 第七节）。
   - 前缀不够长（随模型，512 到 4096 token）的不缓存，也不报错。
9. **守着它**：样本 `cache-marks*.json` 逐字节比；请求形状探针多一张 Anthropic 的脸（`internal/designs/samples/probe/terminal/anthropic/`），每一次请求去掉打点以后是上一次的前缀延伸；合并前真模型实测命中（「真模型实测」）。

### 思考强度

照 `models.md`「驱动要守的约定」第 13 条和「怎么走」第十一条。

| `Call.effort` | 写法（接在请求最后） |
|---|---|
| 没有 | 什么都不加，照供应商的默认：Opus 5 这一代默认会思考，4.7、4.8 默认不思考 |
| 档位（目录里的 `low`、`medium`、`high`、`xhigh`、`max`） | `"thinking":{"type":"adaptive","display":"summarized"}`，`"output_config":{"effort":"<档位>"}` |
| `off` | `"thinking":{"type":"disabled"}` |
| `on` | `"thinking":{"type":"adaptive","display":"summarized"}` |

1. **开关是接口自带的**：`thinking` 写 `disabled` 就是关。目录里标了开关的只有 Sonnet 5；Opus 5.5、Sonnet 5.5、Fable 收 `disabled` 报 400，它们目录里没有开关，不会多出 `off`（2026-10-03 审图时照官方文档查的）。所以这一家不用档案写 `compat.toggle`，目录有 `toggle` 的模型（例如 Sonnet 5）就多一档 `off`；只有开关、没有档位的是 `off`、`on`。这要改 `miyu_models` 认开关的地方：openai-chat 照档案的 `compat.toggle`，anthropic 自带，openai-responses 没有（「要跟着改的别的页」）。
2. **`display`**：Opus 4.7 起默认不给思考的字（`omitted`），只给签名。写了思考的就写 `summarized`，头上看得到思考的摘要。不多花钱：思考照样算钱，`display` 只管给不给看。
3. **思考预算**（`budget_tokens`）：不读、不写（`models.md`「还没有的」）。只有预算的模型（Haiku 4.5、Sonnet 4.5）目录里没有档位，请求里不带思考。
4. **思考块怎么回传**：见「编码」第 5 条。同一家的原样带签名回传，每一轮都带，不剥；别家的、没签名的丢掉；被拒过、记下不再回传的那一段不带（「出错分类」第 2 条，施工 AN-1）。工具循环里最后那条 assistant 开着思考时一定以思考块开头，原样回传就满足。
5. **换了思考设置**：前面对话的缓存作废（「缓存打点」第 8 条）。

### 温度

施工 8-22（`models.md`「驱动要守的约定」第 14 条、「怎么走」第十四条）。

1. `Call.temperature` 有的写 `"temperature":<数>`，最短的十进制（`0.7`、`1`），接在 `"stream":true` 后面、思考强度前面。路由交来的已经查过不超过 1（这个接口只收 0 到 1）。
2. 这一次的强度是档位或 `on`（思考开着）的不写：开着思考只能用默认的温度，带了别的整个请求被拒。`off`、没有的照写（`anthropic/effort.rs` 的 `temperature`）。
3. 没有的一个字节都不加。

### 怎么走：解码

SSE 分帧共用 `sse.rs`（`drivers/openai-chat.md`「解码」）。一条事件照名字（`event`），没有名字的照 `data` 里的 `type`：

1. 已经出了错、或者见到了 `message_stop`，以后的都不理，`done()` 是真。
2. `data` 解成 JSON；解不开的照 openai-chat：流完了才冲刷出来的那一条算 `retryable`「流断在半段 JSON 上」，别的算 `bad_stream`「流里有一段不是 JSON」。
3. 照事件：

| 事件 | 怎么办 |
|---|---|
| `message_start` | `message.usage` 记下（「用量」） |
| `content_block_start` | 照 `content_block.type` 开一块，见下表；服务端工具的结果块交给它那一块（第 6 条）；别的种类不理，这一块以后的增量也不理 |
| `content_block_delta` | `text_delta` 的 `text`、`thinking_delta` 的 `thinking`、`input_json_delta` 的 `partial_json`：这一块的 `Text`。`signature_delta` 的 `signature`：这一块的私有数据。别的（`citations_delta`）不理 |
| `content_block_stop` | 不理：块在收尾时一起收（服务端工具的块在结果来时收，第 6 条） |
| `message_delta` | `delta.stop_reason` 不是空的记下，`finished()` 从此是真；`usage` 里有的项盖掉记下的 |
| `message_stop` | 说完了 |
| `ping` | 不理 |
| `error` | 出错，照「出错分类」分，用的是 `Failure::stream(data)` |
| 别的 | 不理 |

| `content_block.type` | 开的块 |
|---|---|
| `text` | 正文；`text` 不是空的，接着交一段 `Text` |
| `thinking` | 思考；`thinking` 不是空的接着交 `Text`；`signature` 不是空的，交私有数据 |
| `redacted_thinking` | 思考，没有字；私有数据 `{"driver":"anthropic","data":{"redacted":<data>}}` |
| `tool_use` | 工具调用 `ToolCall { name }`；私有数据 `{"driver":"anthropic","data":{"id":<id>}}`。`input` 在这里是空对象，不理，参数从 `input_json_delta` 来 |
| `server_tool_use` | 供应商侧工具 `HostedTool { name }`（施工 HT-5），名字照 `name` 原样；参数照工具调用从 `input_json_delta` 来。记下 `id` 和这一块的每一格，私有数据等结果来了才交（第 6 条） |
| 以 `_tool_result` 结尾、带 `tool_use_id` 的（`web_search_tool_result`、`web_fetch_tool_result`，以后别的同形状的也算） | 不开块（第 6 条） |

4. 块照第一次出现的先后编号，从 0 数起，不认的块、服务端工具的结果块不占编号。线上的 `index` 只拿来找是哪一块。
5. 思考的私有数据是 `{"driver":"anthropic","data":{"signature":<签名>}}`，一块一份（内核的规矩，累积器一块只收一份）：签名来了才交，来两次的只认第一次（不会发生）。断在思考里的，这一块没有签名，编码时丢掉（「编码」第 5 条）。同一个线上 `index` 的 `content_block_start` 来第二次的不理。
6. **服务端工具**（施工 HT-5，设计 `71-供应商侧工具.md` 第四节）：这一家自己跑的 `web_search`、`web_fetch` 这类，线上是 `server_tool_use` 一块、结果一块（结果整块都在 `content_block_start` 里，没有增量），并成内核的一块供应商侧工具：
   1. `server_tool_use` 的 `content_block_stop` 不收块：等结果。
   2. 结果块照 `tool_use_id` 找这一次响应里开着、还没收到结果的那块（几块并行的各对各的），接着交这一块的结果（`Outcome`）、私有数据（`Private`，有才交）、收块（`End`），收了的以后的增量不理、收尾时不再收。找不到的（上一次响应里开的、编号对不上的）不理。
   3. 结果的字（`outcome.text`，给人、给别家模型看的）：`web_search_tool_result` 的 `content` 是数组的，一条结果一行 `<title> - <url>`，没有结果的是空的字；`web_fetch_tool_result` 成了的（`content.type` 是 `web_fetch_result`）写 `<url>`、有标题的下一行 `<title>`、空一行、正文（`content.content.source` 是文本的取它的 `data`，别的不放内容，写 `(<media_type>)`）；这两种 `content.type` 以 `_error` 结尾的，`failed` 真，字是 `error_code`。别的种类、这两种认不出的形状，字是 `content` 的 JSON 原文；`content.type` 以 `_error` 结尾的 `failed` 真。前两种的字里不放 `encrypted_content`、base64 的内容。
   4. 私有数据 `{"driver":"anthropic","data":{"use":<…>,"result":<…>}}`：`result` 是结果块（流里 `content_block` 那一格）的原文，一个字节不改；`use` 是 `server_tool_use` 起始块的每一格照原来的先后，值是原文，`input` 换成收全的参数原文（前后的空白不算；一段参数都没收到的照起始块里的 `input`，起始块也没有的写 `{}`；起始块没有 `input` 这一格的接在最后）。参数不是合法 JSON 的、整份 `data` 超过 1 MiB（`PRIVATE_BYTES`）的不交私有数据，结果照交：日志里不存几兆的网页、PDF，这一块以后照 HT-2 写成字。
   5. 流完了还没等到结果的（被打断、`pause_turn`、和核心的工具同一批并行调用时供应商还没跑）：照常收块（出了错的照第 2 条「收尾」不收），没有结果、没有私有数据。
   6. 正文块的 `citations`（`citations_delta`）照旧不理。

**收尾**（`finish`）：

1. 流里记下的错优先；没有的照 `stop_reason` 判：

| 情形 | 结果 |
|---|---|
| `end_turn`、`tool_use`、`stop_sequence`、`max_tokens`、`model_context_window_exceeded` | 正常说完 |
| `refusal` | `content_policy`，原话 `stop_reason: refusal` |
| 别的（`pause_turn` 只在服务端工具时有，我们不用） | `other`，原话 `stop_reason: <它>` |
| 没有 `stop_reason`，见到了 `message_stop` | 正常说完 |
| 两样都没见到 | `retryable`，「流断了：没等到 stop_reason，也没等到 message_stop」 |

2. 正常说完的，开始了的块照编号一块块 `End`（服务端工具收到结果时已经收了的不再收，「解码」第 6 条）；`stop_reason` 是 `max_tokens`、`model_context_window_exceeded` 的，收完再交一段 `Truncated`（写到了输出上限，施工 3-10，`kernel/session.md`「写到输出上限」）。出了错的不收。
3. 用量取记下的那一份。

**用量**，归成内核的四项（`message_start` 的 `message.usage` 先记，`message_delta` 的 `usage` 里有哪项盖哪项）：

| 项 | 取哪里 |
|---|---|
| 命中缓存 `cache_read` | `cache_read_input_tokens`，没有是 0 |
| 写进缓存 `cache_write` | `cache_creation_input_tokens`，没有是 0 |
| 没命中 `uncached` | `input_tokens`：这一家报的就是没命中的那一截，不用减 |
| 输出 `output` | `output_tokens`（含思考） |

没有 `input_tokens` 的不算用量；只认非负整数。思考占了多少这一家不另报，`reasoning` 不写（施工 2-3 再补）。

### 怎么走：出错分类

共用 `classify::classify`（`drivers/openai-chat.md`「出错分类」）：这一家的错误体 `{"type":"error","error":{"type":…,"message":…}}`，类型读 `error.type`，原话读 `error.message`，都对得上。超长的说法清单加一句 `exceed context limit`（老模型输入加 `max_tokens` 超了窗口时这样说），两家共用。

| 状态、类型 | 分类 | 来自共用表的哪一条 |
|---|---|---|
| 400 `invalid_request_error`，`prompt is too long: <M> tokens > <N> maximum` | `context_too_long`，交出超了多少、上限 N | 超长的说法；「超了多少」「报了的上限」已经认这种写法 |
| 400 `invalid_request_error`，`… exceed context limit: …` | `context_too_long`（超了多少、上限不解析） | 新加的那一句 |
| 400 `invalid_request_error`，`Output blocked by content filtering policy` | `content_policy` | 内容策略的说法 |
| 400 `invalid_request_error`，`… At least one of the image dimensions exceed max allowed size for many-image requests: 3000 pixels`（图超过 20 张时有一张一边超过 3000）、`… exceed max allowed size: 8000 pixels`、`… image exceeds 5 MB maximum: …` | `image_too_large`（施工 IMG-1） | 图片太大的说法 |
| 400 `invalid_request_error`，原话里有 `The block is bound to a different conversation.`（施工 AN-1） | `other`，另交 `bound`：内核去掉发回去的思考重发一次 | 只有这一家认（下面第 1 条） |
| 400 别的 | `other` | |
| 401 `authentication_error`、403 `permission_error` | `auth` | 401、403 |
| 402 `billing_error` | `quota`（施工 Q-4 中从 `auth` 里分出来） | 402 |
| 404 `not_found_error` | `other` | |
| 413 `request_too_large` | `context_too_long` | 413 |
| 429 `rate_limit_error` | `rate_limited`，要等多久照 `retry-after` | 429 |
| 500 `api_error`、529 `overloaded_error` | `retryable` | 500 起 |
| 流里的 `error` 事件（例如 `overloaded_error`） | 没有状态：大多 `retryable` | 没有状态 |

`x-should-retry` 头这一家也发，照共用表。

**思考被拒**（施工 AN-1，2026-12-17 主会话定）：Claude 5 这一代（Fable 5.1、5.2，Mythos 5.1、5.2，Opus 5.5，Sonnet 5.5，Haiku 5.5）的思考块签名绑着产生它时的前缀（system、工具面、它前面的每条消息、模型、账号）。发回去的思考块前面被改过的，整个请求 400，原话形如 ``messages.1.content.0: Invalid `signature` in `thinking` block. The block is bound to a different conversation. Remove the block, or set `thinking.block_binding.prefix_mismatch_behavior` to "drop_block".``（后面可能再跟一句说 `anthropic-beta` 头的）。我们会改前缀的地方：压缩留尾巴（尾巴里的思考块绑着压缩前的历史），回合开始换了工具面或 system（人格、预设、软件包、知识库变了），换模型、池换人（私有数据只记驱动家族）。

1. **认法**：`Anthropic::classify` 照共用表分完，HTTP 状态是 400、响应体里有 `The block is bound to a different conversation.` 这一句的，`Classified::bound` 是真（`anthropic::bound`）。官方文档说只认这一句；前面的 `messages.N.content.M` 是合并以后线上第一块出问题的位置，不用。分类照旧 `other`，不换端点、不记冷却。没有这一句的 `Invalid signature in thinking block`（签名被改过）不认，照 `other`。别的驱动不认，`classify::classify` 交的 `bound` 总是假。流里报的错（没有状态）不认。
2. **怎么办**：路由把 `bound` 连同驱动家族交给内核（`ModelEnded` 的 `bound`）。这次请求真发回过这一家的思考块的，内核在那一条 `model.called` 记 `thinking_dropped`、回到准备好，落了盘照有效历史再组装一次：这一家的、在这次请求看到的第 `seen` 条及以前产生的思考组装时去掉私有数据，这里就不写（「编码」第 5 条），别的块一个字节不变（`kernel/session.md`「思考被拒，去掉重发」）。不等、不数进出错再来的 5 次、不算一步、不算换端点；重发的那一次一块这一家的思考都没有，再被拒就照 `other` 收场，不会转圈。以后这个会话每次请求，包括重启、分叉以后，那些位置的字节和重发的那一次一样；这以后产生的思考照常回传（它们绑着新的前缀）。每压一次缩都可能再撞一次，记下的点只往前走（`kernel/history.md`「不再回传的思考」）。
3. **哪些请求**：主请求、当场压的摘要请求。提前压好的摘要（辅助请求）被拒照现在的办法收场，到线时当场压，当场压的会重发。回顾、起标题、一次性入口（`model.call`、替它看图、记忆抽取）的请求里只有字，没有带签名的思考，撞不上。
4. **不做的**：beta 头的 `thinking.block_binding.prefix_mismatch_behavior: "drop_block"`（中转会去掉 beta 头，它还要 adaptive 思考）；先比 system、工具面主动去掉（第三方的兼容接口，例如 DeepSeek 的，不查这个，有的还要求工具循环里回传思考）。

### 样子

**线上的请求**，样本在 `internal/designs/samples/drivers/anthropic/`，一种写法一个文件，是请求字节加一个换行：

| 样本 | 哪种写法 |
|---|---|
| `plain-text.json` | 只有文字，没有工具；`max_tokens` 照 `Call` |
| `max-tokens-fallback.json` | `Call.max_output` 没有，写 8192 |
| `cache-marks.json` | 工具、system、两条示范对话、一轮工具循环：四处打点各在哪 |
| `cache-marks-first.json` | 会话的第一次请求：没有第 3 处 |
| `cache-marks-no-system.json` | system 是空的，第 1 处打在最后一件工具上；`stable` 是 0，没有第 2 处 |
| `tool-calls.json` | 自己家的编号、内核的编号、别家的编号换成内核的、坏的参数写 `{}`、`is_error`、没有输出的占位 |
| `merged.json` | 一串 tool 合成一条 user；tool 后面跟着的 user 合进去；空消息不发 |
| `thinking.json` | 带签名的、只有签名没有字的、`redacted_thinking`、断了没签名的丢掉、别家的丢掉 |
| `media.json`、`media-omitted.json` | 图片、PDF（带 `title`）；不能收的、媒体类型不对的换成占位 |
| `tool-media.json` | 工具结果里的图、PDF 放在 `tool_result` 里面 |
| `text-files.json`、`image-names.json`、`image-descriptions.json` | 同 openai-chat 那几份，写成这一家的块 |
| `empty-tools.json` | 工具面是空的、历史里有调用：`"tools":[]` |
| `effort-level.json`、`effort-off.json`、`effort-on.json` | 思考强度三种写法，接在最后 |
| `hosted-tool.json` | 没带这一家私有数据的供应商侧工具写成的字（施工 HT-2） |
| `server-tool.json` | 流 `server-tool-search` 解出来、拼好再编回去：`server_tool_use`、`web_search_tool_result` 两块原样写回，前后的正文照旧（施工 HT-5） |

探针的每一次请求编码以后的样子：`internal/designs/samples/probe/terminal/anthropic/`（模型 `claude-opus-5`，`max_tokens` 8192，没有思考强度）。

**流**，样本在同一目录的 `streams/` 下，`.sse` 进去、`.txt` 解出来：`text`、`thinking-signature`、`thinking-omitted`（字是空的、只有签名）、`redacted-thinking`、`tool-use-fragments`、`usage-in-delta`、`refusal`、`max-tokens`、`stream-error`、`ping-and-unknown`、`cut-off`、`cut-in-thinking`、`bad-json`、`stop-without-message-stop`；服务端工具（施工 HT-5）：`server-tool-search`（正文、参数分两段的搜索、两条结果、正文，结果块不占号）、`server-tool-empty`（没有结果）、`server-tool-search-error`（`max_uses_exceeded`）、`server-tool-fetch`（文本、PDF、出错各一次）、`server-tool-unknown`（不认识的 `x_tool_result`、它的出错）、`server-tool-parallel`（两次并行、结果倒着来）、`server-tool-no-result`（和工具调用并行、`tool_use` 收尾，没等到结果）、`server-tool-pause`（`pause_turn`）、`server-tool-cut`（流断了）、`server-tool-unmatched`（对不上 `tool_use_id` 的结果块不理）。

**给模型看的几句**：没有新的。占位、文本文件、带名字的图片、替它看的图那几句照 `DriverTexts`（`drivers/openai-chat.md`「样子」）；`tool-attachments.txt`、`tool-attachments-only.txt` 这一家不用。

### 出错

报错是中文，给查问题的人看。

| 什么时候 | 分类 | 怎么说 |
|---|---|---|
| 编码要的 blob 执行器没交进来（有、却读不了的；存处里没有的执行器先换成了字，施工 BL-1，同 openai-chat 第 9 条） | `EncodeError::MissingBlob` | 同 openai-chat |
| 流里有一段解不开 | `bad_stream` | `流里有一段不是 JSON：<前 200 个字>` |
| 流完了才冲刷出来的一段解不开 | `retryable` | `流断在半段 JSON 上：<前 200 个字>` |
| 两样都没等到 | `retryable` | `流断了：没等到 stop_reason，也没等到 message_stop` |
| `stop_reason` 不对 | 见收尾那张表 | `stop_reason: <它>` |
| HTTP 出错、流里报错 | 见出错分类 | `HTTP <状态>: <原话>`，或者原话 |

### 守着它的

| 测试 | 守哪几条 |
|---|---|
| `crates/miyu-drivers/tests/anthropic.rs` | 只有文字；顶层的先后；`max_tokens` 两种来源；system 写成一块；工具面三种情形；合并相邻同角色的、空消息不发；工具调用编号、参数兜底、`is_error`、没有输出的占位；每条消息的位置 |
| `crates/miyu-drivers/tests/anthropic_marks.rs` | 四处打点各在哪；第一次请求、system 空、`stable` 是 0 的；思考块不打、往前找；同一块只打一次、最多 4 处；`unmarked` 去掉以后，一段随机的会话每次请求都是上一次的前缀延伸 |
| `crates/miyu-drivers/tests/anthropic_thinking.rs` | 思考块回传：带签名、只有签名、`redacted`、断了没签名的丢掉、别家的丢掉；思考强度四种写法，接在最后，没写的一个字节不加 |
| `crates/miyu-drivers/tests/anthropic_media.rs` | 图片、PDF、媒体类型不对的占位；工具结果里的图、PDF 在 `tool_result` 里；文本文件、带名字的图片、替它看的图和 openai-chat 一样换成字；缺 blob 报错 |
| `crates/miyu-drivers/tests/hosted_tool.rs`（施工 HT-2，三个驱动共用一份） | 供应商侧工具在它原来的位置写成那一段字，和样本 `hosted-tool.json` 一字不差；先后、转义、截在字的边界上、以前造的快照不写它（`drivers/openai-chat.md`「守着它的」） |
| `crates/miyu-drivers/tests/anthropic_streams.rs` | 流的样本（含服务端工具的十份）；从哪里切开喂都一样；累积器一条都不拒；解出来的编码回去：编号、签名原样；驱动的接口走一遍；`finished()` 在 `stop_reason` 到了以后才说是 |
| `crates/miyu-drivers/tests/anthropic_hosted.rs`（施工 HT-5） | 服务端工具：私有数据是 `use`、`result` 两块原文，拼好的块带着这一家的私有数据和结果；正好到 1 MiB 的交、多一个字节的不交而结果照交；参数坏了的不交；解一遍再编一遍两块和流里的一样（样本 `server-tool.json`）；别家的、读不懂的、不是对象的、没带的写成字；稳定区的打点落在结果块上 |
| `crates/miyu-drivers/tests/memo/`（施工 V-42） | 留着编和整份编逐字节相同：随机的供应商侧工具里有这一家能写回的私有数据 |
| `crates/miyu-drivers/src/anthropic/models/tests.rs` | 列模型：名字和窗口、坏的跳过、回应坏了说是模型列表 |
| `crates/miyu-drivers/src/classify/tests.rs` | 加：`exceed context limit` 算超长；这一家的错误体几类各一个例子 |
| `crates/miyu-drivers/tests/anthropic_bound.rs`（施工 AN-1） | 思考被拒：原话带不带 beta 头那一句、换一个位置都认，分类照旧 `other`；只说签名不对的、不是 400 的、流里报的、`openai-chat` 遇到同样的字不认 |
| `crates/miyu-session/tests/http_thinking.rs`、`thinking_log.rs`（施工 AN-1） | 思考被拒：这一轮正好两次请求，重发的那一次去掉思考块以后和被拒的那一次逐字节一样，`model.called` 记着；下一轮、重新载入以后照旧不带、新的照带；重发也被拒只报一次；没撞上的照原样带签名回传；手动压缩的摘要请求被拒一次重发成功，压完尾巴里的被拒一次也恢复；运行日志一行 `thinking dropped` |
| `crates/miyu-assemble/tests/probe.rs`、`random_logs.rs`、`tests/support` | 加 Anthropic 的脸：每个探针、每段随机日志的每一次请求编码以后去掉打点，是上一次的前缀延伸；主会话（`terminal`）的存档多 `anthropic/` |
| `crates/miyu-session/tests/route_anthropic.rs` | 路由照供应商的 `driver` 造驱动：发到 `/messages`、带 `x-api-key` 和版本头、不带 `Bearer`；输出上限照一次性入口写的、模型资料的、8192，openai-chat 照旧不写；思考强度照这一家的写法；回来的流照这一家解 |
| `crates/miyu-models/src/provider/tests.rs`、`facts/tests.rs` | `anthropic` 认得了；能不能关思考 openai-chat 照档案、anthropic 自带，目录有开关的模型多 `off`；要不要替它填输出上限 |
| `crates/miyu-core/src/models/tests.rs` | 出厂的档案有 `[providers.anthropic]` |

### 真模型实测

合并前主会话做，结果记进施工单：

1. **要什么**：一个 Anthropic 官方的 key（或者 opencode Zen 的 key，走 Zen 上的 Claude，收费）。这两样仓库里都没有，要项目主人给一个 key 或者端点。没有的时候能先做的：DeepSeek 的 Anthropic 兼容接口（地址写 `https://api.deepseek.com/anthropic/v1`，用现成的 DeepSeek key）测通编码、解码、工具、思考；它的缓存是自动的，不认打点，测不了第 3 条。
2. **怎么配**：`[providers.anthropic]` 写 `driver = "anthropic"`、地址 `https://api.anthropic.com/v1`、`key = { secret = "anthropic" }`，`miyu provider login anthropic` 存 key；`models.chat` 指一个现役的模型。临时的 `MIYU_HOME`，不碰真实数据。
3. **缓存命中**：终端里一个带工具的会话跑三轮，每轮让她读一两个文件。照 `model.called` 的用量填一张表：每次请求的没命中、命中、写入。要看到：同一轮工具循环里，后一次的命中约等于前一次的整个输入；第二、三轮的第一次请求命中约等于上一轮最后一次的整个输入；写入只是新加的那一截。命中掉成 0 的，拿两次请求的字节去掉打点比，找第一处不同。
4. **思考**：给模型配一档（例如 `low`），跑一轮工具循环：不报 400（签名原样回传了），头上看得到思考的摘要。有开关的模型（Sonnet 5）配 `off`，确认不思考。
5. **附件**：人附一张图、一个 PDF；让她用 `read` 读一张图（工具结果里的图）。
6. **打断**：回复说到一半（思考里、正文里各一次）打断，再接着说：不报 400。
7. **出错**：故意写错 key，分类是 `auth`。

### 要实测确认的

- PDF 放在 `tool_result` 里收不收（图片是收的）。不收的话改成接在同一条 user 的结果后面，改图纸再改代码。
- 工具面是空的、历史里有调用时，`"tools":[]` 收不收。
- 关着思考（`off`、或者没写强度的老模型）时，历史里带着的思考块收不收（预期是服务端不理）。
- Opus 4.5 收不收 `adaptive`（预期不收，报 400）：它的目录写着档位，配了档位就会撞上；撞上的照「起草时定的」第 7 条的退路。
- 对话里第一次出现图片的那一次，对话部分的缓存是不是重来。
- 走这种写法的别家（Zen 上的 MiniMax、Qwen，DeepSeek 的兼容接口）认不认 `display`、`adaptive`；思考块带不带签名。
- Zen 上的 Claude 认 `x-api-key` 还是 `Authorization`。
- **保留思考的校验**（施工 AN-1 做了怎么办，「出错分类」的「思考被拒」）：认法、去掉哪些照 2026-12-17 查的官方文档写，没有真开着校验的账号测过。要官方 key、开着校验的账号（2026-08-31 以后建的默认开）确认：真报错的原话里有那一句、状态是 400；去掉全部回传的思考以后这一家收；压缩留了带思考的尾巴、回合中途换了工具面以后照「真模型实测」第 4 条跑一轮工具循环，`model.called` 记着 `thinking_dropped`、这一轮成了。撤销只删后面的，不碰；去掉打点不算改。

### 起草时定的

技术细节照推荐定的（2026-10-02 起草）：

| # | 定了什么 | 为什么 | 别的选法 |
|---|---|---|---|
| 1 | 打点四处：工具和 system 的末尾、稳定区的末尾、上一次请求的末尾、这一次的末尾，都是 5 分钟的 | 前缀契约分三段：会话里不变的、只追加的历史、这一次新加的。第 3 处保住「往回找 20 块」够不着的情形。四处正好是上限 | 只打最后一处：一次加了 20 块以上就整段重写。1 小时的：写入贵一倍，空闲续命随保温那一步（`08-上下文投影.md` 第六节） |
| 2 | 不用顶层的自动缓存 | 位置自己定、样本里看得见；它只放一处；有的兼容接口不认 | 用它：少写一个文件，换来位置看不见、兼容接口上报错 |
| 3 | 查线上前缀时去掉打点再比，`unmarked` 只在 `testkit` 里 | 打点每次往后挪，缓存的键不含它 | 不比线上前缀：等于不查这一家 |
| 4 | 相邻同角色的合成一条 | 一定合法，不靠服务端替我们合；一串工具结果在一条里也是这一家要的写法 | 照原样发，靠服务端合 |
| 5 | 工具结果里的图、PDF 放在 `tool_result` 里 | 这一家的结果收图；放在原处，她知道是哪次调用的；不用两句占位 | 照 openai-chat 挪到后面 |
| 6 | 别家的思考、没签名的思考丢掉 | 没签名的发回去报 400；写成字，她会当成自己说过的话 | 写成一块字 |
| 7 | 档位写 `adaptive` 加 `effort` 加 `display: summarized`；`on` 写 `adaptive` | 4.6 起的写法，现役模型都收；看得见思考。Opus 4.5 不收 `adaptive` 的，手写这个模型的 `reasoning` 为空就不带（`models.md`「模型的资料」：手写的盖过目录） | 照模型名分写法：代码里就有了模型表（`00-设计理念.md` 第六节） |
| 8 | 开关是这一家接口自带的，资料照它多一档 `off`，不用档案写 `toggle` | `thinking: disabled` 是这一家的标准写法，哪个供应商都一样 | 档案里照 openai-chat 写一份：每加一家走这种写法的都要写 |
| 9 | `max_tokens`：一次性入口写了的、再是模型资料的最大输出、再是 8192 | 这一家必写；资料几乎都有；8192 是现役模型都收的保守值 | 照压缩的输出预留（最多 20000）：思考就吃掉大半，回答被截 |
| 10 | 工具调用的编号只用自己家私有数据里的 | 别家的编号可能带 `.`、`:`，这一家不收 | 原样用别家的 |
| 11 | 出错分类共用一份，说法清单加一句 | 这一家的错误体和共用的读法对得上，同一件事不写两遍 | 这一家另写一份 |
| 12 | 列模型 `?limit=1000`，不翻页 | 接口不用改；官方的模型远不到 1000 个 | 给 `Driver` 加翻页 |
| 13 | user 的字一块一块发，不拼成一段 | 结构原样，打点落在块上，事实块自己带着换行 | 照 openai-chat 拼成一段 |
| 14 | 媒体类型不是那四种的图换成占位 | 发过去也报 400 | 照发 |
| 15 | 一张图算多少 token 照策略的固定数 | 官方公式随模型变（新模型分辨率更高），先不做 | 照官方公式另写一份（「还没有的」） |
| 16 | 接着写不开 | 4.6 起不收结尾是 assistant 的请求，开着思考也不收 | 给老模型开：只有不思考的老模型用得上 |
| 17 | 没配思考强度的什么都不加，照供应商的默认（2026-10-03 定，原「要项目主人拍板的」第 1 题的 A，项目主人没反对） | 照 `models.md` 定的第 12 条；想看思考的在头上选一档 | 会思考的模型没配也写 `adaptive`、`summarized`：4.7、4.8 因此默认会思考，多花钱 |
| 18 | 保留思考的校验撞上以后怎么办（2026-10-03 项目主人定）：这一步照原样回传，不加 beta 头；有官方 key 实测以后另开一步（8-12 补），这一种 400 去掉全部思考块重发一次。施工 AN-1（2026-12-17 主会话派）没等实测先做了，认法照官方文档的原话（「出错分类」的「思考被拒」） | 只影响 2026-08-31 以后建的账号上的三个模型；修法要动执行器，要实测出真的报错原话才写得准 | 只回传这一轮的思考块：每一轮第一次请求都要重写上一轮那段对话的缓存，所有人都付 |

### 还没有的

- 1 小时的缓存、空闲续命（保温）：随投放层那一步（`08-上下文投影.md` 第六节）。
- 一张图的官方公式（`ImagePrice`）：现在照策略的固定数。（图太大先缩施工 IMG-1 做了：新进来的每边缩到 2000，日志里已经有的大图发请求时换成缩好的那一份，`session/actor.md`「8. 经路由请求」第 7 款；万一还报，照 `image_too_large` 分。）
- 1M 上下文的 beta 头：要头才给 1M 的模型（Sonnet 4.5 这类）不发头，撞一次超长以后照「用出来的」窗口算（`models.md` 第二条第 9 条）。
- 工具参数边生成边流（`eager_input_streaming`）、引用（citations）、文件接口（`file_id`）、思考预算。
- 服务端工具（施工 HT-5 只做了解码、带回）：Miyu 自己往请求的 `tools` 里开服务端工具的设置；`pause_turn` 续接（要内核支持「最后一条是 assistant 的请求」，现在照「收尾」算 `other`）；和核心的工具并行时的那一次搜索（下一次响应里才来的结果块对不上，不理）；`usage.server_tool_use` 的次数不另记（回复里这种块的个数就是）。没有真端点实测：带回时不带正文的 `citations`、请求的 `tools` 里没声明这件工具，照文档推断这一家收，待有 key 的人实测；不收的话整对不带回、一律写成字（改 `hosted::written_back` 一处）。
- 接着写：见「起草时定的」第 16 条。

### 施工时定的

8-12 施工时照推荐定的（2026-10-03 主会话施工时定，写进了正文）：

| 定了什么 | 为什么 | 别的选法 |
|---|---|---|
| 打点不进线上的结构体：一块照紧凑的 JSON 写好，打了点的去掉最后的 `}`，接上 `,"cache_control":{"type":"ephemeral"}}` | 每一块都是 JSON 对象；打点只有一种写法，`unmarked` 照同一串字节去掉 | 每种块多一格 `cache_control`：七种块各加一格，`unmarked` 要重新编码 |
| 第 2 处照「前 `stable` 条消息写出的最后一块」算（审图时改的）：写到第 `stable` 条时记下线上的位置 | 合并以后一条线上的消息装着几条统一的消息，前缀的边界在块上 | 照线上第几条消息的最后一块：后面合进来的块会把打点带走 |
| 第 3 处的「稳定区以后的 assistant」照线上这一条从统一的请求第几条开始算 | 示范对话里的 assistant 不算上一次请求的回复 | 照线上的位置算：合并以后数不准 |
| 能看图、媒体类型这一家不收的图，照「不能看图」写：有转述的写转述，没有的写占位 | 和 `media.rs` 一套写法；转述只有看不了图的端点才有，一般是占位 | 另写一句「这种图发不了」：要新加给模型看的字 |
| 调用的参数原文前后的空白不算：嵌进请求的是那个对象本身（`serde_json` 读原样 JSON 的读法），中间一个字节不改 | `input` 是嵌进去的 JSON，不是字符串；同样的历史出同样的字节就够了 | 原文整段照抄：前后有空白的嵌不进去 |
| 签名来两次只认第一次（图纸原写「照最后一次」） | 累积器一块只收一份私有数据，交第二次这次响应就算出错；不会发生 | 等 `content_block_stop` 再交：打断在中间的丢了签名 |
| `blobs_needed` 挪进 `media.rs` 共用，openai-chat 的那个转过去 | 两家一样：图片（能看图时）、每一个文件 | 各写一份 |

HT-5 施工时定的（2026-11-14 施工时定，写进了正文）：

| 定了什么 | 为什么 | 别的选法 |
|---|---|---|
| 私有数据的 `use` 照起始块的每一格原来的先后重写，值是原文，`input` 换成参数原文；`result` 逐字节照抄 | 起始块的 `input` 是空对象，参数要从增量拼，`use` 没法逐字节照抄；格一个不丢、先后不变、值原样，就是这一家落成消息的那一块 | 解成 `Value` 再写：依赖开了 `preserve_order` 与否会改先后，数字写法会变 |
| `result` 从事件原文里取 `content_block` 那一格（`RawValue`），不经过 `Value` | 加密的内容、键的先后、数字的写法都要一个字节不改 | 存整条事件：多存一层，写回还要再拆 |
| 线上的块多一种 `Part::Raw`（`#[serde(untagged)]`），能打点 | 写回的两块是 JSON 对象，打点照旧去掉结尾的 `}`；这一家这两种块收 `cache_control` | 不打点、往前找：稳定区正好落在它后面时少命中一段 |
| 上限照整份 `data` 的字节数算，正好 1 MiB 的交 | 存进日志的就是它 | 只算结果块 |
| 一段参数都没收到的，`input` 照起始块里的 | 没有参数的工具线上可能不发增量 | 当坏参数不交私有数据 |
| 认 `_tool_result` 结尾的块还要带 `tool_use_id`，空的编号不认 | 形状不对的不当结果，照旧不理 | 只看种类 |

AN-1 施工时定的（2026-12-17 施工时照推荐定，写进了正文）：

| 定了什么 | 为什么 | 别的选法 |
|---|---|---|
| 重发归内核：路由只交标记，内核记下、回到准备好，落了盘照有效历史再组装 | 施工 V-38 起执行器编完就放掉请求，留着要多占一份；内核本来就照历史重新组装再发，和截短重试、被动压缩是同一条路；记下和重发是同一件事，重启以后也一样 | 执行器留着请求去掉思考再发：等回答时多占一份请求，记下还要另一条路 |
| 去掉这一家在那次请求看到的第 `seen` 条及以前产生的全部思考，不照报错里的 `messages.N.content.M` | 官方的手动修法去掉点名的那一块和它后面的全部思考块，去掉更早的也合法；那个位置是合并以后线上的，内核不知道，记一个序号规则只有一条 | 照位置只去掉后面的：要把线上的位置换回统一的请求，前缀里还留着更早的思考块 |
| 组装时去掉私有数据、留着思考的字 | 别的驱动只认自己的私有数据，发出去的字节一个不变；这一家不写没有自己私有数据的思考 | 整块去掉：openai-chat 回传思考的字的会变 |
| 只有那次请求真发回过这一家思考块的才重发（内核发请求时数好） | 重发的那一次一块都没有，再被拒就收场，不会转圈；判的是这一次真发了什么，不靠别的规矩 | 照记下的点比 `seen`：要另说清哪些请求是记下以前组装的 |

### 要跟着改的别的页

8-12 都改了：`models.md`（「施工时定的」8-12 那张表、正文几处）、`drivers/openai-chat.md`、`http.md`、`kernel/request.md`（`stable` 那一行、「还没有的」删掉缓存标记）、`05-内核接口.md` 第七节、探针；施工图合进 main 时补。下表是起草时列的：

| 页 | 改什么 |
|---|---|
| `models.md` | 认得的驱动多 `anthropic`（`miyu_models::provider::Driver`、`parse`）；「十一、思考强度」第 1 条和「模型的资料」的档位名一条：开关 openai-chat 照档案、anthropic 自带；路由给 anthropic 填 `Call.max_output`（「十二、模型调用口」第 1 条的底子）；档案加 `[providers.anthropic]`（驱动、地址）；「驱动要守的约定」第 11、13 条写上这一家的取法 |
| `drivers/openai-chat.md` | 「在哪」：换成字的那几步挪到 `media.rs`；「出错分类」第 4 条超长的说法加 `exceed context limit`（23 句）；「还没有的」删掉 Anthropic |
| `http.md` | 认证头一条写上 Anthropic 的两个头 |
| `kernel/request.md` | 缓存标记两处照这一页落成四处打点，指过来 |
| `05-内核接口.md` 第七节 | 加「Anthropic 的消息接口怎么编码、解码」两张表，照这一页 |
| `crates/miyu-assemble/tests/support` | 探针、随机日志多一张 Anthropic 的脸，去掉打点比前缀 |
| `internal/construction/施工图.html` | 8-12 那一块 |

### LL-4 客户端检索（设计 25 W13）

原生模式下用 plugin_search 取代两个兼容入口，按名字附上当前可见的按需工具，标 defer_loading。成功检索的 tool_result 写为命中工具的 tool_reference，只能引用当前声明中仍相符的工具。普通结果和错误保持原样。断点按实际工具数计算。
