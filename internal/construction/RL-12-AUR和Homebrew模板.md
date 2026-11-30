## 施工单 RL-12：AUR、Homebrew 的模板改成终端版和桌面版

状态：做完了，等合并。打包重做第一路的第五步，接着 RL-11（2026-11-30 打包施工单 v2 第五节；主人当天定 D-5，npm 取消）。

### 目的

`cargo xtask packaging` 填出来的就是正式版那天要推的：

- AUR：`miyu-core`、`miyu-tui`、`miyu-agent`（终端版）、`miyu-agent-desktop`（桌面版）。这四个在 RL-9 已经改好，和 Release 里的 pacman 包共用模板。
- Homebrew：formula `miyu-core`、`miyu-tui`、`miyu-agent`（终端版），cask `miyu-agent-desktop`。cask 装的就是 dmg 里那个 `Miyu.app`。

### 改了什么

| 文件 | 改动 |
|---|---|
| `packaging/homebrew/miyu-agent.rb.in` | 只依赖 `miyu-core`、`miyu-tui`，照旧装一份 `SHA256SUMS`；caveats 说网页、托盘装桌面版的 cask |
| `packaging/homebrew/miyu-agent-desktop.cask.rb.in`（新） | 装 `miyu-agent-desktop-V-macos-aarch64.dmg` 里的 `Miyu.app`，和 dmg 同一个全家桶（核心、终端、网页、托盘，主人 2026-11-30 晚定），自带核心、不依赖 formula。另外几样：<br>- `depends_on arch: :arm64`、`macos: :monterey`；<br>- `uninstall quit` 托盘；<br>- 不链 `bin/miyu`，不和 formula 抢；<br>- caveats 写放行办法和托盘菜单「安装命令行工具…」 |
| 删掉 `miyu-webui.rb.in`、`miyu-applet.cask.rb.in` | 网页、托盘只在桌面版里 |
| `xtask/src/packaging.rs` | Homebrew 填三个 formula 和桌面版的 cask；桌面版另有 `@DMG_SHA256@`（照 `SHA256SUMS` 里的 dmg） |
| `packaging/test-brew.sh`、`packaging-test.yml` | 静态检查 cask。真装时先装终端版的 formula，再装桌面版的 cask，查 `Miyu.app` 里的 `miyu --version`；`spctl --assess` 和隔离标记只记不判，给放行的文档留证据 |
| `packaging/README.md` | 写明这几样 |
| `heads.toml` | `[applet]` 换钉到托盘 AP-27 合进 main 的 `05f5faa`：托盘不再自己发版，`stage.py`、`{macos,windows}.json`、`windows/*.wxs` 留给核心的发版用 |

`--applet`、`--applet-sums` 在 RL-9 已经撤掉；`test-aur.sh` 在 RL-9 已经改成先终端版、后桌面版。

### 不做什么

- 不推 AUR、不推 tap，正式版那天做（AUR-1、H-1）。
- npm 不做（主人 2026-11-30 取消 RL-13）。
- 安装文档是 RL-14。

### 验收

1. `cargo test -p xtask` 全过：Homebrew 填三个 formula 和 cask，cask 用 dmg 的哈希、不链 `bin/miyu`；缺了 dmg 的报错。
2. .91 上用无特权的 podman 起 `archlinux`，跑 `test-aur.sh static`。
3. 施工分支推上去，`packaging-test` 静态那一趟两台 success（Arch 容器、macOS 的 `brew style`）。
4. 门禁全过。真装要等 rc.6 公开。
