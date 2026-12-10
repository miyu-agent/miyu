# ME-2　回传 assistant 消息的 phase

状态：已完成，等项目主人验收（2026-12-10）。

## 目的

OpenAI Responses 驱动照 Meta 和 OpenAI 的官方文档，把模型在工具调用前说的话带的 `phase` 存下来，回放时原样带回；会思考的模型没配思考强度也要加密的思考（`include`）。ME-1 实测：muse-ember-1.1-free 经 opencode go，Miyu 原来的写法在 10 步的工具任务第 3 步只说一句过渡语就结束；同一段 8 轮历史，带 `phase` 6/6 接着调工具，不带 0/6。

## 蓝图改哪几节

- `kernel/blocks.md`：`text` 块多一格 `private`（可以没有，没有的不写，旧日志一字不差），`Text::new` 造没有私有数据的；`Private` 的例子、第 9 条；测试表。
- `kernel/request.md`「累积器」第 2、3 条：`Private` 每种块都能给，正文带着它拼；出错表去掉「正文块没有私有数据」；测试表加 `accumulate/tests/text_private.rs`。`kernel/session.md` 的 `bad_stream` 那一行同样去掉。
- `drivers/openai-responses.md`：「在哪」加 `phase.rs`；「编码」第 4 条带 `phase` 的正文写成完整的 `message` 项、同一种才接、供应商侧工具那段字跟着后面的正文、调用后面的 `commentary` 不写；「解码」表里 `message` 的 `added`、`done` 两行；「思考强度」表和第 3 条、`Call.thinks`、「起草时定的」第 12 条；「样子」两份样本；「守着它的」；「施工时定的」ME-2 两行。
- `models.md`「驱动要守的约定」第 13 条：Responses 没配强度、有思考档位的只发 `include`。
- `extensions.md` 第 2 条：交给扩展驱动的请求里，正文块上别家的私有数据也拿掉。协议参考 `docs/*/reference/extensions.md` 的 `private` 增量：正文块也能带。

## 定了的

1. **`include` 照文档发**（2026-12-10 项目主人定，经 core1 转）：推翻「起草时定的」第 12 条的一半，有思考档位的模型没配强度也要加密的思考；摘要照旧不要。会不会思考照资料的思考档位认（`Facts::levels` 不空：目录的 `reasoning_options`、手写的 `reasoning`），目录只写了 `reasoning: true`、没写档位的模型不算。
2. **调用后面的 `commentary` 不分模型都去掉 `phase`**（2026-12-10 项目主人定）。opencode PR #65774 只对 Muse（`meta` 供应商、模型名里有 `muse-` 一段）去掉，OpenAI 收原样的；照模型名认要一份名单，只有一条回复里先调工具、再说话、再调工具才碰得到，GPT 那边丢掉的只是这一小段的 `phase`。
3. **`phase` 照原样存、照原样回传，不只认 `commentary`**。DeepSeek 官方 Responses 接口的回答带 `phase:"final_answer"`，新会话里那一项写成完整的 `message` 项带着它；项目主人要求合并前用 DeepSeek 实测一轮，结果见「验收」。

## 不做什么

- 老会话不推断 `phase`（2026-12-10 项目主人定）：以前的日志里正文没有私有数据，编出来的请求一个字节不变。
- 别的驱动（openai-chat、anthropic）不认正文的私有数据，字节不变；`Call.thinks` 只有 openai-responses 认。
- 不把 `thinks` 交给扩展驱动。

## 验收

- 新测试先在不修的代码上跑过，红；修了以后绿（只退源码不退测试）：内核 `accumulate::tests::text_private` 三条，驱动 `openai_responses_phase` 四条（老日志那一条两边都绿）、`openai_responses_streams::every_stream_matches_its_sample`、`openai_responses_web_search::decoded_searches_are_written_back_as_text`，`miyu-session` 的 `a_text_s_foreign_private_data_is_stripped`；`include` 那两条（驱动 `a_thinking_model_without_an_effort_asks_only_for_the_encrypted_thinking`、路由 `a_thinking_model_asks_for_the_encrypted_thinking_without_an_effort`）。
- 本地估算（`estimate.rs`，`compaction.md` 第二条第 2 条）把正文块的私有数据照原样的 JSON 字节算进去：`estimate::tests::a_text_s_private_data_is_counted` 改前红、改后绿，单独一个提交。
- 请求形状探针、驱动样本：设上 `MIYU_PROBE_WRITE=1` 重写一遍，原有的存档一个字节不变，只多 `phase.json`、`streams/phase.sse`、`streams/phase.txt` 三份新样本。
- 门禁全过。
- 真机（2026-12-10，muse-ember-1.1-free 经 opencode go，请求体用这一步的驱动编、回复用这一步的驱动解，假工具照 ME-1）：两轮 10 步的工具任务都走完、最后一次给出原因；对照把正文的私有数据拿掉、不发 `include`，第 3 步只说「步骤3：读取 bilibili-live/SKILL.md。」就结束。「调用 → commentary → 调用」的历史照这一步编出来回 200，照原样带着 `phase` 回 400。一共 27 次请求。
- DeepSeek 实测（2026-12-10，项目主人的 key，官方地址，`deepseek-v4-flash`，请求体用这一步的驱动编，余额前后都是 4.02 元）：第一轮照开了 deepseek-responses 联网的样子发（声明 `deepseek_web_search`、`high`），200，搜了两次，回答带 `phase:"final_answer"`；第二轮把它写成完整的 `message` 项回放再问一句，200。「调用、commentary、调用」的历史去掉第二段 `phase` 和照原样带着都回 400（No tool output found），和 `phase` 无关。另用改前的写法（不带 `phase`）把第二轮再发一次对照，200。两种写法下模型都在思考里怀疑上一轮的搜索结果是编的：新写法这一次去调 `shell` 核实，旧写法直接答了版本号，各只有一个样本，看不出和 `phase` 有关。一共 5 次请求，照官方高峰价约 0.0032 美元。

## 风险

- 正文块多了一格：旧版本读到新日志，照「认识的种类多出来的格不管」丢掉它，下一次请求少了 `phase`，和以前一样。
- 扩展驱动交回正文的私有数据以前算坏增量，现在收下；只回给同一个家族。
- DeepSeek 官方接口在「工具调用、一段正文、工具调用」的历史上回 400（No tool output found），带不带 `phase` 都一样，是这种排法本身的问题，不是这一步引入的；DeepSeek 自己的回复里没见过这种排法。
