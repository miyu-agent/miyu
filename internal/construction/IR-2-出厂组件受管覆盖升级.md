# 施工单 IR-2：出厂组件受管覆盖升级（方案 A）

状态：已完成（2026-12-12）

照图纸：`internal/designs/74-组件独立发版.md`（IR3、IR4、第三节 P2）。

## 做什么

1. `miyu-config`：导出 `package::version_cmp(a, b) -> Option<Ordering>` 复用现有 SemVer 比较。
2. `miyu-store`：
   - 本地库 `Desc` 增加 `#[serde(default, skip_serializing_if = "std::ops::Not::not")] pub managed_overlay: bool`。
   - 新增 `packages/overlay.rs`，在 `Packages::checked` 中对 `managed_overlay = true` 的 `home` 副本执行受管选择规则：有 `distro` 层时退让；无 `distro` 层且有 `shipped` 层时，仅当清单可读兼容、声明的可执行文件与页面目录齐全且版本严格高于 `shipped` 才胜出，否则自动回退出厂版。普通用户安装的 `home` 包保持无条件覆盖。
3. `miyu-endpoint`：
   - `package.upgrades` / `package.upgrade` 纳入无 `distro` 层的 `shipped` 组件和受管覆盖副本，只查官方源、要求 `entry.official == true` 且版本严格递增（绝不自动降级），升级时写入 `managed_overlay = true`。
   - 新增 `package.reset {"package"}` RPC，仅移除 `home` 层受管覆盖副本与本地库记录，保留配置、状态与开关；同步登记 `rights.rs`、`methods-v1.txt` 与中英文协议参考文档。
4. `miyu-cli`：新增 `miyu pkg reset <package>` 子命令。

## 验收

- `miyu-store` 单元测试覆盖受管覆盖的 6 种边界（更新完整胜出、缺 bin 回退、同版/更旧退让、坏清单回退、distro 压制、非受管保持原语义）。
- `miyu-endpoint` 单元测试覆盖出厂组件受管升级、不降级、非官方忽略、`needs_newer_miyu` 与 `distro` 跳过。
- `cargo xtask check` 全门禁绿灯。
