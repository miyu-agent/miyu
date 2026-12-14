# SM-2　子代理继承思考强度

状态：已完成（2026-12-14）。

## 目的

主会话在没有使用模型池的情况下通过 `session.configure`（如 `/effort`）设置了思考强度后，派出的子代理（含 `fork: true`）原来只继承了模型引用、没有继承思考强度：配置里没有写模型默认档位时，子代理的 `subscribe` 不带 `effort`（前端显示没有思考强度，但供应商仍按自身默认思考），配置里写了别的默认档位时子代理也会跑在配置默认值上。这一步让未选池、且父会话未用池的子代理在开第一轮前继承父会话记着的思考强度。

## 蓝图改哪几节

- `internal/blueprint/session/tools.md`：「在哪」补 `agents/spawner.rs` 与 SM-2；「1b. 派子代理」第 3、4 条写明 `Inherit` 带 `Session::effort()`，没写 `pool` 且父会话引用不是 `@池` 时先发 `Command::SetEffort`（命令编号 `<父会话>/<编号>/effort`）再送 `/prompt`；「守着它的」补两条测试。
- 实现要点：`Inherit` 从 `agents.rs` 挪进 `agents/spawner.rs`（保持 `agents.rs` 不超 500 行），新增 `effort: Option<String>` 与 `Inherit::effort(pool)`；`actor/run.rs` 传入 `self.session.effort()`；`Spawner::spawn` 在子会话造好（含 `fork: true`）后、发 `/prompt` 前发 `Command::SetEffort { level: Some(level) }`，直接落 `session.policy_changed` 并触发 `follow_configured`，首轮、订阅、重启重载、孙代理继承全部统一。

## 不做什么

- 不改变使用模型池时的规则：派子代理选了 `pool` 或父会话当前引用是 `@池` 时，不继承思考强度，各池成员仍按各自配置默认运行（设计 51 / SM-1 补）。
- 不改动普通 `session.fork` 协议方法，也不改动前端（`miyu-web` / `miyu-tui` 原来已如实展示核心 `subscribe` 返回的 `model.effort`）。

## 验收

- `crates/miyu-session/tests/spawn/effort.rs`：改前红（只发 `/prompt`、没发 `SetEffort`），改后绿；覆盖不选池继承、选池跳过、父会话用池跳过。
- `crates/miyu-endpoint/tests/subagent_effort.rs`：真核心 + 真路由（仅发请求走剧本）端到端覆盖普通子代理继承与重启保留、第一轮模型事实、选池跳过、`fork: true` 子代理继承。
- `cargo xtask check` 全部门禁通过。

## 风险

- 若父会话记着的思考强度与配置变动后的模型档位不再匹配，子会话与主会话一样由 `miyu_models::effort::held` 在回合开始时自动回退到配置默认，不会报错或卡住子代理。
