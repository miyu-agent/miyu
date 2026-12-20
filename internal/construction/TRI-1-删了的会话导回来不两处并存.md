# 施工单 TRI-1：删了的会话导回来不两处并存

状态：待验收（2026-12-21）

## 目的

会话用 `session.delete` 挪进回收处 `trash/sessions/<编号>/` 以后，再用 `session.import` 导回同编号的原始包，`bundle::import` 只核对 `sessions/<编号>`、不看回收处，于是同一个会话两处并存：用量统计会把它算两遍，再删时 `trash::discard` 改名撞上回收处里已有的同名目录而失败。另外 `discard` 先写 `deleted_at` 再建回收处、改名，后两步失败时 `deleted_at` 留在活动会话里。

## 蓝图改哪几节

- `store.md`「在哪」里 `trash.rs` 那一行、「回收处」的接口说明。
- `store.md`「导入原始包」：加第 6、7 条。
- `store.md`「12. 回收处」：第 1 条加第 6 款（失败时收回 `deleted_at`），加第 4 条（导回删了的会话）。
- `protocol.md`「`session.import`」第 2 条下补一段。
- 用户文档 `docs/zh/reference/sessions.md`、`docs/en/reference/sessions.md` 的 `session.import` 各加一条。

## 我定的

1. 不静默丢数据。回收处的旧条目可能比包新（导出以后又说过话再删的）。只有旧条目的日志是包内容的开头（段名一段段对得上，前几段一个字节不差，最后一段是包里那一段的开头；完全一样也算）时才放行；不是的沿用 `ImportError::Exists` 拒，核对在放 blob 之前，什么都不落盘，回收处不动。比较的函数是 `trash::log_starts`，导入核对和收旧条目共用。
2. `bundle::import` 多收一个参数 `trashed`（回收处的会话目录），只读。存储这一层不记运行日志，收掉旧条目放在端点 `import.rs` 落盘以后：包里每个会话（新落盘的、早就在的）都调一次 `trash::forget_superseded`。这样数据根里原来就两处并存的（活动会话在、回收处也在）也能在下次导入时自愈；回收处那一份不是活动会话开头的不动。
3. 收旧条目前先把它的 `attachments/` 挪回活动会话的 `attachments/`：日志可能引用它们。同名文件已经在、内容一样的不挪（随旧条目删掉），内容不一样的整个不收（报 `AlreadyExists`）；崩溃留下的临时文件不挪。挪不动、删不掉的报错，旧条目留着，端点记一条 `WARN trashed copy not cleared after import`，导入照常成功。
4. `discard` 在建回收处、改名出错时删掉刚写的 `deleted_at` 再报原来的错；写 `deleted_at` 写到一半出错的也删。删不掉的不另报。
5. 新加的冷路径函数（`trash::clear_superseded`、`bundle::import` 的 `not_a_head`、端点的 `trashed_copy`）标 `#[inline(never)]`，同 `trash::sweep`：回收处里几乎从来没有同编号的，平常只走到一次查看。

## 不做什么

- 回收处旧条目里的 `jobs/` 不挪回：结束了的后台命令输出已经挪进 blob，留在 `jobs/` 的只有删的时候还在跑的那几份，导回来的会话不会接着跑它们。
- 不做「找回删了的会话」的入口。

## 验收

1. `cargo test -p miyu-store --lib -- trash bundle`：`trash/tests/superseded.rs` 四条（改名撞上、回收处建不了时收回 `deleted_at`；旧条目是开头的收掉、附件挪回、同名内容一样的不重复、收掉以后能再删；不是开头的、活动会话不在的不动；附件同名内容不一样的旧条目留着、不覆盖），`bundle/tests/import.rs` 两条（回收处的更新时拒、回收处一字节不动；一样的、是开头的放行）。
2. `cargo test -p miyu-endpoint --test all -- session_import_trash`：真核心走三条，删后导回同一个包能再删且附件挪回；导回更旧的包拒 `session_exists`、回收处不动；两处并存的只在回收处是开头时自愈。把端点的清理和存储的核对改成不生效以后，这三条全红。
3. 门禁全过。
