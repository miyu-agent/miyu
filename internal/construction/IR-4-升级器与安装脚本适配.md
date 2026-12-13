# 施工单 IR-4：升级器与安装脚本适配（阶段二，单清单范围）

状态：待真机验证（Draft PR）
日期：2026-12-13
设计：`internal/designs/74-组件独立发版.md`（第五节 5.4、5.5，IR4）

## 目标与当前范围边界（回应审查意见四.6）

1. 使 `miyu upgrade` 的 Linux 系统包路径不再假设所有组件与 `miyu-core` 同版本，而是从已验签的 `SHA256SUMS` 按包名与架构解析各组件实际文件名，且要求版本段必须以数字开头（修复 `miyu-agent-` 前缀误匹配 `miyu-agent-desktop-...` 的问题）。
2. 使 `miyu upgrade` 与 `packaging/install.sh` 同时识别阶段一/二桌面一体包（`linux-<arch>`）与阶段三桌面无载荷元包（`linux-any`）：仅当目标发布已是 `linux-any` 元包时才自动拉齐 `miyu-core`、`miyu-webui`、`miyu-applet`。
3. **尚未实现的范围（留到后续施工单 `IR-4b`）**：当前 `resolve_asset` 仍读取**单个核心 Release 的 `SHA256SUMS`**，因此本 PR 仅覆盖核心 Release 内组件版本与核心版本不一致的情形；设计第五节第 4 条要求的「按组件记录版本的签名发布目录（独立组件 Release 跨仓升级）」尚未接入，留待 `IR-4b` 单独实现。

## 变更清单

- `crates/miyu-cli/src/upgrade/system.rs`：
  - `resolve_asset`：优先匹配核心同版本精确文件名，否则按 `<包>-<数字开头的版本号>-linux-<架构>.<后缀>` 唯一匹配；对 `miyu-agent-desktop` 同时支持 `linux-<arch>` 与 `linux-any`。
  - 仅在 `miyu-agent-desktop` 解析结果为 `-linux-any.` 时自动补齐 `DESKTOP_DEPS`（`miyu-core`、`miyu-webui`、`miyu-applet`），阶段一/二一体包保持原行为不冲突。
- `crates/miyu-cli/src/upgrade/tests/system.rs`：新增 `resolve_asset_distinguishes_miyu_agent_and_miyu_agent_desktop_with_independent_versions`（验证 `miyu-agent` 与 `miyu-agent-desktop` 同在 `SHA256SUMS` 且版本均异于核心时均能准确解析）及双形态测试。
- `packaging/install/system.sh` & `packaging/install.sh`（由 `cargo xtask install-script` 生成）：同步 `resolve_system_file` 数字开头校验与桌面一体包/元包双形态分支。
