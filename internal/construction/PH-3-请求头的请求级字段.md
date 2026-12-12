## 施工单 PH-3：供应商请求头填上这一次的模型、窗口、最大输出

状态：做完，等合。

### 为什么

有用户的请求要经过中转代理，代理靠请求头知道这一次请求的模型、上下文窗口、最大输出。`providers.<id>.headers` 的值是模板，以前只认 `{session_digest}`、`{secret:<名字>}`、`{env:<变量>}`，写不出这些。

设计已定：

1. 新认 `{model}`、`{context_window}`、`{max_output}`，发请求那一刻照这一次请求的实际值填。`{model}` 是真发给上游的模型名（供应商那边的叫法，请求体 `model` 那个），另两个是十进制的 token 数。
2. 用到的哪一格这一次没有值（窗口、最大输出不知道，或者根本不是一次模型请求），这条头整条不发，不发空值、不报错，别的头照发。
3. 没有请求级信息的路径（`provider.test`、查额度、远程 embedding）照第 2 条，只用旧占位的头逐字节不变。
4. 认不出的 `{…}`、没配对的括号照旧在读配置、读档案时报错，报错不带值，列出的能写的占位加上新的三个。
5. `{secret:}`、`{env:}` 取不到照旧是 `Unfilled`。
6. 没用到新占位的配置，发出去的头逐字节不变。

### 改了什么

1. 模板（`crates/miyu-models/src/headers.rs`、新的 `headers/request.rs`）：`Piece` 多一种 `Field`（`Field::Model`、`ContextWindow`、`MaxOutput`），`KNOWN` 加上三格。`fill` 照种子换、照 key 的取法取密钥，交回 `Filled`：换好的字和等请求填的格；`Filled::finish(Option<&Sent>)` 照这一次的 `Sent { model, context_window, max_output }` 填，哪一格没有值、或者没有 `Sent` 的交 `None`（整条不发）。没用到新格的 `finish` 交回的和以前 `fill` 交的一个字节不差。`Filled` 的 `Debug` 不写值。
2. `Provider::headers`（`provider/written.rs`）交 `Headers { plain, waiting }`：没用到新格的进 `plain`，现在就能发；用到的进 `waiting`，等真发时填。用到新格的头引用的密钥照样取，取不到的照旧 `Unfilled`。`Headers` 的 `Debug` 只写名字。
3. 路由（`crates/miyu-session/src/route/`）：
   - `choice.rs`：`plain` 照旧挂到端点上，`waiting` 留在候选里（`Choice::waiting`）。扩展驱动的候选照旧不带另配的头（`extension.rs`）。
   - `base.rs` 的 `ready`：照真发的那个模型的资料记下窗口、最大输出（`facts.window`、`facts.max_output`，和这一轮的限额 `limits` 同一个来源），连同 `waiting` 放进 `Ready::waiting`（新的 `sent_headers.rs` 的 `Waiting`）。
   - `exchange.rs`：输出上限照窗口剩下的压过以后（`capped`），`Waiting::on` 照这一份调用的模型名、输出上限（没写的照模型资料）填好，接在端点已有的头后面；没有要等的头的照原样借出端点。
   - `endpoint.rs`（试一家、远程 embedding）、`quota.rs`（查额度）只取 `plain`。
4. 文档：蓝图 `models.md`（代码表两行、供应商那张表的 `headers`、「怎么走」第一条第 4 条、测试表一行、「PH-3 施工时照推荐定的」一张表）、`config.md`（配置项表、参考文件的样本块）、`crates/miyu-models/src/settings.rs` 的注释、`docs/zh/guide/config-keys.md`、`docs/en/guide/config-keys.md`、三种语言的 `resources/core/human/*.json`；样本照 `MIYU_SAMPLE_WRITE=1` 重新生成。

### 施工时照推荐定的

- 分两步换（挑候选时换种子、取密钥，真发时填三格）：输出上限到发的那一刻才定，快满时照窗口剩下的压。
- `{max_output}` 照写进请求的；请求没写的（照供应商默认）照模型资料的最大输出，资料也没有的整条不发。
- 用到新格的头，引用的密钥在任何路径上都照样取：取不到就是这一家没配好，和这一次发不发这条无关。
- 用到新格的头接在别的另配的头后面挂；没有这种头的走原来那条路，不拷端点。

### 不做什么

- 扩展提供的驱动照旧不带另配的头。
- 远程 embedding 的请求虽然也有模型名，照设计第 3 条当没有请求级信息，不填。
- 不加别的请求级占位（例如思考强度、用途）。

### 验收

- `cargo test -p miyu-models --lib -- headers:: provider::tests`：新测试 `headers::tests::request::each_field_is_filled_from_the_request`、`a_missing_value_drops_the_whole_header`、`mixed_with_the_digest_and_secrets`、`a_waiting_header_still_needs_its_secret`、`the_new_fields_pass_the_check_and_others_still_fail`、`templates_without_the_new_fields_are_unchanged`，`provider::tests::written::request_fields_wait_for_the_request`；原有的头模板、另配的头的测试照旧过。
- `cargo test -p miyu-session --test all -- route_request_headers route_written_headers route_quota route_zen`：新测试 `route_request_headers` 四条：一次性调用发出的头带上 `m1`、窗口、写进请求的输出上限，没写的照模型资料；窗口、最大输出不知道的那两条不发、别的照发；试一家（列模型 404 后发一句）、查额度不发这几条、`x-trace` 照发。
- 退回修复（测试留着）：模板不认新格，`headers::tests::request` 五条、`request_fields_wait_for_the_request` 红；`Waiting::on` 不挂头，`a_model_request_fills_the_model_window_and_max_output`、`a_header_without_a_value_is_not_sent` 红。
- `cargo xtask check` 全过。

### 风险

- 模型名里有 HTTP 头不收的字（非 ASCII）时，这一次请求发不出去，报错照 HTTP 执行器对另配的头的说法；密钥值里有这种字时以前也是这样。
- 请求没写输出上限、模型资料也没有最大输出的 anthropic 请求，驱动自己写兜底值，这时 `{max_output}` 的头不发。
