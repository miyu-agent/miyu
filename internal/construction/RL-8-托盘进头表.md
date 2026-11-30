## 施工单 RL-8：托盘进 `heads.toml`，`dist` 改出三种体验要的几份

状态：做完了，等合并。打包重做第一路的头一步（2026-11-30 打包施工单 v2 第五节，主人当天对第六节拍了板）。

### 目的

托盘由核心统一编，不再自己发版。`cargo xtask dist` 照三种体验出包：

- 终端版只有核心和终端；
- 只有核心的那一份四种系统都出；
- 托盘在 Linux 上出零件包；
- 每种系统另搭一个桌面版暂存目录，给后面打 msi、dmg 和 Linux 完整包的任务用。

### 改了什么

| 文件 | 改动 |
|---|---|
| `heads.toml`、`xtask/src/heads.rs` | 加 `[applet]`，钉托盘 main 的 `f209383`；`HEADS` 改成 `tui`、`webui`、`applet` 三个 |
| `xtask/src/dist/stamp.rs` | `PLACES` 加托盘 `Cargo.toml` 的 `[package]`。`tauri.conf.json` 不动，归打安装包的任务 |
| `xtask/src/dist.rs` | 拆开，487 → 449 行：取头、编终端和网页挪进 `dist/heads_build.rs`，零件挪进 `split.rs` 的 `parts`，托盘和桌面版放 `dist/applet.rs` |
| `xtask/src/dist/layout.rs` | 终端版去掉 `miyu-web` 和 `packages/webui`；第三方清单只合核心、终端两份；`README.txt` 不再教 `miyu web`，改说 `miyu pkg install webui` 或者装桌面版 |
| `xtask/src/dist/split.rs` | 核心那一份四种系统都出，Windows 是 `miyu-core-V-windows-x86_64.zip` |
| `xtask/src/dist/applet.rs` | 编托盘（macOS 带最低系统 12.0）；Linux 零件包 `miyu-applet-V-linux-<架构>.tar.gz`；桌面版暂存目录 `<dist>/stage/desktop-<系统>/` |
| `xtask/src/dist/check.rs`、`check/desktop.rs`、`check/parts.rs` | 终端版带了网页、托盘就报；`dist-check` 认核心的 zip、托盘的零件包、暂存目录（三个程序能跑、Windows 查导入表、macOS 查链式修正、资源、三份许可证、`miyu check`、`miyu-applet --version`）；核心那一份也查导入表和链式修正 |
| `.github/workflows/release.yml` | Linux 装 `libgtk-3-dev`；查包的个数改成 Linux 5、macOS 4、Windows 2，另查暂存目录；暂存目录打成 tar 传成构建产物 `stage-desktop-<系统>`（不进 Release）；`SHA256SUMS` 要 16 个；加 `workflow_dispatch` 试打：只打包、查包，不签名、不建 Release |
| `packaging/README.md` | 照新的几份改写 |

桌面版暂存目录的样子（托盘仓库 AP-25 的 `stage.py --from` 照它读）：

```
desktop-<系统>/
  miyu  miyu-sandbox  miyu-extract  [miyu-watchdog]  miyu-web  miyu-applet   （Windows 带 .exe）
  resources/                    核心登记了的资源 + packages/webui/（不带 bin/）
  licenses/miyu/                LICENSE、LICENSES/、THIRD-PARTY-LICENSES.txt（核心那一份）
  licenses/miyu-web/            LICENSE、THIRD-PARTY-LICENSES.txt
  licenses/miyu-applet/         LICENSE、THIRD-PARTY-LICENSES.txt
```

托盘的零件包照托盘仓库读两样：`packaging/linux/miyu-applet.desktop`（模板）和 `icons/{32x32,128x128,256x256}.png`。托盘仓库撤 `solo.py` 时要留着这两样。

### 要知道的事

- rc.5 用脚本装的人 `miyu upgrade` 升不到这一版：rc.5 的 `swap::missing` 要求新压缩包里有 `miyu-web`。主人定不做兼容（D-6），发版说明写请重跑一次安装脚本。
- 这一版以后的 `miyu upgrade` 也照旧要 `miyu-web`，要等第二路的 UP-6 改 `swap::missing`。

### 不做什么

- deb、rpm、pacman 包和装包测试是 RL-9；msi、dmg 是 RL-10；安装脚本是 RL-11；AUR、Homebrew 模板是 RL-12；安装文档是 RL-14。
- 不碰 `crates/` 和托盘仓库。

### 验收

1. `cargo test -p xtask` 全过，新加的几条：
   - 托盘的零件包照 `/usr` 摆、桌面文件填好；
   - 暂存目录搭出来查包一条不报，六种弄坏法各报各的；
   - 终端版带了网页、托盘、网页的包文件夹都报；
   - 核心那一份带了托盘也报；
   - macOS 照暂存目录的程序查链式修正；
   - `heads.toml` 钉的每个头都写在 `PLACES` 里。
2. .91 上 `cargo xtask dist --no-order` 打出 Linux 的五个压缩包和暂存目录，`cargo xtask dist-check` 逐个、连暂存目录全过。
3. 门禁全过。
4. 施工分支上手动跑 `release.yml`（`-f version=2026.11.0-rc.98`），dist 四台逐台 success，release 跳过。
