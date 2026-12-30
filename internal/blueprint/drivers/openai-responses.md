## OpenAI 的 Responses 接口

状态：图纸，2026-10-02 起草，2026-12-10 施工 ME-2 改了正文的 `phase`、没配强度的 `include`，2026-10-03 主会话审过（`response.failed` 交给出错分类的是哪一段、拼字的 `join` 挪进 `media.rs` 共用、拍板的那一题照 8-12 定了 A）。施工 8-13 做完了（2026-10-03，项目主人验收通过；真模型在项目主人给的中转站上实测过，加密思考的回传、官方的缓存命中待官方 key，见施工单）：这一页照做好的样子写，施工时定的记在「施工时定的」。

### 是什么

驱动家族 `openai-responses`：把统一的请求（`kernel/request.md`）编码成 OpenAI Responses 接口 `/responses` 的请求字节，把回来的 SSE 流解成内核的四种增量，出了错分成几类。OpenAI 官方、opencode Zen 上的 GPT（目录里 `provider.npm` 是 `@ai-sdk/openai` 的）说这一种。三样都是纯函数，同样的输入字节一样；真正发请求的是 HTTP 执行器（`http.md`）。

这一家不存对话：每次请求带全部历史、`"store":false`，不用 `previous_response_id`。对话的真相只在我们的日志里，前缀照我们自己的规矩稳（`08-上下文投影.md` 第一节）。缓存是自动的、按前缀，不用打点。

### 在哪

| 代码 | 管什么 |
|---|---|
| `crates/miyu-drivers/src/openai_responses.rs` | 家族名、路径、顶层怎么写、要哪些 blob |
| `crates/miyu-drivers/src/driver.rs` | `OpenAiResponses` 和它的 `impl Driver`、`impl Decode` |
| `crates/miyu-drivers/src/openai_responses/input.rs` | 统一的请求里的消息写成 `input` 里的一项项 |
| `crates/miyu-drivers/src/openai_responses/effort.rs` | 思考强度换成 `reasoning`、`include` |
| `crates/miyu-drivers/src/openai_responses/wire.rs` | 线上的 JSON 结构、工具面（施工 DSR-3 起也写接在末尾的供应商工具声明） |
| `crates/miyu-drivers/src/openai_responses/decode.rs` | 解码：事件、每一项开一块、加密的思考、收尾 |
| `crates/miyu-drivers/src/openai_responses/phase.rs` | assistant 正文的 `phase`（施工 ME-2）：解码时存成私有数据，编码时读出来、落在调用后面的 `commentary` 去掉 |
| `crates/miyu-drivers/src/openai_responses/hosted.rs` | 供应商那边跑的搜索（`web_search_call`，施工 DSR-4）：工具名、参数原文、结果的字 |
| `crates/miyu-drivers/src/openai_responses/usage.rs` | 用量归成四项 |
| `crates/miyu-drivers/src/media.rs` | 图片、文件发不了时换成的字、要哪些 blob，三个驱动共用（`drivers/anthropic.md`「在哪」）；8-13 起 user 的字照 openai-chat 拼的那一步（`join`）也挪进来，openai-chat 的样本一个字节不变 |
| `crates/miyu-drivers/src/sse.rs`、`classify.rs`、`texts.rs`、`text_file.rs`、`base64.rs` | 和 openai-chat 共用 |
| `crates/miyu-drivers/src/openai_chat/models.rs` | 列模型：OpenAI 的 `/models` 写法一样，共用 `parse_models` |
| `crates/miyu-models/src/headers/thread.rs` | 会话标识照种子怎么算（施工 RCA-2，「缓存」） |
| `crates/miyu-session/src/route/affinity.rs` | 会话的请求真发给这个驱动时挂上会话标识：两个头、`Call.prompt_cache_key`（施工 RCA-2） |

每个文件不超过 500 行。

### 对外的样子

**`OpenAiResponses`** 实现 `Driver`，和 `OpenAiChat` 一样由路由挑好端点以后造：

| 方法 | 做什么 |
|---|---|
| `family()` | `openai-responses` |
| `blobs_needed(请求, Call)` | 同 openai-chat 第 11 条 |
| `encode(请求, Call, blob)` | 编码，交回 `Encoded`：`path` 是 `/responses`；`messages` 是 `input` 里每一项的位置，照先后（system 写在 `instructions`，不算） |
| `blobs_whole`、`fragments` | 同 openai-chat（施工 V-38）：照原样发的图片、PDF 只要大小、base64 记成一段 `Fragment::Base64`，发的时候才读出来编；`encode` 是它拼起来的整份字节 |
| `fragments_memo` | 同 openai-chat（施工 V-42，`openai-chat.md`「留着编好的历史」）：一条消息留它写成的几项，照先后接上；system（`instructions`）、工具面照字比。留着的工具面只是函数工具那一截，`Call.hosted` 每次按这一次的值接在后面（施工 DSR-3，第 7 条） |
| `decoder()` | 一次响应一个解码器 |
| `classify(Failure)` | 共用 `classify::classify` |
| `auth(key)` | `Authorization: Bearer <key>` |
| `models_path()` | `/models` |
| `parse_models(字节)` | 同 openai-chat（`openai_chat::parse_models`）：官方的列表不报窗口，窗口照目录 |

`OpenAiResponses::new(DriverTexts)`：没有开关。

**`Call`** 照旧。`max_output` 有才写，路由照旧不替它填。`thinks`（施工 ME-2）只有这个驱动认，见「思考强度」第 3 条。`hosted`（施工 DSR-3）只有这个驱动写，见「编码」第 7 条。

常量：`FAMILY` = `openai-responses`，`PATH` = `/responses`。

### 怎么走：编码

1. **顶层**，照这个先后，别的字段一概不发：`model`、`instructions`（第 2 条）、`input`、`tools`（第 7 条）、`"store":false`、`"stream":true`、`max_output_tokens`（`Call.max_output` 有才写）、温度（`Call.temperature` 有才写，施工 8-22：`"temperature":<数>`，最短的十进制）、思考强度（「思考强度」：`reasoning`、`include`，有才写）、`prompt_cache_key`（`Call.prompt_cache_key` 有才写，见「缓存」）。紧凑的 JSON，结构体照声明的先后写，参数格式原样照抄。
   - 不发：`previous_response_id`、`tool_choice`、`parallel_tool_calls`（默认就是能并行）、`truncation`（默认不截，超长报错，交给压缩）、`user`、`metadata`、`text`、`service_tier`。
2. **system**：写进 `instructions`，一整段；空的不发这一格。
3. **user**：`{"role":"user","content":…}`。
   - 全是文字的，`content` 是一个字符串，照 openai-chat 的拼法（相邻两块之间补一个换行，前一块已经以换行结尾的不补）。
   - 有能发的图片、文件的，`content` 是几段：`{"type":"input_text","text":…}`、`{"type":"input_image","image_url":<data URL>}`、`{"type":"input_file","filename":…,"file_data":<data URL>}`；连着的字照上面拼成一段。图片、文件怎么挑、发不了的换成什么字、替它看的图、带名字的图片的标签、文本文件、只有路径的附件写成的那一句（施工 AT-1），全照 openai-chat 第 9 条。
   - 思考、工具调用、不认识的块不写。一个字都没有的，`content` 是空串。
4. **assistant**：照块的先后，写成几项，相邻的同种块合成一项：
   - 正文：连着的几块直接接上，写一项 `{"role":"assistant","content":<字>}`。空的不写。
   - 带 `phase` 的正文（施工 ME-2，「解码」表里 `message` 那一行）：私有数据是这个驱动的、里面有字符串 `phase` 的，写成完整的一项 `{"type":"message","role":"assistant","phase":<原样>,"content":[{"type":"output_text","text":<字>}]}`。连着的正文 `phase` 一样的才接成一项，不一样的（包括一块有、一块没有）各写各的；供应商侧工具那段字照旧接进连着的正文，前面没有正文的跟着后面那块正文的 `phase`（DeepSeek 官方的回答带 `phase:"final_answer"`，搜索那几段字和回答照旧合成一项）。没有 `phase` 的照上一条写，字节和以前一样：以前的日志里正文没有私有数据，编出来的请求一个字节不变（2026-12-10 项目主人定：老会话不推断 `phase`，只管新会话）。别家的私有数据不认。
     - 为什么：Meta 和 OpenAI 的文档都说模型在工具调用前说的话带 `phase:"commentary"`、最终答复不带，回放时要原样带回，丢了会降低质量，不带的被当成最终答复。2026-12-10 实测（ME-1，muse-ember-1.1-free 经 opencode go）：不带时 10 步的工具任务第 3 步只说一句过渡语就结束；同一段 8 轮历史，带着 6/6 接着调工具，不带 0/6。
     - 唯一的改写：同一条回复里前面已经有工具调用（`function_call`，供应商侧工具不算）的正文，`phase` 是 `commentary` 的不写 `phase`，字留在原处，写成短的那种。工具调用的结果要等整条回复写完才接在后面，这样排 Muse 报 400（opencode PR #65774 二分实测：去掉 `phase`、挪到第一个调用前面都是 200，`final_answer` 放在同一处是 200，OpenAI 收原样的）。不分模型都这样做（「施工时定的」ME-2 那一行）。
   - 供应商侧工具（施工 HT-2）：在它原来的位置写成一段字，和前后连着的正文合成一项，不另开；前后各自另起一行，同 openai-chat 第 4 条（`join_hosted`）；那一段字照 openai-chat 第 4 条（`DriverTexts::hosted_tool`）。
   - 这个驱动解出来的搜索（施工 DSR-4，「解码」第 5 条）也写成上面那段字，不把 `web_search_call` 原样写回。原因是 2026-11-19 的实测：DeepSeek 接受原样带回的 `web_search_call`，但是不把它放进上下文（带回 6 项时输入只有 1,366 token），下一轮模型回答自己没有搜索过；写成那段字以后（输入 3,487 token），模型能列出上一轮的搜索词和打开的网页。
   - 思考：私有数据是这个驱动的、里面有 `encrypted_content` 的，写 `{"type":"reasoning","id":<id>,"summary":[{"type":"summary_text","text":<字>}],"encrypted_content":<它>}`，字是空的写 `"summary":[]`。一块思考一项，不合。别家的、没有加密内容的不写：没有它，这一家认不出这一项（`store` 是假的，服务端没存）。
   - 工具调用：一次一项 `{"type":"function_call","call_id":…,"name":…,"arguments":…}`，不写 `id`（服务端没存，写了会去找）。`call_id`：私有数据是这个驱动的、里面有字符串 `call_id` 的用它，没有的用内核分的 `call_<序号>_<第几个>`。`arguments` 是一个字符串：参数原文是一个 JSON 对象的照原文，别的写 `{}`。
5. **tool**：`{"type":"function_call_output","call_id":…,"output":…}`。
   - `call_id` 和对应那次调用的一样。
   - 全是文字的，`output` 是一个字符串，照 user 的拼法；一个字都没有的写 `no-output.txt` 那一句。
   - 有能发的图片、PDF 的，`output` 是几段，和 user 的 `content` 一样写（要实测确认，见「要实测确认的」）：放在结果里面，不挪到后面，openai-chat 的那两句占位不用。
   - 统一的请求里的 `error` 不发：这一家的结果没有出错的标记，出错写在内容里。
6. **接着写**：不会。这一家没有前缀续写。带记号的照原样发，靠提示。
7. **工具面**：`[{"type":"function","name":…,"description":…,"parameters":<原样>,"strict":false}]`，照统一的请求的先后。`strict` 一定写假的：这一家的 function 默认是严格的，严格模式要求每个参数都必填、不许多出字段，我们的参数格式不是这样写的。工具面是空的、历史里也没有工具调用的，不发 `tools`；历史里有调用的，发 `[]`。
   - **供应商那边的工具声明**（设计 72，施工 DSR-3）：`Call.hosted` 里的每个名字写成一项 `{"type":<名字>}`，按 `hosted` 的顺序接在函数工具后面，例如 DeepSeek 官方的 `…,"strict":false},{"type":"deepseek_web_search"}]`。名字按 JSON 的规则转义。如果没有函数工具、历史里也没有调用，但是 `hosted` 不是空的，仍然发 `tools`，里面只有这几项。`hosted` 是空的时候不加任何字节，请求和以前一样。交哪几件、什么时候交，由路由根据档案的 `search` 决定（`models.md` 档案那一段，`miyu_models::provider_search`）。
8. **`Encoded.messages`**：`input` 里每一项在 `body` 里的起止，照先后。

### 缓存

这一家照前缀自动缓存，不用打点：前缀至少 1024 token 才缓存，按 128 token 一段往上算（OpenAI 的说法）。前缀稳不稳全靠我们的字节：

1. 统一的请求只追加，编码是纯函数，字段先后固定，参数原样。
2. 工具调用的 `call_id`、加密的思考原样回传：同样的历史出同样的字节。
3. 不发会变的东西：时间、随机数、`user`、`metadata` 都不发；`store`、`stream` 每次一样。
4. `instructions` 在 `input` 前面：system 不变，它就一直在前缀里。
5. 断在哪：工具面（包括 `Call.hosted` 接上的供应商工具声明）、system 变了，换了模型，换了 key 而它在别的组织。历史里存着的加密思考不管这一次强度是什么都照样回传，所以换强度不改历史的字节；服务端会不会因为换了强度不认前缀，要实测确认。
6. 留着编好的历史（`fragments_memo`）时，工具面拿函数工具的原样比较，相同时接着用留着的 `[…]`；`Call.hosted` 不进留着的那一份，每次去掉 `[…]` 收尾的 `]`，按这一次的 `hosted` 接上声明再收尾（`wire::write_tools`，施工 DSR-3）。所以前后两次的 `hosted` 不一样时，各自编出和整份编码一样的字节，不会用上旧的那一截。
7. 守着它：请求形状探针多一张 Responses 的脸（`internal/designs/samples/probe/terminal/openai-responses/`），每次请求是上一次的前缀延伸，照 openai-chat 那一套直接比（没有打点要去掉）。

会话标识（施工 RCA-1 起头，RCA-2 改成默认带，2026-12-15 项目主人定：不要开关，照参考客户端的做法）：会话的请求（主请求和这个会话的旁路请求）真发给内置的这个驱动时，一律带三样，值相同：请求体末尾的 `prompt_cache_key`（`Call.prompt_cache_key`），请求头 `session-id`、`thread-id`（小写）。Codex 就是这样：无条件发 `prompt_cache_key`（默认照会话编号）和这两个头，不看供应商，用户配置里没有开关。这不是给哪一家做的适配：前缀稳的请求在不分流的线路上命中已经到顶，有的服务靠会话标识决定把请求分给哪个上游，带上它，同一段对话才落在同一处的缓存上。

1. **值**：照路由的种子算（`miyu_models::headers::responses_thread`，`headers/thread.rs`），种子和 `{session_digest}` 是同一个（`models.md`「怎么走」第八条第 1 条）。形状是合法的 UUIDv7 文本（36 个字符、小写、带连字符），照参考客户端发的样子，上游最不容易挑剔：前 48 位是种子自己的毫秒数（种子是 UUIDv7 时取它记的，不是的照 `FIXED_MS`），其余照 `SHA-256("responses-thread:" + 种子)` 的前 10 个字节填，再设版本 7 和 RFC 4122 变体位。不等于会话编号本身，同一个种子永远同一个值。
2. **不存文件**：造路由时算好，主请求、旁路请求共用。重启以后种子还是会话编号，值不变；分叉出来的会话种子照来源会话（施工 FC-1），沿用来源会话的标识：前缀和来源一样，上游认同一个标识才吃得到它的缓存。
3. **谁不带**：没有会话的一次性调用（种子是用途，不能把用途相同的请求都当成一个会话）、`provider.test` 的探测、别的驱动（openai-chat、anthropic、扩展提供的）。
4. **用户写了同名的头**：用户配置或档案的 `headers` 里已有 `session-id`、`thread-id`（不分大小写，连发送时才填的模板也算，施工 PH-3）的，这个头不加、不盖；请求体的 `prompt_cache_key` 照旧是算出来的值，不把那个头的值抄进来（头里可能是令牌）。
5. **编码**：缓存键写在 `rest()` 收尾那一截，从头编码和复用历史（`fragments_memo`）都单独写，换了或去掉都不会沿用旧值。
6. **升级**：这是传输层的改动，以前开的、走这个驱动的会话升级后也带上，不进策略快照。请求指纹（`Fingerprint`）只算工具面、system、消息，不算请求体的这一格和请求头，升级后第一次请求不报差异。
7. **DeepSeek**：联网搜索那条线（档案 `[providers.deepseek]` 的 `search` 要的是这个驱动）同样带。2026-12-15 实测 DeepSeek 官方 Responses 接口接受这三样（不带、只带缓存键、只带两个头、三样都带四组请求都 200），所以不留关掉的项；以后真遇到拒收的服务，再加档案里的开关。

服务端认不认、命中多少由供应商决定。

### 思考强度

照 `models.md`「驱动要守的约定」第 13 条和「怎么走」第十一条。

| `Call.effort` | 写法（接在请求最后） |
|---|---|
| 没有，`Call.thinks` 是假的 | 什么都不加，照供应商的默认 |
| 没有，`Call.thinks` 是真的（施工 ME-2） | 只加 `"include":["reasoning.encrypted_content"]`，不发 `reasoning`，强度照供应商的默认 |
| 档位（目录里的 `minimal`、`low`、`medium`、`high`、`xhigh`、`max`） | `"reasoning":{"effort":"<档位>","summary":"auto"}`，`"include":["reasoning.encrypted_content"]` |
| `off`（目录写 `none` 的那一档读成它） | `"reasoning":{"effort":"none"}` |
| `on` | 不会有：这一家没有开关，目录的 `toggle` 不算。万一来了，照没有算 |

1. **`summary`**：写了档位的要思考的摘要，头上看得到她在想什么。
2. **加密的思考**：`store` 是假的，服务端不存思考；要回传就得在 `include` 里要加密的那一份，解码时存进私有数据，下一次原样带回去（「编码」第 4 条）。工具循环里回传思考，官方说答得更好。
3. **没写强度的**：`reasoning` 不发，发给不会思考的模型（`gpt-4.1` 这类）会报错，摘要也就看不到。加密的思考照 `Call.thinks` 要（施工 ME-2）：路由照真发的那个模型的资料定，有思考档位的（`Facts::levels` 不空，目录的 `reasoning_options`、手写的 `reasoning`）是真的。只发 `include`、不发 `reasoning`：官方文档说 `store:false` 时要原样回传思考就得要它；ME-1 实测 muse-ember-1.1-free 经 opencode go 不要也给，但这一家的约定是要。没有档位的模型一个字节都不加。原来没写强度的一概不要（「起草时定的」第 12 条），ME-2 改了这一半（2026-12-10 项目主人定）；`Call` 多的这一格 openai-chat、anthropic 不认，字节不变。

### 怎么走：解码

SSE 分帧共用 `sse.rs`。这一家没有 `[DONE]`：说完是 `response.completed` 这类事件。一条事件照名字，没有名字的照 `data` 里的 `type`：

1. 已经出了错、或者见到了收尾的事件（`response.completed`、`response.incomplete`、`response.failed`），以后的都不理，`done()` 是真；`finished()` 也是这时候变真。
2. `data` 解成 JSON；解不开的照 openai-chat（`retryable` 或 `bad_stream`）。
3. 一项开一块，照项第一次出现的先后编号，从 0 数起；线上的 `output_index`、`item_id` 只拿来找是哪一块。不认的项不占编号，它的增量不理。

| 事件 | 怎么办 |
|---|---|
| `response.output_item.added` | `item.type` 是 `message` 开正文块，`item.phase` 是不空的字符串的接着交私有数据 `{"driver":"openai-responses","data":{"phase":<原样>}}`（施工 ME-2，值照收到的存，不只认 `commentary`）；`reasoning` 开思考块；`function_call` 开工具调用块 `ToolCall { name }`，私有数据 `{"driver":"openai-responses","data":{"call_id":<它>}}`；`web_search_call` 开供应商侧工具块，见第 5 条 |
| `response.output_text.delta`、`response.refusal.delta` | 正文块的 `Text`（拒答的字也是她说的话，照正文给人看） |
| `response.reasoning_summary_text.delta`、`response.reasoning_text.delta` | 思考块的 `Text`。一项里第二段摘要开始时（`summary_index` 变了），先交一个空行 `\n\n` 再接着。前一种是摘要，它是这一块的第一段字的，前面先交一次 `Summary`（施工 THS-1，第 6 条） |
| `response.function_call_arguments.delta` | 攒着，不当场交（「施工时定的」）。原来攒进了就记下有动静，执行器照 `Decode::stirred` 重新算空闲（施工 AU-013）；施工 TO-2 起执行器不照安静多久判错，`stirred` 跟着删了；`response.function_call_arguments.done` 的 `arguments` 来了换成它 |
| `response.output_item.done` | 搜索项（`web_search_call`）：交结果并收块，见第 5 条。思考项：有 `encrypted_content` 的交私有数据 `{"driver":"openai-responses","data":{"id":<id>,"encrypted_content":<它>}}`；摘要一个字都没流过来、`item.summary` 里有的，照它补上，前面先交一次 `Summary`（第 6 条）。正文项：一个字都没流过来的（有的网关只在这里给整段），照 `item` 里的补上；开块时没给 `phase`、这里给了的，照上一行交私有数据，一块只交一次（施工 ME-2）。工具调用项：参数照 `item.arguments` 交一整段，没有的照攒着的；没等到这一项完了就说完的，收尾时照攒着的交 |
| `response.completed` | 用量记下，说完了 |
| `response.incomplete` | 用量记下；`response.incomplete_details.reason` 记下 |
| `response.failed` | 出错：照「出错分类」分，用的是 `Failure::stream(<data 里的 response 那个对象>)`：共用的读法先找 `error` 一格，`response` 对象里正好有（整段 `data` 交进去找不到，原话会是整段 JSON） |
| `error` | 出错，照「出错分类」分，用的是 `Failure::stream(data)` |
| 别的（`response.created`、`…in_progress`、`…content_part.*`、`…done`、`response.web_search_call.*`、`response.output_text.annotation.added` 这些） | 不理。搜索的几步（`in_progress`、`searching`、`completed`）不用交增量，因为块在项开始时开、项完了时收；正文上的引用（`url_citation`）也不理，因为搜到了什么已经在搜索那一块的结果里，正文按字留下 |

4. 思考块没有字也没有加密内容的，内核不留（`accumulate.rs`）；有加密内容、没有字的留着，下一次照样回传。
5. **供应商那边跑的搜索**（施工 DSR-4，设计 72 第二节第 4 条）：输出里一项 `web_search_call` 是供应商替模型跑的一次搜索或读网页，开一块供应商侧工具（`kernel/blocks.md` 的 `hosted_tool`，设计 71）。
   - **工具名**：项带着 `kind`（DeepSeek 的项）时按 `action.type` 取名：打开网页、在网页里查找（`open_page`、`find_in_page`）是 `deepseek_read_url`，其他是 `deepseek_web_search`。深度搜索（`kind` 是 `deep_search`）里打开网页的项也叫 `deepseek_read_url`，这样界面把它画成读网页、标题写网址。项没有 `kind` 时是 `web_search`（OpenAI 自己的项没有这一格）。
   - **参数**（块的字）：开块的那一条事件里 `item.action` 的原文，一个字节不改，例如 `{"type":"search","queries":["…","…"]}`、`{"type":"open_page","url":"…"}`。`response.output_item.added` 里已经有 `action`，所以项开始时就交参数，头可以马上画出「正在搜索什么」；项完了时 `action` 多出来的 `sources` 是结果，不进参数。只在 `done` 给这一项的网关，按 `done` 里的 `action` 交参数。
   - **结果**（`Outcome`，内核截到 64 KiB）：`status` 是 `failed` 时，`failed` 写真，字是 `error.code`（例如 `unavailable`）。搜索（`action.type` 是 `search`）的 `action.sources` 一条一行，写成 `<标题> - <网址>`，和 Anthropic 搜索结果的写法相同。读网页（`open_page`）写 `<网址>`，有标题时下一行写 `<标题>`，网址先取 `page.url`，没有时取 `action.url`；在网页里查找（`find_in_page`）再加一行 `pattern: <查找的字>`。其他情形、缺了需要的格时，字是整项原文。
   - **私有数据**：不交。下一次请求把这一块写成供应商侧工具的那段字（「编码」第 4 条），不需要整项原文，日志里也不用为每一项多存一份。读链接的项带着的 `signature`（加密的网页正文）因此不保存：出厂的档案不声明 `deepseek_read_url`（`models.md` 档案那一段），这种项在 Miyu 的请求里不会出现。
   - **先后**：`response.output_item.added` 交 `Start`、参数的 `Text`；`response.output_item.done` 交 `Outcome`、`End`，当场收块，收尾时不再收。几项可以同时开着，例如先全部 `added`、再逐个完成，块的编号按 `added` 的先后。
6. **哪些思考标成摘要**（施工 THS-1，`decode/summary.rs`）：只有供应商在接口里明说了的标，也就是 `response.reasoning_summary_text.delta` 的字，和项完了时 `item.summary` 里给的整段；`response.reasoning_text.delta` 是原样的思考，不标。不照模型名、供应商名、字的样子猜：摘要的标题是单独一行的加粗，但原样的思考里也会有这样的一行。openai-chat 的三种思考字段、Anthropic 的 `thinking`，流里都没有哪一格说它是摘要，两家都不交这一种增量（Anthropic 的请求里写了 `display: summarized`，`drivers/anthropic.md`，但回来的流和原样的思考是同一种写法，所以也不标）。
   - **什么时候交**：`response.output_item.added` 到的时候还不知道这一项给的是哪一种，所以开块时不说，在第一段字以前另交一次 `Delta::Summary`（`kernel/request.md`「累积器」）；头照第一段字开条目，条目一出现就带得上。
   - **同一项里两种都有的**（少见的中转站）：照第一段字算。两种字接进同一块，这一点和以前一样；先来的是摘要的标着，先来的是原样的不标，后面再来的摘要也不补标，头的条目那时已经开了。
   - **不交的**：空的增量、空的整段（没有字就谈不上是哪一种，只有加密内容的思考也没有这个标记）；指到思考以外的项上的摘要增量（不照协议的中转站），字照旧接在那一块。

**收尾**（`finish`）：

| 情形 | 结果 |
|---|---|
| 流里记下的错 | 照它 |
| `response.completed` | 正常说完 |
| `response.incomplete`，原因 `max_output_tokens` | 正常说完（和 openai-chat 的 `length` 一样） |
| `response.incomplete`，原因 `content_filter` | `content_policy`，原话 `incomplete: content_filter` |
| `response.incomplete`，别的原因 | `other`，原话 `incomplete: <它>` |
| 没见到收尾的事件 | `retryable`，「流断了：没等到 response.completed」 |

正常说完的，开始了的块照编号一块块 `End`；原因是 `max_output_tokens` 的，收完再交一段 `Truncated`（施工 3-10，同 openai-chat）。出了错的不收。

**用量**，取收尾那个事件的 `response.usage`：

| 项 | 取哪里 |
|---|---|
| 命中缓存 `cache_read` | `input_tokens_details.cached_tokens`，没有是 0 |
| 写进缓存 `cache_write` | 0：这一家不报写入，也不另收写入的钱 |
| 没命中 `uncached` | `input_tokens` 减去命中，最少 0 |
| 输出 `output` | `output_tokens`（含思考，思考不另算钱） |
| 思考 `reasoning` | `output_tokens_details.reasoning_tokens`（施工 2-3 再补）；没有的、0 的不写 |

没有 `input_tokens` 的不算用量；只认非负整数。

### 怎么走：出错分类

共用 `classify::classify`，和 openai-chat 一样：错误体 `{"error":{"message":…,"type":…,"code":…}}`。流里的 `error` 事件、`response.failed` 的 `response.error` 是 `{"code":…,"message":…}`，共用的读法先看 `error` 再看顶层，也对得上。

| 状态、错误码 | 分类 |
|---|---|
| 400，`context_length_exceeded`，或者「Your input exceeds the context window」 | `context_too_long` |
| 400，`content_filter`、`content_policy_violation` 这些 | `content_policy` |
| 400 别的 | `other` |
| 401、403 | `auth` |
| 429 `insufficient_quota` | `quota`（额度用完，施工 Q-4 中从 `auth` 里分出来） |
| 429 别的 | `rate_limited`，要等多久照头、照 `try again in …` |
| 500 起 | `retryable` |
| 流里的错、`response.failed`（没有状态），例如 `server_error`、`rate_limit_exceeded` | 大多 `retryable` |

### 样子

**线上的请求**，样本在 `internal/designs/samples/drivers/openai-responses/`，一种写法一个文件，是请求字节加一个换行：

| 样本 | 哪种写法 |
|---|---|
| `plain-text.json` | 只有文字，`instructions`，不发 `tools` |
| `tool-calls.json` | 自己家的 `call_id`、内核的编号、坏的参数写 `{}`、没有输出的占位、`strict:false` |
| `reasoning.json` | 加密的思考回传、空摘要写 `[]`、别家的和没有加密内容的不写、正文和调用的先后 |
| `phase.json` | 带 `phase` 的正文写成完整的 `message` 项，连着的同一种接成一项，不带的照旧写短的那种（施工 ME-2） |
| `media.json`、`media-omitted.json` | `input_image`、`input_file`；不能收的换成占位 |
| `tool-media.json` | 工具结果里的图、PDF 放在 `output` 里 |
| `text-files.json`、`image-names.json`、`image-descriptions.json` | 同 openai-chat 那几份 |
| `empty-tools.json` | 工具面是空的、历史里有调用：`"tools":[]` |
| `effort-level.json`、`effort-off.json` | 思考强度两种写法，接在最后 |
| `max-output.json` | `max_output_tokens` |

探针的每一次请求编码以后的样子：`internal/designs/samples/probe/terminal/openai-responses/`（模型 `gpt-5.4`，没有输出上限、没有思考强度）。

**流**，样本在同一目录的 `streams/` 下：`text`、`reasoning-summary`（两段摘要、加密内容）、`reasoning-encrypted-only`、`function-calls`（两次并行）、`done-only`（只在 `output_item.done` 给整段）、`refusal`、`incomplete-max-tokens`、`incomplete-content-filter`、`failed`、`error-event`、`unknown-item`（不认的项 `image_generation_call`，施工 DSR-4 起 `web_search_call` 认得了，样本换成它）、`cut-off`、`bad-json`、`no-completed`（没等到收尾的事件）、`arguments-dropped`（增量丢了字，整段是对的）、`reasoning-text`（施工 THS-1：只有 `reasoning_text` 的原样的思考，里面有单独一行加粗的，不带标记）、`phase`（施工 ME-2：2026-12-10 经 opencode go 录下的 muse-ember-1.1-free 的真实的流，思考、带 `phase:"commentary"` 的正文、一次调用；编号、加密的思考换成了假的，网关的计费明细去掉了）。另有 `deepseek-web-search.sse`（施工 DSR-4）：2026-11-19 从 DeepSeek 官方 Responses 接口录下的真实的流，声明了 `deepseek_web_search`，里面有 6 项 `web_search_call`（两次搜索、四次读网页，其中一次失败）、穿插的思考、带 `url_citation` 的正文和 `server_tool_use` 用量；只有公开的搜索结果。它有 19 万字节，所以不进上面那一份逐字节比对和逐字节切开的名单，由 `openai_responses_web_search.rs` 单独断言。

**给模型看的几句**：没有新的，照 `DriverTexts`；`tool-attachments.txt`、`tool-attachments-only.txt` 这一家不用。

### 出错

| 什么时候 | 分类 | 怎么说 |
|---|---|---|
| 编码要的 blob 执行器没交进来（有、却读不了的；存处里没有的执行器先换成了字，施工 BL-1，同 openai-chat 第 9 条） | `EncodeError::MissingBlob` | 同 openai-chat |
| 流里有一段解不开 | `bad_stream` | `流里有一段不是 JSON：<前 200 个字>` |
| 流完了才冲刷出来的一段解不开 | `retryable` | `流断在半段 JSON 上：<前 200 个字>` |
| 没等到收尾的事件 | `retryable` | `流断了：没等到 response.completed` |
| 说完了可是不完整 | 见收尾那张表 | `incomplete: <原因>` |
| HTTP 出错、流里报错 | 见出错分类 | `HTTP <状态>: <原话>`，或者原话 |

### 守着它的

| 测试 | 守哪几条 |
|---|---|
| `crates/miyu-drivers/tests/openai_responses.rs` | 只有文字；顶层的先后；`instructions` 空的不发；工具面三种情形、`strict:false`；工具调用的编号、参数兜底、没有输出的占位；assistant 的几项照块的先后；每一项的位置 |
| `crates/miyu-drivers/tests/openai_responses_hosted.rs`（施工 DSR-3） | 供应商工具声明按顺序接在函数工具后面；没有函数工具的也写 `tools`；名字转义；留着历史的编码和整份编码一字不差，前后两次 `hosted` 不一样时各是各的；空的不加字节；openai-chat、anthropic 有没有 `hosted` 都编出同样的字节 |
| `crates/miyu-drivers/tests/openai_responses_reasoning.rs` | 加密的思考回传、空摘要、别家的和没有加密内容的不写；思考强度两种写法接在最后，没写的一个字节不加；`thinks` 是真的、没写强度的只加 `include`，有档位、`off` 的和以前一样（施工 ME-2） |
| `crates/miyu-drivers/tests/openai_responses_media.rs` | 图片、PDF、不能收的占位；工具结果里的图、PDF；文本文件、带名字的图片、替它看的图和 openai-chat 一样；缺 blob 报错 |
| `crates/miyu-drivers/tests/hosted_tool.rs`（施工 HT-2，三个驱动共用一份） | 供应商侧工具在它原来的位置写成那一段字，和样本 `hosted-tool.json` 一字不差；先后、转义、截在字的边界上、以前造的快照不写它（`drivers/openai-chat.md`「守着它的」） |
| `crates/miyu-drivers/tests/openai_responses_web_search.rs`（施工 DSR-4） | 真实的流解出来：块的先后、工具名（搜索两块、打开网页四块）、参数是 `action` 原文、结果的字（含失败的那一项）、不带私有数据、思考和正文不变；切开喂一样；编码回去六块都写成那段字、接进上一轮的正文，没有原样带回的项，留着历史的编码和整份编码一字不差；没有 `kind` 的叫 `web_search`，打开网页、在网页里查找的叫 `deepseek_read_url` |
| `crates/miyu-drivers/tests/openai_responses_phase.rs`（施工 ME-2） | 真实的流里带 `phase` 的正文交私有数据；只在 `output_item.done` 给的也收、值照原样、空的不交；编码写成完整的 `message` 项、同一种接成一项（样本 `phase.json`）；同一条回复里调用后面的 `commentary` 不写 `phase`、`final_answer` 照写；老日志读回来的正文、别家的 `phase` 编出的字节和以前一样 |
| `crates/miyu-drivers/tests/openai_responses_summary.rs`（施工 THS-1） | 第 6 条：同一项里先摘要后原样的标、先原样后摘要的不标，字都接在同一块；空的摘要不标，只有它的不留；指到正文那一项上的不标、累积器收得下。带不带标记，openai-chat（两种兼容写法）、Responses、Anthropic 编码出来一字不差（`the_mark_never_changes_what_is_sent`） |
| `crates/miyu-drivers/tests/openai_responses_streams.rs` | 流的样本，标没标摘要也写在里面（施工 THS-1）；从哪里切开喂都一样；解出来的编码回去：`call_id`、加密内容原样；驱动的接口走一遍；`finished()` 在收尾事件以后才说是 |
| `crates/miyu-assemble/tests/probe.rs`、`random_logs.rs`、`tests/support` | 加 Responses 的脸：每个探针、每段随机日志的每一次请求编码以后是上一次的前缀延伸；主会话（`terminal`）的存档多 `openai-responses/` |
| `crates/miyu-session/tests/route_responses.rs` | 路由照供应商的 `driver` 造驱动：发到 `/responses`、带 `Bearer`；输出上限不替它填、写了的照它；思考强度照这一家的写法；有思考档位的模型没配强度只发 `include`、没有档位的不加（施工 ME-2）；回来的流照这一家解；会话标识（施工 RCA-2）：不写配置就带、主请求和旁路请求同一个值、不写文件，用户写了同名头的照用户的、请求体照旧，一次性调用和 openai-chat 不带，载入后不变、分叉沿用来源的，出厂的 DeepSeek 档案下同样带 |
| `crates/miyu-drivers/tests/openai_responses.rs` 的 `responses_affinity_key_is_written_fresh_even_when_reusing_history`（施工 RCA-1） | 缓存键从头编码和复用历史时一字不差，换了、去掉都不沿用旧值 |
| `crates/miyu-models/src/headers/tests/thread.rs`（施工 RCA-2） | 会话标识：固定种子的期望值、版本和变体位、和种子不同、不同种子不同、不是 UUIDv7 的种子照固定时间 |
| `crates/miyu-models/src/provider/tests.rs`、`facts/tests.rs` | `openai-responses` 认得了、没有开关，目录有开关的模型也不多 `off` |
| `crates/miyu-core/src/models/tests.rs` | 出厂的档案有 `[providers.openai]` |

### 真模型实测

合并前主会话做，结果记进施工单：

1. **要什么**：一个 OpenAI 官方的 key，或者 opencode Zen 的 key（Zen 上的 GPT 走这个驱动；它的免费模型里也有走这种写法的，免费名单常变，到时候照目录挑）。仓库里都没有，要项目主人给一个 key 或者端点。走 Zen 的要等 8-14 的头和占位工具，或者先在配置里手写固定的 `x-opencode-*` 头、在带 `shell`、`read` 的终端会话里测。
2. **怎么配**：`[providers.openai]` 写 `driver = "openai-responses"`、地址 `https://api.openai.com/v1`、`key = { secret = "openai" }`，`miyu provider login openai`；`models.chat` 指一个现役的会思考的模型。临时的 `MIYU_HOME`。
3. **缓存命中**：带工具的会话跑三轮（system 加工具面够 1024 token），照 `model.called` 的用量填表：后一次请求的命中约等于前一次的输入（按 128 取整）。命中掉了的，拿两次请求的字节比，找第一处不同。
4. **思考**：配一档（例如 `low`），跑一轮工具循环：不报 400（加密的思考原样回传了，没有「找不到这一项」的错），头上看得到摘要；配 `off`（目录写 `none` 的模型），确认不思考。
5. **附件**：人附一张图、一个 PDF；让她用 `read` 读一张图。
6. **打断、出错**：说到一半打断再接着说；故意写错 key，分类是 `auth`。

### 要实测确认的

- `function_call_output` 的 `output` 写成几段（带图、PDF）收不收。不收的话改成照 openai-chat 挪到后面的一条 user，改图纸再改代码。
- 回传的 `reasoning` 项要不要 `id`、带了 `id` 在 `store:false` 时会不会去找（我们定的是带 `id` 和加密内容）；`function_call` 不带 `id` 行不行。
- assistant 的字写成一个字符串收不收（预期收）。
- 没通过组织验证的账号要 `summary` 会不会报错。会的话 `summary` 做成档案里的一格，改图纸。
- 工具面是空的、历史里有调用时 `"tools":[]` 收不收。
- 这一家的流真的没有 `[DONE]`；Zen 上的 Responses 认不认 `include`、`store:false`。
- 换了思考强度，服务端的前缀缓存掉不掉（「缓存」第 5 条）。

### 起草时定的

技术细节照推荐定的（2026-10-02 起草）：

| # | 定了什么 | 为什么 | 别的选法 |
|---|---|---|---|
| 1 | 不存对话：`store:false`、每次带全部历史、不用 `previous_response_id` | 对话的真相只在我们的日志里；撤销、压缩、换端点都照我们自己的；前缀照我们的规矩稳 | 用服务端存的对话：一换端点、一撤销就对不上 |
| 2 | system 写进 `instructions` | 这一家的标准写法，永远在最前面 | 写成第一项 `developer` 消息 |
| 3 | `strict` 一定写假的 | 这一家默认严格，我们的参数格式有可选参数，严格了要么报错、要么逼她每个参数都填 | 不写：靠默认，默认会变 |
| 4 | 工具结果里的图、PDF 放在 `output` 里 | 放在原处，她知道是哪次调用的 | 照 openai-chat 挪到后面 |
| 5 | 思考只在配了档位时要摘要、要加密内容、回传 | 不知道会不会思考的模型发 `reasoning` 会报错；`Call` 不多一格 | `Call` 加「会思考」一格，没配也回传（第 12 条） |
| 6 | 回传的思考带 `id` 和加密内容，工具调用不带 `id` | 思考项的 `id` 在接口的格式里是必写的，有加密内容就不用服务端存；调用的 `id` 可写可不写，写了服务端会去找 | 都不带 `id`、都带 `id` |
| 7 | 一项开一块；一项里几段摘要用空行接成一块 | 和 openai-chat 一样一块一段字；回传时一项一块对得上 | 一段摘要一块：回传时拆不回一项 |
| 8 | 工具调用的编号只用自己家私有数据里的 `call_id` | 同 Anthropic：别家的编号写法不一定收 | 原样用别家的 |
| 9 | 出错分类共用一份 | 错误体和 openai-chat 一样 | 另写 |
| 10 | 起初不发 `prompt_cache_key`；RCA-2 起会话的请求一律发，和 `session-id`、`thread-id` 同一个值（见「缓存」） | 参考客户端无条件发；有的服务靠会话标识分配上游 | RCA-1 的供应商开关：项目主人不要开关（2026-12-15） |
| 11 | 一张图算多少 token 照策略的固定数 | 官方公式随模型变，先不做 | 照官方公式 |
| 12 | 没配思考强度的什么都不加：不要摘要、不要加密内容、不回传（2026-10-03 主会话照 8-12 项目主人定的 A 定，原「要项目主人拍板的」第 1 题）。施工 ME-2 改了一半（2026-12-10 项目主人定，照文档发）：有思考档位的模型没配强度也要加密内容、回传（`Call.thinks`），摘要照旧不要 | 和 Anthropic 一个规矩，`models.md` 定的第 12 条；想看思考的在头上选一档 | 会思考的模型没配也要摘要、回传：`Call` 多一格，三个驱动都改 |

### 还没有的

- 连接预热（Responses 的 WebSocket，`15-模型与供应商.md` 第五节）、`previous_response_id`。
- 服务端工具里，只认得 `web_search_call`（施工 DSR-4）；其他种类的项（`file_search_call`、`code_interpreter_call` 这些）仍然不认。
- 一张图的官方公式（`ImagePrice`）：现在照策略的固定数。
- 列模型的窗口：官方的列表不报，照目录。

### 施工时定的

8-13 施工时照推荐定的（2026-10-03 主会话施工时定，写进了正文）：

| 定了什么 | 为什么 | 别的选法 |
|---|---|---|
| `response.output_item.done` 来了、`added` 没来过的那一项，照 `done` 里的 `item` 开一块再补 | 只在 `done` 给整段的网关可能连 `added` 都不发；照样开块不丢话 | 没开的不理：那一项的话就丢了 |
| 思考的第二段摘要先接一个空行，只在前面已经流过字时接 | 第一段的 `summary_index` 不一定是 0；一项开头不多一个空行 | 照 `summary_index` 大于 0 就接 |
| `response.incomplete` 没写原因的，原话 `incomplete: unknown`，分类 `other` | 不该发生；照不认的原因算 | 当正常说完 |
| `response.failed` 交给出错分类的是 `response` 那个对象（审图时改的） | 共用的分类先找 `error` 一格 | 整段 `data`：原话是整段 JSON |
| 流里的错没有状态，限速的说法也照可重试算、要等多久照原话（共用的分类） | 和 openai-chat 流里的错一样 | 这一家另算 |
| 工具调用的参数不照增量交，攒到这一项完了照整段交（`output_item.done` 的 `arguments`，再是 `function_call_arguments.done` 的，再是攒的增量） | 2026-10-03 实测项目主人给的中转站：增量丢了开头的 `{"`，整段是对的，她连调了十几次都参数不对；没收全的调用本来就执行不了，晚一点交不丢东西（样本 `arguments-dropped`） | 照增量交：中转站坏了她就一直调不成 |
| 中转站给的思考摘要没有加密内容：留着字给人看，不回传 | 没有加密内容，`store` 是假的，这一家认不出这一项 | 写成一块字回传：她会当成自己说过的话 |
| `phase` 存进正文块的私有数据，值照原样（施工 ME-2，2026-12-10） | 内核不解读私有数据，别的驱动不理它，旧日志没有这一格、字节不变；文档说以后可能有别的值 | 只认 `commentary`；另加一种块 |
| 同一条回复里调用后面的 `commentary` 不分模型都去掉 `phase`（施工 ME-2，2026-12-10 项目主人定） | opencode PR #65774 实测 Muse 收到报 400；照模型名认要一份名单；碰得到的只有「调用、说话、再调用」这一种排法，GPT 丢掉的只是这一小段的 `phase` | 照 opencode 只对 Muse（`meta` 供应商、模型名里有 `muse-`）去掉 |

### 要跟着改的别的页

8-13 都改了：`models.md`（「施工时定的」8-13 那张表、正文几处）、`drivers/openai-chat.md`、`kernel/request.md`（`stable` 那一行）、`05-内核接口.md` 第七节、探针；施工图合进 main 时补。下表是起草时列的：


| 页 | 改什么 |
|---|---|
| `models.md` | 认得的驱动多 `openai-responses`（`miyu_models::provider::Driver`、`parse`）；「十一、思考强度」第 1 条：这一家没有开关，`off` 只从目录的 `none` 来；档案加 `[providers.openai]`（驱动、地址）；「驱动要守的约定」第 13 条写上这一家的写法 |
| `drivers/openai-chat.md` | 「还没有的」删掉 Responses |
| `kernel/request.md` | 缓存标记两处这一家不用，指过来 |
| `05-内核接口.md` 第七节 | 加「Responses 接口怎么编码、解码」两张表，照这一页 |
| `crates/miyu-assemble/tests/support` | 探针、随机日志多一张 Responses 的脸 |
| `internal/construction/施工图.html` | 8-13 那一块 |

### LL-4 客户端检索（设计 25 W13）

原生模式下用 execution 为 client 的 tool_search 取代两个兼容入口。把客户端 tool_search_call 的对象参数交给 plugin_search，保存供应商调用编号和种类。重放时按原调用和历史结果追加 tool_search_output，工具是 defer_loading 的函数。服务端检索不交本地执行。
