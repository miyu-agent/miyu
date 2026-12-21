# 施工单 THS-1：思考标出是不是摘要

状态：待验收（2026-12-22）

## 目的

网页把思考里单独一行的 `**加粗**` 当成摘要的标题，拿去替换「已思考」「正在思考」。OpenAI Responses 接口的思考摘要确实是这种写法，但是 deepseek 原样的思考里也会有加粗的一行，结果被误当成标题。核心没有告诉头哪一段是摘要，头只能照字的样子猜。项目主人 2026-12-22 定：核心标出来，头照标记认。

## 蓝图改哪几节

- `view.md`「种类」的 `thought`：多一格 `summary`。
- `kernel/blocks.md`「内容块」的 `reasoning`、「写一块」第 9 条。
- `kernel/request.md`「累积器」：增量多一种 `Summary`，收它的规矩；`message.assistant` 渲染时去掉这一格；报错多一句。
- `kernel/history.md`：`replayable` 多做一件事。
- `kernel/events.md`「`model.delta` 的那一段增量」：多一种写法。`protocol.md`「补发」第 4 条的例外、`kernel/session.md`「收回复」第 2 条跟着写。
- `drivers/openai-responses.md`「怎么走：解码」：哪几条路交标记。
- `extensions.md`「扩展提供的模型驱动」第 3 条：扩展驱动也能交。
- 用户文档（中英文）`reference/view.md`、`reference/events.md`、`reference/extensions.md`。

## 定下的

1. **只认供应商明说的**。现在只有 Responses 接口的两条路标：`response.reasoning_summary_text.delta`，以及一个字都没流过来、照 `response.output_item.done` 的 `summary` 补整段的。`response.reasoning_text.delta`、openai-chat 的三种思考字段、Anthropic 的 `thinking` 都不标。不照模型名、供应商名、字的样子猜。没有标记的意思是「供应商的回应没说是摘要」，不等于「一定是原样的」：Anthropic 的请求里要的是 `display: summarized`，回来的流却和原样的思考同一种写法，看不出来，所以不标。
2. **开块以后另交一次标记**（`Delta::Summary`），不放进 `Start`。因为 `response.output_item.added` 到的时候，还不知道这一项给的是摘要还是原样的思考，要到第一段字才知道。标记在这一块的第一段字以前交，所以头开条目时已经知道；累积器守着这条规矩，字已经来了再交的按驱动的错算。
3. **同一项里两种字都有的，照第一段字算**。两种字以前就接进同一块，这一点不改。第一段是原样的思考，后面来的摘要不再补标记：条目那时已经开了。
4. **空的摘要不标**。标记只跟着有字的那一段交，只有加密内容的思考、开了没有字的思考和以前一样。
5. **日志里记一格** `summary: true`，写在最后，不是摘要的不写。旧日志没有这一格，读成不是，不补、不猜。
6. **发给模型的请求里没有这一格**。组装 assistant 消息时去掉（`History::replayable`），所以统一的请求的规范字节、哈希、交给扩展驱动的 `request` 都和以前一样；三个内置驱动编码时本来也不看它。
7. **扩展驱动也能交**：`driver.delta` 多一种 `{"summary": {"index"}}`，和 `Delta` 一一对应，规矩一样。旧版本的核心不认识这一条，会按写错的增量结束那一次调用，用户文档里写明。

## 不做什么

- 不改两种字接进同一块的做法，不把一项拆成两块。
- 不从摘要里取标题：取不取、怎么显示是头的事。
- 旧会话不补标记。
- `miyu ask`、ACP、导出 Markdown 的输出不变。

## 验收

1. 驱动：`openai_responses_streams.rs` 的样本里，`reasoning-summary`、`done-only` 在第一段字以前有一行 `summary 0`，`reasoning-encrypted-only`、`phase` 和新加的 `reasoning-text` 没有；同一项里两种字都有的照第一段字算，空的摘要不标，指到正文那一项上的不标（`openai_responses_summary.rs`）。
2. 日志：`block/tests.rs` 的 `a_reasoning_says_it_is_a_summary_only_when_it_is_one`，旧的一行读进再写出一字不差，新的一行也是。
3. 累积器：标记跟着块走到拼好的回复，打断的也是；给了思考以外的块、来了两次、字已经来了的都拒；没有字也没有私有数据的思考不会因为它留下。
4. 视图：`miyu-view/tests/thought_summary.rs` 照真驱动解出来的流跑，流式的、照日志重建的两条路一样；供应商明说是摘要的一出现就带 `summary: true`，原样的思考里有加粗的一行也不带。
5. 请求不变：`openai_responses_summary.rs` 的 `the_mark_never_changes_what_is_sent`，三家的请求体带不带标记一字不差；`miyu-assemble` 的 `render/tests/summary.rs`，同一段历史标没标渲染出来的消息一字不差。
6. 实际用一遍（2026-12-22，Linux，沙箱数据根，本机假供应商，没有发真模型请求）：真核心对着 Responses 的流式摘要、只在项完了时给整段的摘要、`reasoning_text`，和 openai-chat 的 `reasoning_content` 各聊两句，四种思考的字一模一样、都以单独一行加粗打头。前两种的 `model.delta` 在第一段字以前有一条 `{"summary":true}`，视图流的 `view.add`、`view.update`、翻页、日志都带 `summary: true`；后两种哪里都没有。第二句的请求里带着上一轮的思考，没有这一格。
7. 门禁全过。
