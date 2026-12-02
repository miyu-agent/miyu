# packaging

给用户的说明见 [安装](../docs/zh/guide/install.md)、[常驻和服务器](../docs/zh/guide/service.md)。

安装包、系统要用的文件。个人机器上那四份（systemd 用户服务、XDG 自启动、launchd、Windows 任务计划）也是 `miyu service enable` 写的样子：它照这里的编进程序，换上 `miyu` 的真实位置，改了这里的跟着变。写打包脚本（PKGBUILD、deb、rpm、Homebrew、安装脚本）的那一步照这里装。设计见 `internal/designs/12-进程形态与分发.md` 第二、四节。

| 目录 | 是什么 |
|---|---|
| `mime/miyu.xml` | `.miyu` 包文件的类型：装进 `share/mime/packages/` |
| `systemd/user/miyu.service` | 个人机器上让核心一直开着：systemd 用户服务 |
| `xdg/miyu.desktop` | 同上，给没有 systemd 用户会话的桌面：XDG 自启动 |
| `macos/miyu.plist` | 同上，macOS：launchd 的用户代理 |
| `windows/miyu.xml` | 同上，Windows：登录时启动的任务计划，不要管理员 |
| `windows/msi-languages.ps1` | 打桌面版的 msi 时把三种语言并成一个（`installers.yml` 调它） |
| `systemd/system/miyu.service`、`miyu-web.service` | 服务器的样例：systemd 系统服务，核心和网页软件 |
| `init/{openrc,runit,dinit}/` | 服务器的样例：别的初始化系统 |

终端版的压缩包由 `cargo xtask dist` 打（设计见 `internal/designs/59-发版.md`，施工 RL-8 改成三种体验）：本机打本机那一种
`miyu-<版本>-<系统>.tar.gz`（Windows 是 `.zip`），照 `heads.toml` 取三个头（终端、网页、托盘）一起编。终端版里是核心的程序（Linux、macOS 上
四个，多一个看门的 `miyu-watchdog`；Windows 上三个）和 `miyu-tui`、`resources/`（带终端的包文件夹）、`LICENSE`、合了核心和终端的
`THIRD-PARTY-LICENSES.txt`、`README.txt`，不带网页和托盘。放在 cargo 的 target 目录下的 `dist/`，`--out` 换地方。`cargo xtask dist-check <压缩包>`
发布前查包；推 `v<版本>` 标签时 `.github/workflows/release.yml` 在四种机器上打包、查包，写 `SHA256SUMS`、用发版钥匙签、加构建出处证明，
建草稿 Release。在施工分支上手动跑 `release.yml`（`-f version=<工作区版本>-rc.N`）只打包、查包，不签名、不建 Release。

`cargo xtask dist` 另打几份零件给系统包用（设计见 `internal/designs/60-系统源分包.md`）：

- `miyu-core-<版本>-<系统>.tar.gz`（Windows 是 `.zip`，四种系统都有）：一层同名目录，核心的程序、只有核心的 `resources/`（不带头）、`LICENSE`、
  核心的 `THIRD-PARTY-LICENSES.txt`。整层放进 `/usr/lib/miyu/`（Homebrew 是 `libexec/`），`miyu` 链进 `bin/`。
- `tui-<终端版本>-<系统>.tar.gz`、`webui-<网页版本>-<系统>.tar.gz`（名字照包编号，Windows 不出）：里面直接是包文件夹，程序在它的 `bin/`。
  原样拷进 `share/miyu/packages/`（`/usr/share/miyu/packages/tui/`），核心照系统加装那一层认它。版本照头自己的清单。系统源里的包名
  照旧是 `miyu-tui`、`miyu-webui`。
- `miyu-applet-<版本>-linux-<架构>.tar.gz`（只 Linux 出）：一层同名目录，里面照 `/usr` 摆：`bin/miyu-applet`、
  `share/applications/miyu-applet.desktop`、`share/icons/hicolor/<尺寸>/apps/miyu-applet.png`、`share/licenses/miyu-applet/`。

另有桌面版暂存目录 `dist/stage/desktop-<系统>/`（不发布）：核心的程序、`miyu-web`、`miyu-applet` 放一起（macOS、Windows 的另带终端 `miyu-tui`、`packages/tui/`，dmg、msi 是全家桶，施工 RL-10），`resources/` 带网页的包文件夹，
`licenses/` 下核心、网页、托盘三份许可证。`release.yml` 把它打成 tar 传成构建产物 `stage-desktop-<系统>`，给打 msi、dmg 的任务用。
`.github/workflows/installers.yml`（施工 RL-10）照它用托盘仓库的 `stage.py --from` 和 Tauri 的打包工具打桌面版：
`miyu-agent-desktop-<版本>-macos-aarch64.dmg`、`miyu-agent-desktop-<版本>-windows-x86_64.msi`，没签名、没公证。Tauri 的打包工具一种语言打一个 msi，
`windows/msi-languages.ps1`（施工 RL-18）把它们并成一个：英文那一份当基础，简体中文、日文用 Tauri 带的 WiX 3 的 `torch -t language` 比出
语言转换，内嵌进基础的 `_Storages`（名字是 LCID 2052、1041），摘要信息的 Template 写 `x64;1033,2052,1041`，Windows Installer 照用户的
界面语言自动套。

`dist-check` 也认这几种和暂存目录：头那一份要同一目录里有核心那一份，照系统加装层放好问核心认不认得出；暂存目录要跑得起
`miyu check` 和 `miyu-applet --version`。

发行页的说明最前面是下载表（施工 RL-24）：`release-notes.sh <标签> <仓库> <目录>` 印「## 下载」一节，桌面版照系统一行一格、点了就下，终端版给安装命令；表里的文件不在目录里就停下。`release.yml` 建草稿时调它。

安装脚本：`install.sh`（Linux、macOS）、`install.ps1`（Windows）装终端版，照发行版订阅 `releases.atom` 挑版本（不问 GitHub API，施工 UP-5）。
`install.sh` 由 `cargo xtask install-script` 照 `install/` 下五份拼出来（施工 RL-11），改那几份再拼。

- Linux 上认出 apt、dnf、zypper、pacman 的（施工 RL-11）：用 sudo 装 Release 里的系统包 `miyu-core`、`miyu-tui`、`miyu-agent`。先核签名，核不了（没有
  OpenSSL 3）就停。装了桌面版的只送终端和虚包，桌面版不是这一版的一起换。家目录已经有一份的停下。
- 别的 Linux、macOS、加了 `--home` 的、Windows：下载这一种的压缩包，核签名（核不了的说一句）、核 SHA-256、跑一次新的 `miyu --version`，装进
  `~/.local/lib/miyu/`（链到 `~/.local/bin/miyu`）或者 `%LOCALAPPDATA%\Programs\Miyu\`（加进用户的 PATH）。旁边写 `install.toml`：
  `channel = "script"`，`bundle` 是 `agent` 或 `core`，`miyu upgrade` 照它自己升级。

参数：`--prerelease`、`--version <版本>`、`--core`（只装核心）、`--home`、`--uninstall`（Windows 是 `-Prerelease`、`-Version`、`-Core`、`-Home`、`-Uninstall`）。
`test-install.sh`（加 `--home`）、`test-install.ps1` 照公开的预发布在干净的机器上装、核、卸一遍（`.github/workflows/install-test.yml`），
`linux/test-install-system.sh` 在容器里用这一趟打的包测系统包那条路，别在自己的机器上跑。
桌面版的 dmg、msi 由 `test-desktop/` 下几份在 CI 的 macOS、Windows 机器上真装真卸（`.github/workflows/desktop-install-test.yml`，施工 RL-15）：
msi 先核摘要信息和内嵌的两份语言转换，再以新建的普通用户 `/qn` 装三轮（`TRANSFORMS=:2052` 照默认加 PATH、不套转换加 `ADDTOPATH=0`、`TRANSFORMS=:1041`），dmg 拷进 `~/Applications` 再起一次托盘，同样别在自己的机器上跑。

系统源：`aur/` 下六份 `PKGBUILD.in`：`miyu-core`、`miyu-tui`、`miyu-webui`、`miyu-applet`、`miyu-agent`（终端版，不带文件，
依赖同一版的核心和终端）、`miyu-agent-desktop`（桌面版，核心、网页、托盘一个包，「提供」三个零件、和它们互斥并替换它们）；
`homebrew/` 下三个 formula 模板（`miyu-core`、`miyu-tui`、终端版 `miyu-agent`）和桌面版的 cask 模板 `miyu-agent-desktop`（装 dmg 里的
`Miyu.app`，不链 `bin/miyu`，施工 RL-12）。AUR 只发 `miyu-core`、`miyu-tui`、`miyu-agent`、`miyu-agent-desktop`，网页、托盘那两份只给
Release 里的 pacman 包用。发版那天照这一次发布的 `SHA256SUMS` 填好再推：`cargo xtask packaging v<版本> --sums <SHA256SUMS> --out <目录>`
（`install.toml` 写 `channel = "aur"`）。核心进 `/usr/lib/miyu/`（Homebrew 的 `libexec/`），终端、网页进 `share/miyu/packages/`，
托盘照 `/usr` 摆。`test-aur.sh`、`test-brew.sh` 是实测（`.github/workflows/packaging-test.yml`）。

Linux 的系统包（施工 RL-9，Release 里 deb、rpm、pacman 各 11 个：上面六个包，除了终端版虚包都分 x86_64、aarch64）：
`cargo xtask linux-packages v<版本> --dist <零件目录> --out <目录>` 解开零件，照 `linux/nfpm/<包>.yaml` 用 nfpm 打 deb、rpm，
照 `aur/<包>/PKGBUILD.in`（`channel = "pacman"`）摆好目录，`linux/makepkg.sh` 在 Arch 的容器里用 makepkg 打 pacman 包。
文件名 `<包>-<版本>-linux-<架构>.<格式>`（虚包的架构写 `any`）。包里的版本：deb、rpm 写 `2026.11.0~rc.6`，pacman 写 `2026.11.0rc6`，
都排在正式版前面。终端和桌面必须同一版：零件依赖带版本的核心，桌面版带版本地「提供」它。`linux/test-packages.sh` 在干净的容器里
装一遍（先终端后桌面、先桌面后终端、只装核心、升级、卸载），`linux-packages.yml` 的 test 在 Ubuntu 24.04、Debian 13、
Fedora、openSUSE Tumbleweed、Arch 上跑。

每个安装包的根目录都放仓库根上的 `LICENSE`（AGPL-3.0 全文）和 `THIRD-PARTY-LICENSES.txt`（编进程序的第三方包的许可证原文，`cargo xtask notices` 生成，蓝图 `licenses.md`「第三方许可证清单」）。带了头的，头的那一份也放进去。

## 个人机器

核心默认一直开着；要省的在系统配置里写 `core.idle_exit = <分钟>`（`0` 是不退）。头连不上核心时照旧自己拉起，所以不装服务也能用；装了的开机、登录就起，通讯平台的桥、定时任务不等人打开头。

- **Linux（systemd）**：`systemd/user/miyu.service` 装进 `~/.config/systemd/user/`（安装包装进 `/usr/lib/systemd/user/`），`systemctl --user enable --now miyu`。没人登录也要开着的再 `sudo loginctl enable-linger <账号>`。日志：`journalctl --user -u miyu`，核心自己的运行日志照旧在 `~/.miyu/var/log/`。
- **Linux（没有 systemd 用户会话的桌面）**：`xdg/miyu.desktop` 放进 `~/.config/autostart/`，登录桌面时起。
- **macOS**：`macos/miyu.plist` 改名成 `io.github.miyu-agent.core.plist` 放进 `~/Library/LaunchAgents/`，`launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/io.github.miyu-agent.core.plist`。
- **Windows**：`schtasks /Create /TN Miyu /XML windows\miyu.xml`。

`miyu` 不在文件里写的那个位置的（安装脚本装在 `~/.local/lib/miyu/miyu`、Windows 的 `%LOCALAPPDATA%\Programs\Miyu\miyu.exe`），把路径换成它。或者直接 `miyu service enable`：替你写好、交给服务管理器，路径照这一个 `miyu`，设了 `MIYU_HOME` 的一并写上；`miyu service status` 看、`disable` 卸（见 `internal/blueprint/cli/service.md`）。

已经有一个核心在跑（头先拉起了）时，服务管理器起的这一个说一句 `running`、退出码 0 就走，不会重起它；要服务马上接手的，先让头拉起的那一个退干净（`miyu` 里退出，或者等它停），再重启服务。

## 服务器（样例，给自己有服务器的人用）

用一个专门的系统用户跑，数据根放在 `/var/lib/miyu`，不挂在某个人的家目录下面（那个人的账号停了、搬了，核心跟着没了）。

```sh
sudo useradd --system --home-dir /var/lib/miyu --shell /usr/sbin/nologin miyu
sudo cp systemd/system/miyu.service systemd/system/miyu-web.service /etc/systemd/system/
sudo systemctl enable --now miyu
sudo systemctl enable --now miyu-web
```

网页软件出厂 `idle_seconds = 0`（`[web]` 那一节），不闲置退出，直接当服务跑。别在系统配置里改成非 0：空闲退出的退出码是 0，当服务跑时服务管理器不会再起它。`miyu-web.service` 跑的是网页软件自己的 `miyu-web serve`。样例里写的 `/usr/bin/miyu-web` 没有哪种装法放在那里，装之前把 `ExecStart` 换成它的真实位置：AUR 装的是 `/usr/share/miyu/packages/webui/bin/miyu-web`，安装脚本装的在 `miyu` 旁边（`~/.local/lib/miyu/miyu-web`）。

- systemd 照 `StateDirectory=miyu`、`CacheDirectory=miyu` 建好 `/var/lib/miyu`、`/var/cache/miyu`，都属于 `miyu`。别的初始化系统（`init/` 下）先自己建好这两个目录、`chown miyu:miyu`、数据根 `chmod 0700`。
- **沙盒**：命令的沙盒在 Linux 上用 Landlock，不要用户命名空间。systemd 的加固项（`PrivateUsers=`、`ProtectHome=` 这些）没在这里写，要加的先在自己的机器上试过沙盒还起得来。
- **本机的命令行**：核心只认 `miyu` 这个用户自己连，本机要用命令行的 `sudo -u miyu env MIYU_HOME=/var/lib/miyu miyu …`。
- **网页软件**默认只听 `127.0.0.1`。系统配置里 `web.listen` 改成 `0.0.0.0` 或这台机器的某个地址就开了局域网，别的设备要访问密码；局域网是明文 HTTP。没有浏览器的服务器先用 ssh 的端口转发进去设访问密码。见 [常驻和服务器](../docs/zh/guide/service.md)。
- 日志：`journalctl -u miyu`，核心自己的运行日志在 `/var/lib/miyu/var/log/`。备份、搬家照数据根 `/var/lib/miyu`。
