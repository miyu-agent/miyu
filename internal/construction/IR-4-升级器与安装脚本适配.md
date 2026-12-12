# 施工单 IR-4：升级器与安装脚本适配

状态：已完成
日期：2026-12-12
设计：`internal/designs/74-组件独立发版.md`（IR4、IR5）

## 目标

1. 使 `miyu upgrade` 的 Linux 系统包路径不再假设所有组件与 `miyu-core` 同版本，而是从已验签的 `SHA256SUMS` 按包名与架构解析各组件实际文件名。
2. 将 `miyu-agent-desktop` 纳入 `linux-any` 无载荷元包集合，并在老版桌面一体包升级到元包时自动补齐 `miyu-core`、`miyu-webui`、`miyu-applet` 依赖包。
3. 同步更新 `packaging/install/system.sh` 并重新生成 `packaging/install.sh`，消除「桌面版内置核心」的旧假设，支持按 `SHA256SUMS` 解析独立版本文件名。

## 变更清单

- `crates/miyu-cli/src/upgrade/system.rs`：
  - `ANY_ARCH` 扩展为 `["miyu-agent", "miyu-agent-desktop"]`。
  - 新增 `resolve_asset`：优先精确匹配 `<包>-<核心版本>-linux-<架构>.<后缀>`，若组件独立发版则唯一匹配 `<包>-<组件版本>-linux-<架构>.<后缀>`。
  - 若已安装包集合包含 `miyu-agent-desktop`，自动补齐 `SHA256SUMS` 中存在的 `miyu-core`、`miyu-webui`、`miyu-applet`，平滑迁移旧版一体包用户。
- `crates/miyu-cli/src/upgrade/tests/system.rs`：更新桌面元包文件名断言，新增 `independent_component_versions_and_desktop_meta_migration_are_resolved` 测试。
- `packaging/install/system.sh` & `packaging/install.sh`（由 `cargo xtask install-script` 生成）：新增 `resolve_system_file`；移除剥离 `miyu-core` 的旧假设，并在旧版 `miyu-agent-desktop` 在机时顺带拉齐元包与三个零件包。

## 验证

- `sh -n packaging/install.sh`
- `cargo test -p miyu-cli --lib upgrade::tests::system`（7 passed）
- `cargo test -p xtask install_script`（2 passed）
- `cargo clippy -p miyu-cli --all-targets -- -D warnings`
