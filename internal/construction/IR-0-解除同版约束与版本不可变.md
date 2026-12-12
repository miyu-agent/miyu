## IR-0：解除同版约束与版本不可变

状态：待施工（2026-12-13，设计见 `internal/designs/74-组件独立发版.md` 第三节、第八节）。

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
