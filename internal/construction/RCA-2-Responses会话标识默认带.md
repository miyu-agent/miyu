# RCA-2　Responses 会话默认带会话标识

状态：待审（2026-12-15）。接在外部贡献者的 RCA-1（PR #116）后面，他的提交原样保留。

## 目的

RCA-1 给内置 `openai-responses` 驱动加了一个默认关闭的供应商开关 `session_affinity`，打开后每个会话生成一个 UUIDv7 存进会话目录，请求带两个头和 `prompt_cache_key`。项目主人 2026-12-15 定：不要开关，照参考客户端的做法默认就带。

依据：Codex（openai/codex 提交 50c90d2e9294930c2a5ee77eb106498f1e2a096e）拼 Responses 请求体时无条件带 `prompt_cache_key`（默认照会话编号，`codex-rs/core/src/client.rs`），无条件加 `session-id`、`thread-id` 两个头（小写，`codex-rs/codex-api/src/endpoint/responses.rs`），不看供应商，用户配置里没有开关。我们实测过，Miyu 的请求在不分流的线路上缓存命中已经到顶，差在有的服务靠会话标识分配上游。所以这是和参考客户端行为一致，不是给哪一家做的适配。

## 蓝图改哪几节

- `drivers/openai-responses.md`「缓存」：会话标识那一段整段改写（三样同值、怎么算、不存文件、谁不带、同名头、升级、DeepSeek）；「在哪」「守着它的」各加两行；「起草时定的」第 10 条改成现在的做法。
- `models.md`：供应商设置表去掉 `session_affinity`；「怎么走」第一条第 4 条加一句；「在哪」加 `headers/thread.rs`。
- `config.md`、`store.md`：去掉 RCA-1 加的配置项和编号文件。
- 设计 `15-模型与供应商.md` 第二节加一条。
- 用户文档 `docs/{zh,en}/guide/models.md`「手写一家供应商」加一段；`config-keys.md` 去掉那一行。

## 做法（技术细节，按推荐定）

1. 去掉开关：设置项、`Provider.session_affinity`、配置清单的样本、三种语言的字、测试夹具里为它补的默认值。
2. 标识照路由已有的种子算（`miyu_models::headers::responses_thread`）：种子就是 `{session_digest}` 用的那一个，会话编号，分叉出来的照来源会话（施工 FC-1）。形状是合法的 UUIDv7 文本，因为参考客户端发的就是 UUIDv7。前 48 位是种子自己的毫秒数（不是 UUIDv7 的照 `FIXED_MS`），其余照 `SHA-256("responses-thread:" + 种子)` 的前 10 个字节，再设版本和变体位。不等于会话编号本身，同一个种子永远同一个值。例：种子 `01a134bc-a180-7274-a8cd-9f7767ba6044` 得 `01a134bc-a180-76f9-97be-47fffd2aeb30`。
3. 不存文件：造路由时算好一个 `Arc<str>`。重启以后种子不变，值就不变，用不着读写会话目录，也就没有文件坏了、读不出时怎么办的分支。
4. 分叉沿用来源会话的标识（RCA-1 是另建）：分叉的前缀和来源一样，上游认同一个标识才吃得到来源的缓存，和 `{session_digest}` 一个道理。
5. 哪一次带：发之前看这一次真用的说话者是不是内置的 Responses 驱动（`Speaker::Builtin` 且家族名是 `openai-responses`），不另在 `Ready` 里存一个布尔。会话入口（主请求、旁路请求）才走这一步，一次性入口、`provider.test` 不走。
6. 用户或档案的 `headers` 已有同名头（不分大小写，连发送时才填的模板也算）的不加、不盖；请求体的缓存键照旧是算出来的值。这条 RCA-1 已经做了，保留。
7. 去掉 RCA-1 第三个提交加的 Codex CLI 样式 `User-Agent`：它挂在开关上，开关没了它无处可挂；参考客户端的做法里要照的只有这三样，默认把所有 Responses 请求的 UA 换成另一个客户端的不在这一步的决定里。要不要另做，另起一步问项目主人。
8. 以前开的会话：传输层的改动，升级后走 Responses 的会话也带上，和 MO-1 的输出上限同类，不进策略快照。请求指纹只算工具面、system、消息，不算请求体的这一格和请求头，升级后第一次请求不会报前缀差异。
9. DeepSeek 联网搜索那条线（档案 `[providers.deepseek]` 的 `search` 要的是 openai-responses）同样带。2026-12-15 实测 DeepSeek 官方 Responses 接口接受这三样（不带、只带缓存键、只带两个头、三样都带，四组请求都 200），所以不留关掉的退路；以后真遇到拒收的服务，再加档案里的开关。

## 不做什么

不加任何开关或档案项，不替供应商选上游，不发 `originator` 等别的客户端标识，不改别的驱动和一次性调用，不改 RCA-1 的施工单。

## 验收

1. `crates/miyu-models/src/headers/tests/thread.rs`：固定种子的期望值（照 Python 算）、版本和变体位、和种子不同、不同种子不同、不是 UUIDv7 的种子照固定时间。
2. `crates/miyu-session/tests/route_responses.rs` 的六条 `responses_session_ids_*`：不写配置就带、主请求和起标题的同值、不写文件、`User-Agent` 照旧；同名头照用户的、请求体照旧；一次性调用不带；openai-chat 不带；载入后不变、分叉沿用来源的；出厂 DeepSeek 档案下照样带。
3. `crates/miyu-drivers/tests/openai_responses.rs` 的 `responses_affinity_key_is_written_fresh_even_when_reusing_history` 保留：从头编码和复用历史一字不差。
4. 变异先红后绿：不写请求体键、不加头、分叉换成自己的编号、盖掉用户写的同名头，各让上面的测试红。
5. `cargo xtask check` 全过。真模型下看实际发出的头和请求体由主会话在沙箱里做。

## 风险

有的服务可能拒收多出来的字段或头：参考客户端一直这样发，DeepSeek 官方也实测接受，真遇到了再加档案里的开关。同一会话请求过的各家 Responses 供应商看到的是同一个标识，它照会话编号算、不可逆，不带本机路径或会话编号原文。
