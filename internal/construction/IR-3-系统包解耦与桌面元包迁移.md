# 施工单 IR-3：系统包解耦与桌面元包迁移（含 IR-5）

状态：已完成
日期：2026-12-12
设计：`internal/designs/74-组件独立发版.md`（IR3、IR5）

## 目标

1. 解除 deb / rpm / AUR / pacman / Homebrew 系统包对核心同版本的精确依赖，改为依据组件自身版本与声明的最低核心版本（`>=`）生成包元数据。
2. 将 Linux 下的 `miyu-agent-desktop` 从互斥一体包迁移为无载荷元包（`arch: all/any`），仅依赖 `miyu-core`、`miyu-webui`、`miyu-applet`，允许与 `miyu-agent` 共存并分别升级组件。
3. 为 Homebrew 增加独立 `miyu-webui` formula 模板。

## 变更清单

- `packaging/linux/nfpm/{miyu-tui,miyu-webui,miyu-applet,miyu-agent,miyu-agent-desktop}.yaml`：全面切换为 `@PKG_VERSION@` 与 `>= @MIN_CORE_VERSION@` / `@MIN_TUI_VERSION@` / `@MIN_WEBUI_VERSION@` / `@MIN_APPLET_VERSION@`；`miyu-agent-desktop.yaml` 改为无载荷元包，移除 `conflicts`/`replaces`/`provides`。
- `packaging/aur/{miyu-tui,miyu-webui,miyu-applet,miyu-agent,miyu-agent-desktop}/PKGBUILD.in`：依赖改由 `@MIN_CORE_PKGVER@` 等占位填入；`miyu-agent-desktop` 改为 `arch=('any')` 无载荷元包。
- `packaging/homebrew/miyu-webui.rb.in`：新增独立 WebUI Homebrew formula 模板。
- `xtask/src/packaging.rs`、`xtask/src/linux_packages.rs` 及对应测试：
  - `FILES` 纳入 `miyu-webui.rb.in`；`Release` 支持 `--min-core` 与 `with_min_core`，生成 `@MIN_*_PKGVER@`。
  - `PACKAGES` 将 `miyu-agent-desktop` 设为非架构相关元包；从解开的组件 `package.toml` 读取 `[package].version` 和 `[package].miyu` 填入 nfpm 与 pacman 模板。
- `crates/miyu-endpoint/src/methods/later.rs`：将 `package.reset` 登记为后台长任务（与 `package.remove`/`package.upgrade` 一致），满足 `pace` 门禁。

## 验证

- `cargo fmt --all`
- `cargo test -p xtask`（227 passed，含 `packaging`、`linux_packages`、`pace` 门禁）
- `cargo clippy -p xtask --all-targets -- -D warnings`
