## 施工单 MC-2：旁路请求定思考强度

状态：做了（2026-12-17），等合。行为由主会话定（派工单第 1 到 6 条），其余只有技术细节，按推荐定。

编号：派工单写的是 MC-1，可 MC-1 已经是「换了模型当场报新的」（`MC-1-换模型当场报新的.md`），蓝图里也有好几处「施工 MC-1」指它。为了不让一个编号指两件事，这一步记成 MC-2；分支名照派工单的 `step/MC-1-旁路请求定思考强度`。

### 目的

扩展的判官这类旁路请求每分钟问好几次，只要一个很短的判断。实测同一份请求在 deepseek flash 上：照配置的思考强度 10.7～11.3 秒（输出约 380 token，其中思考约 270），关掉思考 1.8～2.7 秒（输出约 95 token），判断结果基本一样。`model.call` 原来只能照配置的思考强度走。加一格可以不写的 `effort`，让调的一方给这一次请求另定一档，最常用的是 `off`。核心不认识具体的扩展，这一格是通用的。

### 蓝图改哪几节

- `models.md`「协议」`model.call`：参数表加 `effort`；第 2 条加它的 `bad_params`。
- `models.md`「怎么走」第十一条第 3 条：一次性入口调的一方另定的一档，当成会话记的那一档照这一条判，每挑一个候选判一次。
- `models.md`「怎么走」第十二条第 4 条：`Ask` 多 `effort`。
- `models.md`「在哪」`route/once.rs` 那一行，「守着它的」加两行。
- `protocol.md` 的 `model.call` 参数表加 `effort`。

### 要的行为

1. `effort`：字符串，可以不写，写 `null` 等于没写；写了的是 1 到 32 个字符，不合的、不是字符串的 `bad_params`。名字照 `miyu_models::effort::normalize` 规整（`none`、`disabled` 读成 `off`）。
2. 语义同 `effort::held`：真发出去的那个模型这时的档位里有这一档的照它；没有的照它配置的最终值，不报错、不拒绝。
3. 和 `model`、`use`、`side`、`session` 都能同写。池里的成员、出错换过去的、旁路请求退到的会话的模型或 `models.chat`，各自照第 2 条判。
4. 没写的请求，发出去的字节和原来一模一样。
5. 回应的样子不变。清单的 `[[side]]` 不加写法。

### 怎么做（按推荐定的技术细节）

1. 一次性入口的 `Ask` 加 `effort: Option<String>`（规整过的名字）。`OneShot::answer` 每挑一个候选调 `Routes::ready` 时，把它交在原来会话记的那一档的位置上（`ready` 里 `effort::held` 先照它、再照配置）。会话入口、起标题照旧交会话的或 `None`，没有改动。
2. `call_side` 把同一个 `Ask` 克隆给池、再交给后备，`effort` 跟着走，不用另写。
3. 规整放在协议这一层（`models/call.rs`）：`Ask` 收的是规整过的名字，和 `session.configure` 的 `effort` 一样。核心里别的一次性调用（看图、整理记忆）都写 `None`。
4. 长度上限 32 照字符数算，和 `purpose` 的上限同一个量级；档位名照目录原样，不限字符。
5. 运行日志的 `model call` 那一行不加这一档：这一行记的是真发给谁、用量，真用的那一档要从 `ready` 再带回来，拿不准值不值，先不加。

### 不做什么

- 清单 `[[side]]` 不加 `effort` 的写法。
- 回应不加格，不报这一次真用的是哪一档。
- 会话入口、起标题这些辅助请求不动。

### 验收

1. `crates/miyu-session/tests/once_effort.rs`：模型有这一档的照它、没有的照配置的默认、配置也没有的不带、`off` 发 `none`；轮换的池两个成员各判各的；钉住的池出错换过去的那一个再判一次；旁路请求池里的成员、池是空的退到的后备、池里出错退到的后备各自判；没写时请求体逐字节钉住。
2. `crates/miyu-endpoint/tests/model_call_effort.rs`：空字、33 个字符、不是字符串的 `bad_params`、一个都没发；不写、`null` 照配置；`low` 照它；`off`、`none`、`disabled` 都发成 `off`；没有的 `turbo` 照配置、不报错；32 个字符的收；回应的样子不变。
3. `crates/miyu-endpoint/tests/model_call_side.rs` 的 `an_effort_rides_along_with_side_and_session`：和 `side`、`session` 同写照样收，`lite` 池的成员照 `off`，空的 `flagship` 池退到会话的模型，它没有 `off`，照配置。
4. 先红：`once.rs` 交给 `ready` 的还是 `None` 时，`once_effort.rs` 里要带上这一档的几条红；`call.rs` 不查、不交 `effort` 时，`model_call_effort.rs` 两条和 `model_call_side.rs` 新的那条红。
5. `cargo xtask check` 全过（主会话跑）。

### 风险

- 扩展写了模型没有的档位，请求照配置发，扩展看不出来用的是哪一档。这是主会话定的（扩展事先不知道模型有哪几档），文档里写清楚了。
