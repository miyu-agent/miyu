# 施工单 IR-2：出厂组件受管覆盖升级（方案 A）

状态：已完成（2026-12-13 审查补全）

照图纸：`internal/designs/74-组件独立发版.md`（IR3、IR4、第三节 P2）。

## 做什么

1. `miyu-config`：导出 `package::version_cmp(a, b) -> Option<Ordering>` 复用现有 SemVer 比较。
2. `miyu-store`：
   - 本地库 `Desc` 增加 `#[serde(default, skip_serializing_if = "std::ops::Not::not")] pub managed_overlay: bool`。
   - 新增 `packages/overlay.rs`，在 `Packages::checked` 中对 `managed_overlay = true` 的 `home` 副本执行受管选择规则：有 `distro` 层时退让；无 `distro` 层且有 `shipped` 层时，仅当清单可读且满足运行核心最低版本（由 `Found::read` 中的 `package::read_for(&text, RUNNING)` 检查）、声明的可执行文件与页面目录齐全且版本严格高于 `shipped` 才胜出，否则自动回退出厂版并在生效项记录 `OverlayFallback` 原因（同步输出至 `package.list`/`package.info` 的 `overlay_fallback` 字段与 `tracing::warn!` 日志）。普通用户安装的 `home` 包保持无条件覆盖。
   - 读盘开销：`overlay::settle` 仅在同编号存在至少两层且顶层为 `home` 时读取本地库 `desc`，干净安装（无覆盖）为 0 次额外读盘。
3. `miyu-endpoint`：
   - `package.upgrades` / `package.upgrade` 纳入无 `distro` 层的 `shipped` 组件和受管覆盖副本，只查官方源、要求 `entry.official == true` 且版本严格递增（绝不自动降级），升级时写入 `managed_overlay = true`。用户已显式卸载的出厂组件（`etc/removed/<id>`）不在 `system_packages()` 生效列表中，不会被重新安装或写入受管副本。
   - 新增 `package.reset {"package"}` RPC，仅移除 `home` 层受管覆盖副本与本地库记录，保留配置、状态与开关；对非受管覆盖包返回专门的 `not_managed_overlay` 拒绝原因与清晰中英文提示；同步登记 `rights.rs`、`methods-v1.txt` 与中英文协议参考文档。
4. `miyu-cli`：新增 `miyu pkg reset <package>` 子命令。
5. `docs/next-release-note.md`：在「改动」顶部补充用户可见说明。

## 已知边界与后续项

- **编译参数对齐（设计 7.3，第二轮审查第 5 项修正）**：
  - **更正**：Windows 静态 CRT（`-C target-feature=+crt-static`）**不是性能优化，而是运行可用性要求**——不静态链接的程序依赖 `VCRUNTIME140.dll`，在未安装 VC++ 2015–2022 运行库的 Windows 机器上会直接启动失败；函数排序优化（macOS/Linux `order`）才属于启动性能优化。
  - 逐项核对核心整机包与两个头 `release.yml` / `.cargo/config.toml` 的现状：

    | 项目 | 核心整机包（`miyu`） | `miyu-tui` 独立发版（改动前） | `miyu-web` 独立发版（改动前） | 对齐措施 |
    |---|---|---|---|---|
    | Windows 静态 CRT（`+crt-static`） | `.cargo/config.toml` 与 `release.yml` 均已开启，且 `dist-check` 检查 PE 导入表 | **未开启**（`.cargo/config.toml` 与 `release.yml` 均无） | **未开启**（`.cargo/config.toml` 与 `release.yml` 均无） | 已分别提交独立 PR：`miyu-tui#537`、`miyu-web#100` |
    | 函数排序优化（order） | `release.yml`（Linux QEMU / macOS 探针） | 未开启（仅影响启动性能，不影响功能） | 未开启（仅影响启动性能，不影响功能） | 后续按需补齐 |
    | 许可证文件（`LICENSE` + `THIRD-PARTY-LICENSES.txt`） | `xtask dist` 校验齐全 | `release.yml:48` 已打入 `tui/` | `tools/pack-web.py` 已打入 `dist/webui/` | 已对齐 |
    | Unix 可执行权限（`0755`） | `xtask dist-check` 校验执行位 | `release.yml:47` 已 `chmod 755` | `tools/pack-web.py` 保留执行位 | 已对齐 |

  - **发布依赖**：**本 PR 依赖 `miyu-agent/miyu-tui#537` 与 `miyu-agent/miyu-web#100` 合并并发布带静态 CRT 的新版 `.miyu` 包；在两者合并并发布之前，不在 Windows 上开放出厂组件的受管覆盖升级。**
- **Windows 运行中网页服务文件占用（设计 4.5）**：本 PR 复用现有 `install::stage` / 备份恢复机制，尚未单独实现 Windows 文件占用下的延迟切换队列，留作后续独立施工单补齐（当前建议升级后重启网页服务生效）。

## 验收

- `miyu-store` 单元测试覆盖受管覆盖的 8 种边界（更新完整胜出、缺 bin 回退、同版/更旧退让、坏清单回退、要求更高核心版本回退、`distro` 压制、非受管保持原语义、已卸载出厂 `webui` 不再进入生效列表）及 `OverlayFallback` 原因断言。
- `miyu-endpoint` 单元测试覆盖出厂组件受管升级、不降级、非官方忽略、`needs_newer_miyu` 与 `distro` 跳过。
- 变异验证 + `cargo test` + `cargo clippy` + `cargo fmt --check`。
