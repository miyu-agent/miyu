## 施工单 PH-3：另配的请求头认请求级字段

状态：做完，等合。

### 为什么

PH-1 之后，另配的头（档案里的、`providers.<id>.headers` 里的）只认 `{session_digest}`、`{secret:<名字>}`、`{env:<变量>}`。项目主人要的是「支持任意自定义请求头」：同一个供应商转给不同模型时，要能按这一次真发的模型写头（上游路由、实验分组、灰度都靠这个），也要能带上模型的窗口和最大输出。模板在配置里只有占位，发请求的那一刻才换。

### 改了什么

1. 模板（`crates/miyu-models/src/headers.rs`）：除 `{session_digest}`、`{secret:<名字>}`、`{env:<变量>}` 外认 `{model}`、`{context_window}`、`{max_output}`。`check` 的原话里 `KNOWN` 跟着列全，报错照旧只带供应商、头名、第几个占位，不带值。
2. 换值的上下文（同文件）：`Context { seed, model, window, max_output }`，`Context::of_seed(seed)` 给只有种子的地方用（模型三格为空）。`fill` 改成 `fill(template, &Context, secret)`，`Piece::Field(Field)`，`Field::{Digest, Model, Window, MaxOutput}`；资料里没有窗口、最大输出的模型换成空串（不报错、不发 `no_model`）。
3. `Provider::headers`（`crates/miyu-models/src/provider/written.rs`）：改收 `&headers::Context`。
4. 四处调用：挑候选（`crates/miyu-session/src/route/choice.rs`）从 `crates/miyu-models/src/facts.rs` 的 `facts` 取这次选中的模型的窗口、最大输出，组成 `Context`，seed 照旧用 `seat.seed`；试一家、远程 embedding（`route/endpoint.rs` 的 `reach`）和查额度（`route/quota.rs`）只有种子，用 `Context::of_seed`。effort 不进来：它在 `route/base.rs` 的 `ready()` 里才算出来，挑候选时拿不到最终值。
5. 文档：蓝图 `models.md`（代码表 `headers.rs` 行、供应商表的 `headers` 行、「怎么走」第 4 条）、`docs/zh/guide/config-keys.md`、`docs/en/guide/config-keys.md` 的 `providers.<编号>.headers` 行。

### 不做什么

- effort 不进头的上下文（挑候选时还没有最终值）。

- 扩展提供的驱动照旧不带另配的头。

### 验收

- `cargo test -p miyu-models --lib -- headers`：`request_fields_are_filled_from_the_context`（有窗口、最大输出时照资料换，没有时换成空）、`only_the_written_placeholders_go_in_braces`（`KNOWN` 列全后错误原话带 `{model}`）、既有的 `every_piece_is_filled_from_the_seed` 等照旧过。
- `cargo test -p miyu-models --lib -- provider`：`request_fields_ride_on_the_request`（`written.rs` 的 `headers` 交出的值照 `Context` 换）。
- `cargo test -p miyu-session --test all -- route_written_headers`：`request_fields_are_filled_when_sending`（`x-model: model={model}` 发出去是 `model=m1`，窗口、最大输出资料里没有，换出来是空的）；既有的密钥、环境变量两条照旧过。
- 退回修复（测试留着）：不认 `{model}` 那一组、`fill` 不看 `Context`、挑候选不给窗口，对应的测试都红。
- `cargo xtask check` 全过。

### 风险

- 头的值里带模型的窗口、最大输出是模型资料，不是秘密；`{model}` 是模型编号，按「另配的头一律当敏感」照旧走 `miyu-http`。
- 档案里的头（`resources/models/profiles.toml` 的 `[providers.*].headers`）只写死值，不认这些字段；要按请求写头只能写在配置里。
