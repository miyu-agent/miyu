# 施工单 IR-6：整机打包复用已发布组件包

状态：已完成
日期：2026-12-12
设计：`internal/designs/74-组件独立发版.md`（IR7）

## 目标

为 `cargo xtask dist` 增加可选参数 `--reuse-miyu <目录>`，允许整机发布直接消费已经构建并发布的 `tui`、`webui` `.miyu` 组件包，而不再强制每次整机发版都从源码重新编译所有组件。

## 变更清单

- `xtask/src/dist/reuse.rs`：
  - 新增 `try_tui` 与 `try_web`，按 `<id>-<版本>-<target>.miyu`（或 `<id>.miyu`）匹配目标平台 `.miyu` 归档。
  - 解压 ZIP（支持根目录或单层顶目录结构，拦截路径穿越），校验 `[package].id`、`[package].version`、`[package].miyu`（使用 `miyu_config::package::needs_newer` 验证核心版本满足下限）、`LICENSE`、`THIRD-PARTY-LICENSES.txt` 与 `bin/<程序>` 可执行权限。
  - 内置单元测试覆盖正常解包校验与核心版本不足拒绝。
- `xtask/src/dist.rs` & `xtask/src/dist/tests.rs`：
  - `Options` 新增 `reuse_miyu: Option<PathBuf>`，解析 `--reuse-miyu <目录>`。
  - 对命中的组件跳过源码编译，直接复用其二进制、包文件列表与第三方许可；未命中的组件自动回退源码构建，保持完全向后兼容。

## 验证

- `cargo fmt --all`
- `cargo test -p xtask`（含 `dist::reuse::tests`）
- `cargo xtask check`（全仓库门禁）
