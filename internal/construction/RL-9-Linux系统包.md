## 施工单 RL-9：Linux 的 deb、rpm、pacman 包和装包测试

状态：做完了，等合并。打包重做第一路的第二步，接着 RL-8（2026-11-30 打包施工单 v2 第四节、第五节）。

### 目的

Release 里多出 Linux 的系统包，deb、rpm、pacman 各 11 个：

- 六个包：`miyu-core`、`miyu-tui`、`miyu-webui`、`miyu-applet`、`miyu-agent`（终端版虚包）、`miyu-agent-desktop`（桌面版）；
- 除了虚包，都分 x86_64、aarch64 两种（主人 2026-11-30 定 D-3 出 aarch64）。

不管先装终端版还是桌面版，机器上最后都只有一份核心。CI 在干净的容器里装一遍来证明这一点。

### 改了什么

| 文件 | 改动 |
|---|---|
| `packaging/linux/nfpm/*.yaml`（6 份） | deb、rpm 的模板。核心进 `/usr/lib/miyu/`，`/usr/bin/miyu` 链过去，旁边是 `install.toml`（`channel` 是 deb 或 rpm）；终端、网页进 `/usr/share/miyu/packages/`；托盘照 `/usr` 逐个列（不整层放进 `/usr`，免得 rpm 认成这个包拥有 `/usr`）。依赖照 glibc 2.39 的基线；rpm 依赖写 soname |
| `packaging/aur/*/PKGBUILD.in` | 和 AUR 共用：`install.toml` 的 `channel` 改成 `@CHANNEL@`；零件依赖带版本的核心；`miyu-applet` 改从核心的 Release 下载；`miyu-agent` 改成终端版虚包；新加 `miyu-agent-desktop`；删掉过渡包 `miyu/`、`miyu-agent-git/` |
| `xtask/src/linux_packages.rs` | 新子命令 `cargo xtask linux-packages <标签> --dist <零件目录>`：解开零件、填 nfpm 模板、调 nfpm、填 pacman 的 PKGBUILD。`--next` 打升级测试用的下一版（包的版本后面加 `.1`） |
| `xtask/src/packaging.rs` | AUR 只填 `miyu-core`、`miyu-tui`、`miyu-agent`、`miyu-agent-desktop`（D-5）；撤掉 `--applet`；`SHA256SUMS` 里没发的系统不再当错，模板用到了才报；桌面版照三份零件填 |
| `xtask/src/release.rs`、`main.rs` | 发版的几个子命令挪出 `main.rs`（那个文件正好 500 行） |
| `packaging/linux/makepkg.sh` | 在 Arch 容器里打 pacman 包。源文件照 `.SRCINFO` 从零件目录拷进来，aarch64 改 `CARCH` 打 |
| `packaging/linux/test-packages.sh` | 在容器里装一遍：先终端后桌面、先桌面后终端、只装核心、升级、卸载。每一步查 `/usr/lib/miyu/miyu` 只归一个包，查 `--version` 和 `ldd` |
| `.github/workflows/linux-packages.yml`、`release.yml` | 新的可复用工作流 `linux-packages.yml`，`release.yml` 在 dist 之后调它：build（nfpm 钉 2.49.0、核哈希；makepkg 在 `archlinux:latest`；拆开看关系）、test（Ubuntu 24.04、Debian 13、Fedora、openSUSE Tumbleweed、Arch，arm64 的 deb 在 arm 机器上测）。放在单独的文件里，免得 `release.yml` 过 500 行。`release` 等它，`SHA256SUMS` 要 49 个 |
| `packaging/test-aur.sh`、`.github/workflows/packaging-test.yml` | 跟着改：真装时装终端版，再装桌面版换掉 `miyu-core` |
| `packaging/README.md` | 写明这几样 |

### 实测才知道的

见「验收」第 3、4 条的结果；没核实的写在汇报里。

### 不做什么

- 安装脚本走系统包是 RL-11；`miyu upgrade` 认 `channel = "deb"` 这些是第二路的 UP-6。
- Homebrew 的模板、`test-brew.sh` 是 RL-12。
- 不发 AUR。

### 验收

1. `cargo test -p xtask` 全过，新加的几条：
   - 版本和文件名的写法；
   - 找零件、解零件；
   - 六份 nfpm 模板两种格式都填得全、关系照表写；
   - pacman 的 PKGBUILD 照零件的哈希填、`--next` 只改版本；
   - AUR 只填四份；
   - 只有桌面版写 `replaces`。
2. .91 上照 RL-8 打的零件跑 `cargo xtask linux-packages`，nfpm 打出 deb、rpm，拆开看版本和关系。
3. .91 上用无特权 podman 起 `archlinux`，跑 `makepkg.sh`、`test-packages.sh pacman`。
4. 施工分支手动跑 `release.yml`，`linux-packages / build` 和六台 `linux-packages / test` 逐台 success。
5. 门禁全过。
