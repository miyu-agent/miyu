# 施工单 TRI-2：看、恢复、清掉删了的会话

状态：待验收（2026-12-22）

## 目的

GitHub issue #120：`session.delete` 把会话挪进回收处 `trash/sessions/`，留 7 天再真删，可是没有接口看里面有什么、恢复、提前清掉，删错了只能自己去数据根里挪目录。蓝图 `store.md` 第 12 条原来写「找回删了的会话以后再做」，这一步就是做它：核心协议加 `trash.list`、`trash.restore`、`trash.purge`、`trash.clear` 四个方法。

顺带修一处：删会话时在各个人格的回合库里埋的整个会话的墓碑从来没人揭，删了又导回来的会话（TRI-1）能打开、能接着说，却一直搜不到。恢复也要用同一段，一起补。

## 蓝图改哪几节

- `store.md`：「在哪」的 `trash.rs`、`trash/groups.rs`、`trash/by_hand.rs`，「回收处」的接口说明，「12. 回收处」第 2、3 条改、加第 5 到 7 条，测试表。
- `protocol.md`：方法总表、「在哪」，`trash.*` 四节（在「`session.import`」后面），「`session.import`」第 2 条，「一个连接」第 1 条（在后台答的），运行日志的表，测试表；「还没有的」去掉找回删了的会话。
- `memory.md` 第一条第 7 款（会话回来先揭墓碑）、第 9 款；`recall.md` 加 `unbury`；`core.md` 清回收处那一条和 `trash.rs` 那一行。
- `methods-v1.txt` 登记四个方法。
- 用户文档 `docs/{zh,en}/reference/sessions.md` 四节、`connection.md` 在后台答的、`docs/{zh,en}/dev/head.md` 的方法表。

## 形状

一个会话连同回收处里它的子孙是一组，照 `session.created` 的 `parent` 认，不看是不是同一次删的；父会话不在回收处的是组长。`trash.list` 只列组长，一项就是 `session.list` 的那一项，另加 `deleted_at`、`bytes`、`children`。`trash.restore` 整组挪回，有一个同编号的在就整组不动。`trash.purge` 真删一组、`trash.clear` 清空，都先留用量的底。四个都只给人的头；碰不碰得到照 `reaches(core, None, 场所, 关没关着)`，和活动的会话同一个判法，照组长判。

## 我定的

1. **`tokens` 连同子孙**，和 `session.list` 一样，所以要交的那几组每一份日志都整份读；`limit` 在读之前套上。在后台答，不挡连接。
2. **读完不写会话列表的索引**：`session.list` 认父子、加 token 时会把索引里的行都算进去，删了的混进去就错了。
3. **`trash.clear` 的 `removed`、`failed` 都数会话**，不数组，和 `trash.purge` 的 `removed` 同一个单位；一组停在哪里，比它浅的都算没删成。写了任何参数回 `bad_params`：以为能指一个会话的，不能替它清空全部。
4. **日志第一条读不出来的四个方法都不碰**：认不出场所，判不了人碰不碰得到。留给到了时限的过期清理，那里不看场所。
5. **真删停在第一个删不成的**，不跳过它接着删比它浅的：组长没了，它就成了一个说不清来历的组长。
6. **一把锁**（`trash.rs` 的 `hold`）：核心起来时的过期清理在后台跑，头这时已经连得上，恢复、手动清会和它撞上同一个目录。`discard`、`forget_superseded` 也拿，免得以后加的动作漏掉。清空一组一组拿放。
7. **揭墓碑在别人载入得了它之前**：恢复在会话表的锁里、挪每一个之前揭，导入落盘以后在同一个阻塞任务里马上揭。揭晚了，会话先载入的话，它补的那一趟写不进；它新说的一轮随后写进去、「照到哪」往前走，接回去的整份就成了落后的一批，整批不写，以前的几轮还是搜不到。揭不掉的只记一行：回合库是派生的。
8. **接回回合库的函数改名**：`Memory::index_imported` 改成 `index_placed`，导入、恢复共用；它的两条运行日志跟着改成 `placed session…`。
9. **保留天数一处定义**：`miyu_store::trash::KEEP_DAYS`，核心起来时的清、`trash.list` 的 `keep_days` 共用，不会说的和做的不一样。
10. 冷路径函数标 `#[inline(never)]`，同 `trash::sweep`。

## 不做什么

- 不做界面：终端、网页的入口各自另做。
- 分叉出来的支线单独恢复、父会话还在回收处的，不顺带恢复父会话：人指的是哪一个就恢复哪一个。这时支线打不开（要读父会话的日志），用户文档写明。
- 删了的人格（`trash/personas/`）不在这四个方法里。
- 旧版里已经导回来、墓碑还在的会话不自动治：再删、再恢复一次就好。

## 验收

1. `cargo test -p miyu-store --lib -- trash`：`trash/tests/by_hand.rs` 十条（认组和排序、父子绕成环、量字节、恢复一个字节不变、有同编号的整组不动、停在第二个再来一次接着挪完、等锁的时候没了的重新看、真删先留底、过期清理和恢复撞上时各走一边）。`cargo test -p miyu-store --test all -- recall_marks`：揭墓碑。
2. `cargo test -p miyu-endpoint --test all -- trash_sessions trash_purge memory_turns`：真核心走一遍。`memory_turns::a_deleted_session_imported_back_is_found_again` 在没修的代码上十秒内搜不到、失败，修完通过。
3. 门禁全过。
