## IR-0：解除同版约束与版本不可变

状态：已完成（2026-12-13，设计见 `internal/designs/74-组件独立发版.md` 第三节、第八节）。

### 目的

解除 `miyu` 构建工具对终端界面、网页界面和托盘与核心必须同版本号的硬性限制，并在官方打包工作流中禁止覆盖已发布的同版本产物，为后续独立发版建立版本不可变前提。

### 蓝图改哪几节

- `internal/designs/59-发版.md` 第十节第 4 条（由 `74-组件独立发版.md` 取代）：正式版不再要求 `tui`、`webui` 与核心版本号一致，改为校验组件 `Cargo.toml` 与 `package.toml` 自洽、当前核心版本满足组件的 `miyu` 最低版本要求且协议兼容；演练版（`-rc.N`）不再覆盖组件自身版本号，仅在需要时处理演练核心的最低版本校验兼容。
- 涉及跨仓库改动：`miyu-agent/packages` 的 `.github/workflows/pack.yml` 移除 `gh release upload` 的 `--clobber` 参数，并在全部目标平台产物校验通过后再公开 Release。

### 不做什么

- 不改核心的三层加载、遮蔽与升级逻辑（归 IR-2）。
- 不改跨版本协议 CI 与 `hello` 握手版本提示（归 IR-1）。
- 不改 AUR、nfpm、Homebrew 打包模板和 `miyu-agent-desktop` 元包拆分（归 IR-3 到 IR-5）。
- 不改整机构建改为直接下载复用 `.miyu`（归 IR-6）。

### 验收

1. 在 `xtask/src/dist/stamp.rs` 的单元测试中，验证核心为 `2026.12.0` 时，搭载 `2026.12.1` 或 `2026.12.3` 且 `miyu = "2026.12.0"` 的组件可以通过检查；组件 `Cargo.toml` 与 `package.toml` 版本不一致时报错；组件 `miyu` 下限高于当前核心版本时报错。
2. 验证演练号（例如 `2026.12.0-rc.1`）不再篡改组件自身 `version`，且核心演练打包可以正常通过校验。
3. 在 `miyu` 仓库运行 `cargo xtask check` 全部通过。
4. 在 `packages` 仓库核对 `.github/workflows/pack.yml` 不再包含 `--clobber`，且同版本重复上传会被明确拒绝。

### 风险

- `xtask/src/dist.rs` 或 `xtask/src/packaging.rs` 中可能还有隐含假设「组件版本等于核心版本」的拼接路径或文件名校验；施工前先全局检索 `stamp` 与 `heads` 调用点并补齐对应测试。
- 现有 `heads.toml` 指向的 TUI 提交（`01da278d`）版本号仍为 `2026.12.0` 但代码不同于已发布标签 `v2026.12.0`（`87ad105d`）；在正式启用不可变发布前，需要将后续 TUI 改动升号为 `2026.12.1` 再打标签。

### 托盘不再同号后的安装包版本来源核查（第二轮审查第 4 项，待项目主人定夺）

经核查代码，三类桌面/托盘产物的版本号来源如下：

1. **Windows MSI**：
   - 文件名 `miyu-agent-desktop-<核心版本>-windows-x86_64.msi` 取自核心发版标签 `TAG`（`.github/workflows/installers.yml:103`）。
   - MSI 内部供 Windows Installer 判断升级的 `ProductVersion`（`bundle.windows.wix.version`）由托盘仓库 `miyu-applet/packaging/version.py:36-49,62-65` 根据 `miyu-applet/Cargo.toml` 的 `[package].version` 换算（如 `2026.12.0` → `26.12.99`，`2026.12.1` → `26.12.199`）；此前在 `installers.yml:73` 调用 `version.py --tag "${TAG}"`。
   - **关键耦合**：`miyu-applet/packaging/version.py:113-128`（`follow_tag`）目前在正式标签（如核心发 `v2026.12.1`）下要求 `TAG == f'v{cargo_version()}'`，否则直接报错退出；即使放宽该检查，若 `wix.version` 仍取托盘未递增的版本（如仍为 `26.12.99`），新 MSI 装在旧 MSI 上时 Windows Installer 会视作同版本而非升级（MajorUpgrade 不会触发）。
2. **macOS DMG**：
   - 文件名 `miyu-agent-desktop-<核心版本>-macos-aarch64.dmg` 取自核心发版标签 `TAG`（`.github/workflows/installers.yml:89`）。
   - `Miyu.app/Contents/Info.plist` 的 `CFBundleShortVersionString` 取自 `miyu-applet/tauri.conf.json` 的 `version`（在 `installers.yml:73` 经 `version.py --tag "${TAG}"` 核对或改写）。
3. **Linux 托盘分包（deb / rpm / pacman）**：
   - deb / rpm（`packaging/linux/nfpm/miyu-applet.yaml:8`）与 pacman（`packaging/aur/miyu-applet/PKGBUILD.in:9`）均直接取**核心发布版本**（`@VERSION@` / `@PKGVER@`，见 `xtask/src/linux_packages.rs` 与 `xtask/src/packaging.rs`）。

#### 已拍板方案（方案 A）

项目主人已拍板采用**方案 A**：Windows MSI 的 `ProductVersion` 与 macOS `.app` 的 `CFBundleShortVersionString` 统一跟随**核心发布版本**（标签去掉开头的 `v`），不要求同号的只是托盘程序自报的版本（`miyu-applet --version`）。

- **MSI 版本映射规则**（沿用 `miyu-applet/packaging/version.py` 的 `wix()` 规则，已同步到核心 `packaging/installer-version.py` 与托盘仓库 PR `miyu-agent/miyu-applet#33`）：
  - `年 - 2000`、`月`、`当月版次 * 100 + (rc 或正式版 99)`（年 `2000..=2255`，月 `1..=12`，`rc` `1..=98`，第三段上限 `65535`）。
  - 示例：`2026.12.0` → `26.12.99`；`2026.12.1-rc.1` → `26.12.101`；`2026.12.1-rc.10` → `26.12.110`；`2026.12.1` → `26.12.199`；`2026.12.0-rc.98` → `26.12.98`。
  - 在 MSI 三段数字比较下，`rc.1 < rc.2 < rc.10 < 正式版` 严格成立，且已装 `2026.12.0`（`26.12.99`）可被 `2026.12.1-rc.1`（`26.12.101`）与 `2026.12.1`（`26.12.199`）正常升级。
- **实现**：`.github/workflows/installers.yml` 通过 `packaging/installer-version.py --overlay <macos|windows> --tag "${TAG}"` 生成 Tauri 叠加配置并传入 `cargo tauri bundle`，不再调用会改写托盘 `Cargo.toml` 的旧逻辑；拆包核对步骤同时校验 `Info.plist` 的 `CFBundleShortVersionString` 与 MSI 的 `ProductVersion`。
