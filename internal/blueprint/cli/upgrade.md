## `miyu upgrade`

### 是什么

升级 Miyu 本身（施工 RL-4，设计 `12-进程形态与分发.md` 第五节 R10「谁装的谁升级」、`59-发版.md` 第三节第 2 条、第四节）：安装脚本
装的，自己下载、核对、替换；发行版里的 deb、rpm、pacman 包装的，下载同名的新版、核对，经 `pkexec` 交给包管理器（施工 UP-6）；
桌面版的 MSI、dmg 装的，下载新的安装包交给 `msiexec`、换掉整个 `.app`（施工 UP-7）；AUR、Homebrew（含 cask）装的，说用哪条包管理器的
命令；手工解开压缩包的，只说去哪下。`--check` 只看不升（施工 UP-6，托盘的「检查更新」用）。
不连核心，数据根一个字节都不碰；装完不停核心、不停网页服务（2026-11-30 项目主人定 D-2），说怎么重启。

### 在哪

| 代码 | 管什么 |
|---|---|
| `crates/miyu/src/main.rs` | 子命令 `upgrade`；换上帮助页 |
| `crates/miyu-cli/src/upgrade.rs` | 参数（`--prerelease`、`--yes`、`--check`、`--format`，藏起来的 `--reopen`）、入口、要说的那一句（`Said`）和退出码；真跑时的程序位置、网络、包管理器、问一句、跑新版的 `--version` |
| `crates/miyu-cli/src/upgrade/marker.rs`（施工 UP-6） | 安装标记：`channel`、`bundle` 怎么读，哪种能自己升、要人敲哪条命令 |
| `crates/miyu-cli/src/upgrade/plan.rs` | 只算不做：版本号怎么比、订阅里的标签哪几个能算、压缩包和里面那一层叫什么、校验和清单里它那一行 |
| `crates/miyu-cli/src/upgrade/found.rs`（施工 UP-6 从 `flow.rs` 挪出） | 找要升到的发布：读订阅、跳过没带文件的、下签名验、查清单；下载一个文件对 SHA-256 |
| `crates/miyu-cli/src/upgrade/system.rs`（施工 UP-6） | 发行版里的系统包：查装了哪几个、文件名、下载到别人也能读的临时目录、拼包管理器的命令、提权 |
| `crates/miyu-cli/src/upgrade/desktop.rs`、`desktop/windows.rs`、`desktop/macos.rs`（施工 UP-7） | 桌面版：挑文件、问、下载核对；Windows 拼 `msiexec` 的命令、交出去不等；macOS 挂 dmg、核对、拷进同一块盘的暂存、两次改名换 `.app` |
| `crates/miyu-cli/src/upgrade/check.rs`（施工 UP-6） | `--check`：只看不升，给人看的字和一行 JSON |
| `crates/miyu-cli/src/upgrade/reopen.rs`（施工 UP-6） | `--reopen`：托盘发起的，做完再打开托盘 |
| `crates/miyu-cli/src/upgrade/feed.rs` | 发行版订阅（`releases.atom`）里每个 entry 的标签（施工 UP-4），不加 XML 依赖 |
| `crates/miyu-cli/src/upgrade/flow.rs` | 怎么走（下面「怎么走」），照标记分路；经 `World` 拿网络、程序位置、公钥、包管理器，测试换替身 |
| `crates/miyu-cli/src/upgrade/net.rs` | 下载：`miyu-http` 的一次 GET，照环境变量走代理；连不上、别的状态码分开 |
| `crates/miyu-cli/src/upgrade/swap.rs` | 解开 tar.gz、zip，查新版缺什么 |
| `crates/miyu-cli/src/upgrade/script.rs`、`releases.rs`（施工 UP-8） | 安装脚本装的：新版放进 `releases/<版本>/`、换 `current`、只留两版、`--rollback` |
| `crates/miyu-store/src/releases.rs`（施工 UP-8） | 版本目录的布局：程序在哪一版里（`top_of`）、稳定的入口（`stable`，服务文件、`MIYU_PROGRAM` 用） |
| `crates/miyu-cli/src/language/upgrade.rs` | 给人看的字，中英文 |
| `crates/miyu-cli/src/help/{zh,en}/upgrade.txt` | 帮助页 |
| `crates/miyu-source/src/sign.rs` 的 `RELEASE`、`release()` | 编进来的发版公钥（和软件源的 `OFFICIAL` 分开）；`miyu_source::sums::check` 查校验和清单的写法（施工 RL-2） |

### 安装脚本的目录（施工 UP-8，2026-11-30 项目主人定，照 Codex standalone）

安装脚本装在家目录的（核心 RL-11 照同一个布局装）：

- Linux、macOS：`~/.local/lib/miyu/releases/<版本>/` 是一整份压缩包（第一层整份，自带 `resources/`）；`~/.local/lib/miyu/current` 是
  指向 `releases/<版本>` 的相对链接；命令入口 `~/.local/bin/miyu` 链到 `~/.local/lib/miyu/current/miyu`。
- Windows：`%LOCALAPPDATA%\Programs\Miyu\releases\<版本>\`，`current` 是目录联接；`PATH` 写 `…\Miyu\current`。
- `install.toml` 在顶层（`~/.local/lib/miyu/install.toml`），不进 `releases/`。
- 留两份：现在这一版和上一版。

程序的真实位置（解开链接）在 `releases/<版本>/` 里，资源照它旁边找（每一版自带一份，`resources.md`）。写进服务文件的、交给包的程序的
`MIYU_PROGRAM` 用稳定的入口 `<顶层>/current/<程序名>`（`miyu_store::releases::stable`，`cli/service.md`），升级、回退只换 `current`，它们跟着走。

### 安装标记

`install.toml` 写谁装的，放在程序真实位置（解开链接）的旁边；程序在安装脚本的 `releases/<版本>/` 里的，放在顶层（往上两级，施工 UP-8）：

```toml
channel = "script"   # script：安装脚本；deb、rpm、pacman：发行版里的系统包；msi：桌面版的 MSI；aur：AUR 的包；brew：Homebrew 的配方
bundle = "agent"     # 只对 script 有意义：agent 是终端版（核心加终端），core 是只有核心；没写的是 agent
```

安装脚本（施工 RL-3）写 `script`，另写 `bundle`（施工 UP-6）；发行版里的 deb、rpm、pacman 包在 `/usr/lib/miyu/install.toml` 写
`deb`、`rpm`、`pacman`（打包施工单 v2 第一节第 3 条，模板里的 `@CHANNEL@` 由核心的 xtask 填）；AUR、Homebrew 的 `miyu-core` 包
（施工 RL-5，设计 60）写 `aur`、`brew`；桌面版的 MSI 在 `miyu.exe` 旁边写 `msi`（托盘 AP-25）。没有这个文件的：程序在
`<名字>.app/Contents/MacOS/` 里的是桌面版的 `.app`（不往签过名的包里放文件，照位置认，施工 UP-7），`/opt/homebrew/Caskroom/miyu-agent-desktop`
或 `/usr/local/Caskroom/miyu-agent-desktop` 在的当 Homebrew 的 cask（`--check` 的 `channel` 写 `cask`，说用
`brew upgrade --cask miyu-agent-desktop`），不在的当 dmg 拖进去的（`dmg`）；别的（手工解开的压缩包）当没标记。`#` 起的是注释，别的键不看；`channel`、`bundle`
写的不认识、不是带引号的字的，报读不懂。

### 怎么走

1. **认谁装的**：读标记。没有的说「不自动升级」、提示下载地址 `https://github.com/miyu-agent/miyu/releases/latest`，退出码 0；
   `brew` 说用 `brew upgrade`（升整套，不猜装了哪几个包），退出码 0；读不懂的报错。`deb`、`rpm`、`pacman`
   走下面「系统包」，`aur` 照 `pacman` 走（施工 RL-17：AUR 的 PKGBUILD 装的就是发行页那几份零件，换成发行页的 pacman 包结果一样，不要 paru、yay，升完标记写 `pacman`）；`script` 往下走。带 `--check` 的不管哪一种都走下面「只看不升」。
2. **收拾上次的**：删掉安装目录里上次留下的 `.miyu-old-<版本>/`、`.miyu-upgrade/`（Windows 上跑着的程序删不掉，留到这一次）。
3. **公钥**：编进来的发版公钥表（`sign::RELEASE`，施工 RL-4补 填上主人的第一把 `ca6918041857843c`）是空的时候，报「这一版没有内置
   发版公钥」，不升级、不跳过签名。系统不在发的四种里的
   报没有这种系统的发行包，提示发行包有哪四种、别的系统到下载地址拿源码自己编译（施工 WN-1）。这两样都在上网之前。
4. **读发行版订阅**（施工 UP-4，主人 2026-11-28 定）：`https://github.com/miyu-agent/miyu/releases.atom`。它是普通网页，不算 GitHub API
   匿名每小时 60 次的额度（原来问的 `/repos/…/releases` 是 API，同一个出口后面人多就用完）。只认每个 entry 里 `releases/tag/<标签>`
   的链接（正文是转义过的网页，里面的链接不算），标签要是 `v<版本>`，读回来最多 8 MB。草稿不在订阅里；订阅没有「预发布」的标记，
   照标签认：带 `-` 的（`-rc.N`）是预发布，只在 `--prerelease` 时算。回的不是 Atom 订阅（空的、网页、不是 UTF-8、读到一半的）
   说「无法读取发行版列表：<地址> 返回的不是 Atom 订阅」、提示检查网络或代理，退出码 1。一个能算的标签都没有时：不带 `--prerelease`、
   订阅里有预发布的说「还没有正式版」、提示加 `--prerelease`（施工 RL-4补2），连预发布都没有的（包括一个 entry 都没有的）说「未找到
   可用的发行版」，都是退出码 1。从新到旧一个一个看：不比现在这一版（`miyu --version` 的那一个）新的就停，说「已是最新版本」，退出码 0：
   只升不降；比现在新的先下它的 `SHA256SUMS`（地址按标签拼，见第 6 条），回 404 的（作废的、没传包的，比如作废的 rc.3）跳过、接着往旧的
   找，比现在新的都跳过了也说「已是最新版本」。连不上、别的状态码（`github.com` 自己偶尔也回 429）照原样说「GitHub 返回 HTTP <状态码>」，
   退出码 1；`SHA256SUMS` 回 404 以外的错不跳过，停下说。
5. **问一句**「升级 Miyu <旧> → <新>？[Y/n]」，`--yes` 不问（施工 UP-4 起问在第 6 条的清单、签名核对以后，问的是一个真能升的版本；压缩包在问以后才下）；答不升的「已取消」，标准输入关着的报没有收到确认、提示加 `--yes`，
   都是退出码 1。
6. **核对**：文件地址按标签拼：`https://github.com/miyu-agent/miyu/releases/download/<标签>/<文件名>`，要有 `SHA256SUMS`（第 4 条已经
   下了）、`SHA256SUMS.sig`、`miyu-<版本>-<系统>.tar.gz`（Windows `.zip`，同 `cargo xtask dist`；标记写 `bundle = "core"` 的是
   `miyu-core-<版本>-<系统>.tar.gz`，施工 UP-6），后两个回 404 的报发行版里缺少它。
   签名照发版公钥验（签法同软件源的索引，`sign::verify`），清单照 `sums::check` 查写法，里面要有这个压缩包那一行。哪一样不对都停。
   安全靠的是编进程序里的发版公钥，不靠版本列表从哪来。
7. **暂存**：程序不在 `releases/<版本>/` 里的（rc.5 的安装脚本平铺在安装目录下）说「这是旧版安装脚本装的」、提示重跑一次安装脚本，
   退出码 1，在上网之前（施工 UP-8，发版前不做旧兼容）。先删上次留下的 `releases/.miyu-upgrade/`，再在 `releases/` 里建它（和装着的
   同一块盘，挪成版本目录只是改名）。没有写权限的说清楚、提示不提权，退出码 1：不 `sudo`、不提权。
8. **下载、查新版**：下载压缩包，SHA-256 要和清单一致；解开（不许写到目录外面），`miyu-<版本>-<系统>/`（只有核心的是
   `miyu-core-<版本>-<系统>/`）里要有核心的三个程序（Unix 上四个，多一个看门的 `miyu-watchdog`，施工 LW-28）、终端版另要 `miyu-tui`，
   和 `resources/`；终端版不再带网页（核心 RL-8），不要求 `miyu-web`（施工 UP-6）。跑新的 `miyu --version` 要报 `miyu <新版本>`。
9. **换**（施工 UP-8）：解开的那一层挪成 `releases/<新版本>/`（已经有这一版的先删掉，它正是跑着的这一份的报错、不动）；再把 `current`
   换过去：Unix 上在顶层建一个临时的相对链接 `.current-next`，改名盖过 `current`；Windows 上先只拆联接本身（不进里面删），再用
   `cmd /C mklink /J` 建。换不过去的删掉新放的版本目录，`current` 不动，报错、退出码 1。换好以后只留新版和换之前 `current` 指的那一版，
   更旧的版本目录删掉（跑着的这一份所在的不删；删不掉的，Windows 上被占着的，说一句，下一次升级时再删）。
10. **说**：「已升级 Miyu <旧> → <新>」，提示已经在跑的核心还是旧版、`miyu core stop` 重启以后下次打开就是新版，提示能
    `miyu upgrade --rollback` 回到上一版。装完不停核心（2026-11-30 项目主人定 D-2）；新版的头下一次连核心时会认出旧核心、换掉它
    （施工 HO-1，`core.md`「停下」第 10 条）。

停下的地方（第 1 到 8 步）都删掉暂存，装着的那一份不动。

**回退**（`--rollback`，施工 UP-8）：只给安装脚本装的，别的报「只有用安装脚本安装的 Miyu 能用 '--rollback'」，退出码 1；程序不在
版本目录里的同第 7 条。`current` 指回 `releases/` 里比现在旧的版本里最新的那一个（认不出版本号的目录不算），说「已回退 Miyu <旧> → <新>」
和怎么重启核心；没有更旧的说「没有比当前版本更早的版本」，退出码 1。不上网、不删版本目录。回退以后旧版的头不会换掉在跑的新核心
（HO-1 只做新换旧），要 `miyu core stop`。

**系统包**（`deb`、`rpm`、`pacman`，施工 UP-6，打包施工单 v2 第三节）：

1. 查装了哪几个：名单是 `miyu-core`、`miyu-tui`、`miyu-webui`、`miyu-applet`、`miyu-agent`、`miyu-agent-desktop`。deb 照
   `/usr/bin/dpkg-query -W -f='${Package}\t${db:Status-Status}\n' <名单>`，状态是 `installed` 的才算；rpm 照
   `/usr/bin/rpm -q --qf '%{NAME}\n' <名单>`，只认正好是包名的那一行；pacman 照 `/usr/bin/pacman -Q <名单>`，认每行第一个词。别的包
   「提供」的名字不算。一个都没有的报「标记写的是系统软件包，但没有找到已安装的 Miyu 软件包」，退出码 1，不上网。
2. 同上第 3、4、6 条找到要升到的发布、核对签名和清单（公钥、系统、订阅、签名）。
3. 文件名（打包施工单 v2 第一节第 2 条）：`<包>-<版本>-linux-<架构>.<后缀>`，版本照原样（`2026.11.0-rc.6`），架构是 `x86_64`、
   `aarch64`，终端版的虚包 `miyu-agent` 是 `linux-any`；后缀 `deb`、`rpm`、`pkg.tar.zst`。清单里少了哪一个，问之前报缺少它。
4. 问一句（同第 5 条）。
5. 下载每一个、对 SHA-256，放进系统临时目录下的 `miyu-upgrade-<版本>-<进程号>/`，目录 `0755`（apt 照 `_apt` 用户读本地的包）。
6. 装，命令一律绝对路径：deb `/usr/bin/apt-get install -y <文件…>`；rpm 有 `/usr/bin/dnf` 的 `dnf install -y`，有 `/usr/bin/zypper` 的
   `zypper --non-interactive install --allow-unsigned-rpm`，都没有的 `/usr/bin/rpm -U`；pacman `/usr/bin/pacman -U --noconfirm`。
   已经是 root 的直接跑；有 `/usr/bin/pkexec` 的经它跑（图形界面里弹认证框，终端里它自己注册文字的认证代理）；都没有的不自己
   `sudo`，报「没有 pkexec」，提示整条 `sudo …`，下载的包留着，退出码 1。
7. 包管理器的退出码：0 是装好了；`pkexec` 的 126 是人取消了（「已取消：没有授权」），127 是没授权或者出错（「授权失败」）；别的报
   安装失败和退出码。装完（成没成）删掉下载的包。
8. 说「已升级 Miyu <旧> → <新>（<包…>）」，提示怎么重启：装了网页的（`miyu-webui`、`miyu-agent-desktop`）说 `miyu core stop` 和
   `miyu web stop`，别的只说 `miyu core stop`。不停核心、不停网页服务（D-2）。

**桌面版**（施工 UP-7，打包施工单 v2 第三节）：同上第 3、4、6 条找到要升到的发布、核对，清单里要有这个安装包那一行，问一句（同第 5 条）。

- **MSI**（`msi`）：下 `miyu-agent-desktop-<版本>-windows-x86_64.msi`（只有一个，三种语言的安装界面做成内嵌的语言转换，`msiexec` 照用户的界面语言自动挑，施工 RL-18，2026-12-01 项目主人定），
  下载到系统临时目录下的 `miyu-upgrade-<版本>/`、对 SHA-256，起 `%SystemRoot%\System32\msiexec.exe /i <msi> /passive /promptrestart
  AUTOLAUNCHAPP=True`（没有 `SystemRoot` 的照 `C:\Windows`），不等它，说「已开始安装 Miyu <新>」，退出码 0，马上退出：MSI 装之前停掉安装目录里的
  进程，`miyu upgrade` 自己也在里面；装完由安装程序打开托盘，`--reopen` 不再开。MSI 只装给当前用户（托盘 AP-28，2026-11-30 项目主人定），升级不要 UAC。
- **dmg**（`dmg`）：`.app` 所在的目录（一般是 `/Applications`）里建暂存 `.Miyu-upgrade/`（上次留下的先删），写不进的报没有写权限、不提权。
  下载 `miyu-agent-desktop-<版本>-macos-aarch64.dmg` 到系统临时目录、对 SHA-256；`/usr/bin/hdiutil attach -nobrowse -readonly -mountpoint
  <临时目录> <dmg>`；核对里面 `Miyu.app/Contents/Info.plist` 的 `CFBundleShortVersionString`（`/usr/bin/plutil -extract … raw`，是新版本或者
  去掉预发布那一段的都认）和 `Contents/MacOS/miyu --version`；`/usr/bin/ditto` 拷进暂存；`hdiutil detach`；两次改名：装着的 `.app` 挪成
  `.Miyu-upgrade/old.app`，新的挪过去，第二次没成的把旧的挪回来；删掉暂存。说「已升级 Miyu <旧> → <新>（<.app>）」和怎么重启（核心和网页
  服务，D-2：不停它们）。哪一步不对都停，装着的不动。
- **cask**（`cask`）：说用 `brew upgrade --cask miyu-agent-desktop`，退出码 0，不上网。

**只看不升**（`--check`，施工 UP-6）：读标记（读不懂的照样报错）、读订阅，照第 4 条找比现在新、带了 `SHA256SUMS` 的最新一版；
不要公钥、不认系统、不下签名和包、不问。订阅里一个能算的发布都没有（还没有正式版、一个都没有）的当没有新版。给人看的说「有新版本
Miyu <新>（当前 <旧>）」加怎么升（能自己升的「运行 'miyu upgrade' 升级」，包管理器的照它的命令，没标记的给下载地址），没有的说
「已是最新版本 <版本>」；`--format json` 印一行 `{"current","latest","channel","self","command"}`：`latest` 是比现在新的最新一版、
没有的是 `null`，`channel` 是标记写的、没标记的是 `null`，`self` 是 `miyu upgrade` 能不能自己升（`script`、系统包能），`command` 是
要人敲的命令（能自己升的是 `miyu upgrade`，cask 的是 `brew upgrade --cask miyu-agent-desktop`，没标记的是 `null`；施工 UP-7 起
`channel` 多 `msi`、`dmg`、`cask`）。退出码 0；订阅没拿到的照第 4 条报错、退出码 1。

**托盘发起的**（`--reopen`，施工 UP-6，托盘 AP-26，帮助页不写）：托盘退出以后起 `miyu upgrade --yes --reopen`。做完（成没成都算）
再打开托盘：`miyu` 在 `.app` 里的照 `/usr/bin/open <.app>` 打开（施工 UP-7）；MSI 交给安装程序的不开（它装完自己开）；别的先找 `miyu` 真实位置旁边的 `miyu-applet`，没有的照名字在 `PATH` 里找（Linux 的系统包装在 `/usr/bin`）；标准输入输出接空、
不等它，打不开的在标准错误上说一句。

### 对外的样子

```text
$ miyu upgrade
升级 Miyu 2026.11.0 → 2026.11.1？[Y/n]
正在下载 miyu-2026.11.1-linux-x86_64.tar.gz
正在核对新版
正在替换
已升级 Miyu 2026.11.0 → 2026.11.1
提示：正在运行的核心仍然是旧版：运行 'miyu core stop' 重启，下次打开就是新版
```

```text
$ miyu upgrade
升级 Miyu 2026.11.0 → 2026.11.1？[Y/n]
正在下载 miyu-agent-desktop-2026.11.1-linux-x86_64.deb
正在安装
已升级 Miyu 2026.11.0 → 2026.11.1（miyu-agent-desktop）
提示：正在运行的核心和网页服务仍然是旧版：运行 'miyu core stop' 和 'miyu web stop' 重启，下次打开就是新版
```

```text
$ miyu upgrade --check --format json
{"channel":"deb","command":"miyu upgrade","current":"2026.11.0","latest":"2026.11.1","self":true}
```

```text
$ miyu upgrade
这份 Miyu 由 Homebrew 安装，用包管理器升级
  brew upgrade
```

成了（升好了、装好了、已是最新、看过了、包管理器的、没标记的）印在标准输出上，退出码 0；别的照报错写（`miyu: <事>`、`提示：<怎么办>`），印在
标准错误上，退出码 1。

### 测试

| 测试 | 守着什么 |
|---|---|
| `upgrade/marker/tests.rs`（施工 UP-6） | 标记的几种写法和写错，`bundle` 没写的是终端版、写错的报；系统包三种能自己升、命令是 `miyu upgrade`，包管理器的只说命令 |
| `upgrade/tests/system.rs`（施工 UP-6） | 假的包管理器：deb 装着的几个一起交给 `apt-get`、只剩配置文件的不算、终端版虚包是 `linux-any`、装完删掉下载的；不是 root 经 `pkexec`，126、127、别的退出码分开说；没有 `pkexec` 的说整条 `sudo`、包留着；rpm 照 `dnf`、`zypper`、`rpm -U` 的先后，pacman 照 `pacman -U`；一个都没装的不上网、发布里少一个的问之前停、包被改过的不装、答不升的不下、已是最新的不装 |
| `upgrade/tests/desktop.rs`、`upgrade/marker/tests.rs`（施工 UP-7） | `.app` 里的照位置认、有 cask 目录的是 cask；MSI 只有一个、交给 `%SystemRoot%` 下的 `msiexec` 带 `/passive /promptrestart AUTOLAUNCHAPP=True`、不等、程序不动；dmg 挂上、核对、`ditto`、卸下、换掉 `.app`、删暂存；版本不对、挂不上、拷不成的不动 `.app`、挂上的卸下；cask 说 brew 的命令、不上网 |
| `upgrade/tests/check.rs`（施工 UP-6） | `--check` 的 JSON 五格；不要公钥、不下签名和包、不问；已是最新、AUR、没标记、只有预发布的几种；订阅没拿到报错；给人看的两行 |
| `upgrade/plan/tests.rs` | 版本号读法、照 semver 比（预发布排在正式版前、`rc.10` 在 `rc.9` 后）；标签带 `-` 的是预发布，`--prerelease` 才算，新的在前；压缩包名同 `dist`（只有核心的那一份另起名，施工 UP-6）；清单照文件名找那一行 |
| `upgrade/feed/tests.rs` | 照真的订阅认标签，正文里转义过的链接、订阅头上的链接不算；空的订阅没有标签；空的、网页、读到一半的、不是 UTF-8 的不是订阅 |
| `upgrade/swap/tests.rs` | tar.gz、zip 都解成一层目录，解不开的报错；新版缺的程序（终端版不要网页、只有核心的不要终端界面）、`resources/` |
| `upgrade/releases/tests.rs`、`upgrade/tests.rs`、`upgrade/tests/refused.rs`、`miyu-store/src/releases/tests.rs`（施工 UP-8） | `current` 换得过去、读得回来（Windows 上是真的联接）；版本目录盖得过上次留下的、盖不了跑着的；只留两版和跑着的；回退挑比现在旧的最新一版；升级解进 `releases/1.0.0/`、换 `current`、删更旧的、标记和顶层别的不动；回退、再回退没有更早的；`current` 换不过去的什么都不动；平铺的旧布局不升、不回退；别的渠道不回退；版本目录里的稳定入口是 `current/miyu`，别的照原样 |
| `upgrade/tests.rs`、`upgrade/tests/refused.rs`、`upgrade/tests/words.rs` | 假网络、真钥匙、真压缩包走一趟：升好；包管理器、没标记的不上网；标记写错、没有公钥、没有这种系统在上网之前停；连不上、状态码（含 429）、不是 Atom 订阅；已是最新、不降级、预发布要 `--prerelease`；挑最新的正式版、加 `--prerelease` 挑 rc、没带文件的跳到下一个、跳到不比现在新的就停、`SHA256SUMS` 别的错不跳（`tests/feed.rs`）；文件地址按标签拼、不碰 API；答不升、没得答、`--yes` 不问；没有签名文件、没有压缩包、别的钥匙签的、清单被改过、压缩包被改过、清单里没有这一行、清单写坏；新版缺东西、报的版本不对；没有写权限；对换中途出错。每一种停下的都查装着的没动、暂存删了。两种语言每一句都说得出 |
