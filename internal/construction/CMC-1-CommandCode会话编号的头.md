# 施工单 CMC-1：Command Code 的请求带会话编号的头

状态：待验收（2026-12-18）

## 目的

Command Code 公告：2026-12-23 00:00 UTC 起，发往 `/v1/chat/completions`、`/v1/responses`、`/v1/messages` 的请求不带会话编号的回 400 `session_id_required`。官方文档 `https://commandcode.ai/docs/provider` 写明：每段对话一个不变的值放在 `CommandCode-Session-Id` 头里，可打印的 ASCII、至多 256 个字。不加的话，配了这一家的人到那天所有请求都会被拒。

## 蓝图改哪几节

- `models.md`「在哪」里 `resources/models/profiles.toml` 那一行：加 `[providers.commandcode]`。

## 我定的

1. 出厂档案加 `[providers.commandcode]`，只写一格 `headers = { "CommandCode-Session-Id" = "ses_{session_digest}" }`，写法同 opencode Go 那一条。值是 `ses_` 加 26 位十六进制，合文档的要求；同一个会话不变，分叉出来的照来源会话，压缩、子代理各照自己的种子（同别的另配的头）。
2. 驱动、地址不写，照目录（这一家在目录里的编号是 `commandcode`）。
3. 核心的代码不动：另配的头是 8-14 就有的机制，这一步只加一段数据。

## 不做什么

- 没有这一家的 key，没有实测过。档案的注释、蓝图都照实写着「照官方文档写的，没实测」。
- 不给它写额度接口、不写 User-Agent（文档没有要求）。

## 验收

1. `cargo test -p miyu-core models::tests`：出厂档案那一条认得 `commandcode` 只多这一个头、不写驱动和地址；别的供应商照旧没有另配的头。
2. 门禁全过。
