## 施工单 AN-1：发回去的思考被拒以后去掉它们重发一次

状态：做完，等验收（分支 `step/AN-1-thinking-binding`）。2026-12-17 主会话派，行为是主会话定的，下面「定下的技术细节」是施工时照推荐定的。

### 目的

Claude 5 这一代（Fable 5.1、5.2，Mythos 5.1、5.2，Opus 5.5，Sonnet 5.5，Haiku 5.5）的思考块签名绑着产生它时的前缀：system、工具面、它前面的每条消息、模型、账号。Miyu 会在几处改前缀（压缩留尾巴、回合开始换了工具面或 system、换模型、池换人），发回去的旧思考块就被整个请求 400 拒掉，原话里有 `The block is bound to a different conversation.`；历史只追加，这个会话以后每次请求都一样被拒。改成认出这一句，去掉发回去的思考块当场再发一次，并且记进日志：以后这个会话再也不发回那些思考块。

### 蓝图改哪几节

- `drivers/anthropic.md`：「怎么走：编码」第 5 条思考那一款、「思考强度」第 4 条、「出错分类」加一行、「要实测确认的」那一条挪成做好了的（还要官方 key 验的写清）、「还没有的」最后一条删掉、「起草时定的」第 18 条注明 AN-1 做了、「守着它的」加测试、「施工时定的」加 AN-1 一张表。
- `models.md`：「怎么走」第五条第 1 条加这一种不换端点、第十二条第 4 条一次性入口不会撞上；「出错」表加一行。
- `kernel/events-bodies.md`：`model.called` 多一格 `thinking_dropped`。
- `kernel/history.md`：「在哪」多 `history/thinking.rs`；另记的表多「不再回传的思考」一节。
- `kernel/session.md`：「出错再来」前面多「思考被拒，去掉重发」一节。
- `kernel/request.md`：组装 assistant 那一条写明不再回传的思考去掉私有数据。
- `session/actor.md`：运行日志多一行 `thinking dropped`。

### 定下的技术细节（施工时照推荐定）

1. **认法**：只有 `anthropic` 驱动认，HTTP 状态 400、响应体里有 `The block is bound to a different conversation.` 这一句（官方文档说只认这一句）。分类照旧是 `other`，另交一个标记 `bound`。没有这一句的 `Invalid signature in thinking block`（签名被改过）不认。别的驱动同样的字不认。
2. **重发归内核**：执行器不留请求再发（施工 V-38 起编完就放，留着要多占一份请求），而是把标记交给内核；内核记下这件事、回到准备好，落了盘照有效历史再组装一次，和截短重试、被动压缩的「落了盘再发」同一条路。不等、不数进 5 次、不算一步、不算换端点。
3. **记在哪**：失败的那一条 `model.called` 多一格 `thinking_dropped: {driver, blocks}`：从这一次起，这一家驱动的、在第 `seen` 条及以前产生的思考不再发回去；`blocks` 是那一次请求里发回去的这一家的思考块数，给运行日志用。有效历史另记一张表（`history/thinking.rs`）：每一家驱动记最大的 `seen`，只往前走；压缩、撤销都不动它，载入、分叉照 `note` 过一遍，所以重启、分叉以后照样不发。
4. **去掉哪些**：组装 assistant 消息时，序号不大于那一家记下的 `seen` 的回复里，这一家的思考块去掉私有数据（字留着）；`anthropic` 驱动不写没有自己私有数据的思考块，所以这些块不发。别的驱动只认自己的私有数据，发出去的字节不变；从没撞上的会话一个字节不变。重发那一次和以后每次请求在这些位置的字节一样。
5. **为什么去掉全部、不照报错里的位置**：官方给的手动修法是去掉报错点名的那一块和它后面的全部思考块，去掉更早的也合法。报错里的 `messages.N.content.M` 是合并相邻同角色以后线上的位置，内核不知道；记成「到第几条为止」一个序号就够，规则只有一条。
6. **只重发一次**：只有失败的那次请求里真发回过这一家思考块的才重发（内核在发请求时数好，记在在路上的那一次上）；重发的那一次一块都没有了，再被拒就照现在的出错收场，不会转圈。
7. **摘要请求一样**：当场压的摘要请求被拒，照这一次的截到哪、是不是隔离式再发一次。提前压好的（辅助请求）、回顾、起标题、一次性入口（`model.call`、替它看图、记忆抽取）不重发：辅助请求失败了照现在的办法到线时当场压，当场压的会重发；回顾、起标题、一次性入口的请求里只有字，不会带签名的思考。
8. **日志**：落盘时照那一格记一行 `INFO thinking dropped seen=… endpoint=… model=… driver=… blocks=…`，会话编号在 span 上，不写原话、不写签名。

### 不做什么

- 不用 beta 头的 `drop_block`：中转会去掉 beta 头，它还要求 adaptive 思考。
- 不先比 system、工具面的指纹主动去掉：第三方的兼容接口（DeepSeek 的）不查这个，有的还要求工具循环里回传思考。
- 签名被改过的那种报错、别的驱动、压缩留什么，都不动。

### 验收

1. `crates/miyu-drivers/tests/anthropic_bound.rs`：官方原话、带结尾那句 beta 头的话、换一个 `messages.N.content.M` 都认，分类照旧 `other`；只说签名不对的、不是 400 的、流里报的、`openai-chat` 驱动遇到同样的字不认。
2. `crates/miyu-kernel/src/history/thinking/tests.rs`：记下的 `seen` 只往前走；序号不大于它的回复里这一家的思考去掉私有数据，别家的、更晚的照留；撤掉记下它的那一轮不放回去；`until`、`after`、载入照 `note`、撤掉压缩换的那一份一样。`event/model/tests.rs`：`thinking_dropped` 读写一字不差，旧日志照读。
3. `crates/miyu-session/tests/http_thinking.rs`：①第一轮带签名的思考，第二轮先 400 再 200：这一轮正好两次请求，第二次没有思考块、去掉思考块以后和第一次一样，这一轮成了，被拒的那一条 `model.called` 记着 `{"driver":"anthropic","blocks":1}`；下一轮只带第二轮的新思考，没有多的失败请求；重新载入以后同样。②重发也被拒：一共两次请求，这一轮出错结束，重发的那一条不记。③从没撞上的会话：思考块原样带签名回传。④手动压缩的摘要请求被拒一次以后重发成功、压成了；压完的下一次带着尾巴里的思考被拒一次，去掉重发成功。
4. `crates/miyu-session/tests/thinking_log.rs`：一行 `INFO thinking dropped seen=… endpoint=claude model=m driver=anthropic blocks=1`，运行日志里没有签名、思考的字、供应商的原话。
5. 改前红：`http_thinking.rs` 先写，在没改的代码上跑，①②④红（被拒的那一轮只有一次请求、出错结束），③绿；`anthropic_bound.rs`、`thinking_log.rs` 在没改的代码上编不过（没有 `bound`、`thinking_dropped`）。从没撞上的会话请求字节不变，另由 `miyu-assemble` 的请求形状探针（Anthropic 的脸）和驱动样本守着，都没改样本。
6. `cargo xtask check` 全过。

### 风险

- 没有真开着校验的官方账号，认法照官方文档的原话写，真报错的字要等有 key 的人实测确认（蓝图「要实测确认的」）。
- 撞过一次的会话以后换到同一家驱动的第三方兼容接口（DeepSeek 的 Anthropic 接口），记下以前的思考也不发；那边要求回传的是正在进行的工具循环里的，一般在记下的点以后，照发。
