# 施工单 ARC-2：对存档说话，自动转成普通会话

状态：待验收（2026-12-22）

## 目的

ARC-1 加了 `session.unarchive`，要头放一个「接着聊」的按钮去调。项目主人 2026-12-22 问：「为什么不是自动变成可以聊的」。所以改成：人的头对存档做接着聊的操作，核心先自动转，再照常处理，不需要按钮。

## 蓝图改哪几节

- `protocol.md`：「办之前过的几道」第 5 条、`session.import` 第 3 条、「`session.unarchive`」一节、文件表、测试表。
- 设计 58 状态、第三节第 3、5 条、第七节第 4 条，设计 27 第六节一句：照新定的改，旧的一句说明原来怎么定的。
- 用户文档 `docs/{zh,en}`：`reference/sessions.md`、`reference/errors.md`、`dev/head.md`、`guide/sessions.md`、`guide/cli.md`、`guide/troubleshooting.md`、`guide/migrate.md`；命令行 `miyu session import` 的帮助；发版说明。

## 核实过的

1. 一个连接一条读循环，每条请求先过「办之前过的几道」、再分到顺序答还是后台答。转换放在第 5 道里等它办完，所以两条路都在转好以后才分派，同一个连接的下一条也要等它：不会乱序，也看不到没转完的样子。
2. `session.unarchive` 拿着会话表的锁办完一整件，在锁里再看一次是不是存档。几个连接同时说话，只有第一个真的转；后到的什么都不做，不会停掉已经在跑的那一轮。
3. 有头订阅着的，转的时候会话停下，这个订阅先推 `resync`，回应排在它后面。旧订阅收不到新的一轮，头照看到的最后一条重新订阅，从日志补齐。
4. `schedule.add` 的会话写在 `target` 里，不经第 4 道，碰不碰得到到方法里才判（`sessions::reachable`，施工 AS-3）。人的头碰不到的一定是场所会话，场所会话的存档 `session.unarchive` 一律不转，所以碰不到的不会先被转掉，它可以和别的方法一样自动转。

## 我定的

1. 接着聊的方法单列一张表（`methods/continuing.rs`），默认不转：以后 `CHANGING` 里加的方法，没写进这张表的照旧拒 `archived`。单元测试逐个方法核对是哪一边。
2. 参数读不成的不转：表里每个方法配着它自己读参数的那个类型，读不成的放过去，由方法自己回 `bad_params`。只有存档才多读这一遍。
3. 读得成、办的时候才拒的（附件不在、没有这个命令、没有可撤回的轮）已经转了，不转回去：再说一次就办得成，会话也没有少什么。
4. 转不成的交回 `session.unarchive` 自己的拒绝，不改写成 `archived`：人要知道的是磁盘写不进、日志坏了，不是「这是存档」。
5. 已经转过的、平常的会话，这一道还是只看一眼 `imported.json`。
6. 给人看的 `archived` 那一句在 `refusal/message.rs`，只有中文、英文两种（别的语言的头照英文）。

## 不做什么

- 不给头加入口。终端、网页现在把存档的输入框换成一行说明，要它们自己放开输入框，在它们的仓库里做。
- `session.unarchive` 的行为不变，留给只转、不说话的。
- 回收处没有加入口：四个 `trash.*` 方法供网页插件和第三方界面使用，用户文档照此写准确。

## 验收

1. `cargo test -p miyu-endpoint --test all -- session_archive`：
   - `session_archive_speaks.rs` 六条：开着看的先收到 `resync`，重新订阅补到的和日志里新的逐条相等；没载入过的也说得了；同一个连接连着发的两句都成、先后不变；八个连接同时说只转一次；子会话一起转，只对子会话说的不碰父会话；记忆只抽取转以后说的。改以前六条都是红的。
   - `session_archive_refused.rs` 五条：接着聊的十二个方法一个个都转，参数读不成的不转；打断这六样、扩展调的、通讯平台的存档照旧 `archived`，标记和日志一个字节不动；转不成的交回为什么。改以前两条是红的；三条「照旧」改以前就是绿的，把判法改坏以后变红。
2. `cargo test -p miyu-endpoint --lib -- import`：清单里的方法逐个用扩展、人两种身份过一遍，完整连接层的顺序、后台两条路各走一遍。
3. `cargo test -p miyu-endpoint --test all -- session_import session_unarchive`：`session.import`、`session.unarchive` 别的行为照旧。
4. 真的 `miyu` 核心在隔离的数据根里走一遍：导出、删掉、用 `miyu session import --archive` 导回来、直接说话。
5. 门禁全过。
