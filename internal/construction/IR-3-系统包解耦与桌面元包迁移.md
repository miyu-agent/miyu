# 施工单 IR-3：系统包依赖解耦（阶段一/二，含 Homebrew `miyu-webui`）

状态：真机验证已补（2026-12-15，记录在 PR #104），待合并
日期：2026-12-13
设计：`internal/designs/74-组件独立发版.md`（第五节 5.1–5.5、IR3、IR5）

## 分阶段边界（对照设计 5.5 与 core1 审查意见四.1）

设计第五节第 5 条明确要求桌面包迁移分三阶段、高风险独立周期推进：
- **阶段一（本 PR）**：补齐并解耦分包依赖（`miyu-core`、`miyu-tui`、`miyu-webui`、`miyu-applet`、`miyu-agent` 使用组件自身版本与 `>= @MIN_CORE_VERSION@`），**保留 `miyu-agent-desktop` 一体包形态及 `provides`/`conflicts`/`replaces`**；同时在 deb/rpm 分包补上对旧一体包的带上限接管声明（`miyu-agent-desktop (<< 2026.13.0)` / `< 2026.13.0`）。
- **阶段二（本 PR，见 IR-4）**：发布同时识别新旧两种桌面形态（分架构一体包 `linux-<arch>` 与无载荷元包 `linux-any`）的 `miyu upgrade` 与 `install.sh`。
- **阶段三（后续独立发布周期，IR-5b）**：待阶段一/二落地并完成全发行版真机验证后，再将 `miyu-agent-desktop` 切换为无载荷元包（`arch: any/all`，移除 `conflicts`/`replaces`/`provides`）。

## 元包版本号规则（回应审查意见四.7）

- `miyu-agent`（终端元包）与阶段三后的 `miyu-agent-desktop`（桌面元包）版本号**跟随核心发布版本（`@VERSION@` / `@PKGVER@`）**，在核心发版或最低依赖下限（`@MIN_CORE_*`、`@MIN_TUI_*`、`@MIN_WEBUI_*`、`@MIN_APPLET_*`）变化时随之递增。

## 变更清单

- `packaging/linux/nfpm/{miyu-core,miyu-tui,miyu-webui,miyu-applet,miyu-agent}.yaml`：分包的包内版本切换为 `@PKG_VERSION@`（文件名仍带核心版本，见上） 与 `>= @MIN_CORE_VERSION@` / `@MIN_TUI_VERSION@` / `@MIN_WEBUI_VERSION@`；`miyu-core`、`miyu-webui`、`miyu-applet` 增加带上限接管声明（deb：`breaks` + `replaces: miyu-agent-desktop (<< 2026.13.0)`；rpm：`conflicts: miyu-agent-desktop < 2026.13.0`）。`miyu-agent-desktop.yaml` 维持阶段一/二一体包形态。
- `packaging/aur/{miyu-tui,miyu-webui,miyu-applet,miyu-agent}/PKGBUILD.in`：依赖改由 `@MIN_CORE_PKGVER@` 等占位填入；`miyu-agent-desktop/PKGBUILD.in` 维持阶段一/二一体包形态。
- `packaging/homebrew/miyu-webui.rb.in`：新增独立 WebUI Homebrew formula 模板。
- `xtask/src/packaging.rs`、`xtask/src/linux_packages.rs` 及对应测试：`FILES` 纳入 `miyu-webui.rb.in`；`Release` 支持 `--min-core` 与 `with_min_core`；从组件 `package.toml` 读取 `[package].version` 和 `[package].miyu` 填入 nfpm 与 pacman 模板。

## Release 文件名规则（2026-12-15 复核补）

- Release 里六个系统包的**文件名一律带核心版本**：`<包>-<核心版本>-linux-<架构>.<后缀>`（终端版虚包写 `any`），和 v2026.12.1 一样；包**里**写的版本、依赖下限才照组件自己的版本与 `>=` 最低核心（本 PR 的新做法）。
- 原因：已发布的 2026.12.0、2026.12.1 的 `miyu upgrade` 照核心版本精确拼文件名，在新 Release 的 `SHA256SUMS` 里找不到就报缺文件、不升级。终端、网页独立发版（版本和核心不同）以后文件名若跟着组件版本走，装着这两版的 deb/rpm/pacman 用户就升不上来。
- 守卫：`xtask/src/linux_packages/tests.rs` 的 `release_file_names_stay_findable_by_the_released_upgrader`（照抄 v2026.12.1 的拼名规则逐个去找）；`makepkg.sh`、`test-packages.sh`、`linux-packages.yml` 同样按核心版本起名、找文件。新的 `resolve_asset` 两种名字都认。

## 留待后续

- 核心发新版而终端、网页版本没变时，同一个组件版本号的系统包会随核心发版重新打一遍（内容可能不同），和设计 74 第三节「版本不可变」有冲突；要么组件版本不变时沿用上一份产物，要么只改打包时递增 Debian revision / RPM release / pkgrel。本 PR 不处理。

## Arch / pacman 升级路径（回应审查意见四.3）

旧一体包声明 `conflicts=('miyu-core' 'miyu-webui' 'miyu-applet')`，升级策略按装法区分：
1. **`pacman -U`（Release 本地包 / `miyu upgrade`）**：
   - 阶段一/二：`miyu-agent-desktop` 仍为一体包，单次 `pacman -U miyu-agent-desktop-<ver>-linux-<arch>.pkg.tar.zst` 原地替换，不会触发与分包冲突。
   - 阶段三切元包时：必须将 `miyu-core`、`miyu-webui`、`miyu-applet` 与新版元包 `miyu-agent-desktop` 放进**同一条 `pacman -U` 事务**，pacman 在单一事务内卸载旧一体包并安装元包与三个分包，避免文件归属和 `conflicts` 阻断。
2. **`paru` / `yay`（AUR 助手）**：
   - 阶段一/二：AUR 仅发 `miyu-core`、`miyu-tui`、`miyu-agent`、`miyu-agent-desktop`，一体包与分包边界不变，`paru -Syu` / `yay -Syu` 行为与 2026.12.0 一致。
   - 阶段三切元包前需在真机实测 `paru -Syu` / `yay -Syu` 按依赖拓扑逐包构建安装时是否被旧一体包 `conflicts` 拦住；若逐包安装被拦，需在阶段三同步说明一次性 `pacman -U` 或先 `pacman -Rdd miyu-agent-desktop` 再装分包/元包的迁移路径（参见 issue #81）。

## 合并前真机验证清单（无特权容器 / VM / systemd-nspawn，严禁特权容器）

Arch、Debian/Ubuntu、Fedora 各执行一遍，命令与输出贴在 PR #104（2026-12-15，试打包 run 49478625599 的产物）：
- [x] 全新安装终端版（`miyu-agent`）；全新安装桌面版（`miyu-agent-desktop`）；两者并存
- [x] 从 2026.12.0 桌面一体包升级
- [x] 从 2026.12.0 分包（`miyu-core` + `miyu-tui` + `miyu-agent`）升级
- [x] 跳过中间版本直接升级
- [ ] 执行 `miyu upgrade`，升级后验证 `miyu --version`、网页界面与托盘均能正常启动（没有更新的已签名 Release，整条路没走；文件名解析已用真实 SHA256SUMS 核过）
- [x] 卸载后检查 `/usr/lib/miyu`、`/usr/share/miyu`、`/usr/bin/miyu*` 无残留无主文件
