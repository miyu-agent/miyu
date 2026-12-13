# VL-2　没关起来的场所会话无人发言回合仍归主人

状态：已完成（2026-12-13）。

## 目的

修语音助手（`voice:local`）及主人本人的非沙盒私聊场所里，后台任务完成（`job.reported`）、子代理回报、定时任务或重启恢复开启的新回合没有 `message.user` 发言人时，`MIYU_CALLER_OWNER` 误掉成 `0` 导致脚本工具报 `not_owner` 的 bug。

## 蓝图改哪几节

- `internal/blueprint/skills.md`：「脚本」第 3 条调用者事实说明与「施工拆分」表补 VL-2。
- `docs/next-release-note.md`：补一条发版说明草稿。

## 不做什么

- 不放宽 `confined = true` 会话（群聊、陌生人私聊）的从严规则：无人发言、重启恢复或混有非主人发言时仍为 `0`。
- 不改语音助手自身的清单声明（`[connection] owner` 在 `miyu-voice` 仓库的 VO-52 单独修）。

## 验收

- 先写复现测试 `miyu-session` 集成测试 `caller::an_unconfined_venue_round_without_speakers_is_still_the_owners`：改前红（`voice:local` 无人发言恢复回合 `owner` 为 `false`），改后绿。
- 单元测试 `tools::caller::tests::an_unconfined_venue_stays_the_owners_when_nobody_spoke` 覆盖没记下、别的一轮、空 `speakers`、主人发言、非主人发言 5 种情况；`the_round_resumed_after_a_restart_is_not_the_owners` 显式用 `confined: true` 守住群聊从严规则。
- `cargo xtask check` 全过。

## 风险

- 若异常桥向非沙盒私聊会话塞入非主人 `as` 发言，`owner()` 仍检查 `speakers.iter().all(|s| s.owner)`，明确出现非主人发言时仍判 `false`，不会误放行。
