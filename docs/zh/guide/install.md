# 安装、升级、卸载

> <sub>本文档由 Anthropic 的 Claude Fable 5.2 生成。</sub>

这一页是 Miyu 的安装、升级和卸载方法，也说明了安装之后电脑上多了哪些东西。如果想让核心一直运行，或者部署到服务器上，可以看 [常驻和服务器](service.md)。

## 选择版本

Miyu 有两种版本，你可以按自己的用法选择：

| 版本 | 包含的内容 | 适合谁 |
|---|---|---|
| 终端版 | 核心和命令行、终端界面 | 习惯在终端里工作的人，或者在服务器上使用 |
| 桌面版 | 核心和命令行、网页界面、系统托盘；macOS 和 Windows 的桌面版还带终端界面 | 不想打开终端的人：从应用菜单打开 `Miyu`，在浏览器里使用 |

如果你只需要核心（例如在服务器上只运行核心，从其他电脑连接它），也可以只安装核心。

每个系统可以用的安装方式如下：

| 系统 | 终端版 | 只装核心 | 桌面版 |
|---|---|---|---|
| Linux（apt、dnf、zypper、pacman） | 安装脚本，它会安装系统包 | 安装脚本加 `--core` | 下载 `.deb`、`.rpm` 或 `.pkg.tar.zst` |
| 其他 Linux | 安装脚本，装进家目录 | 安装脚本加 `--core` | 没有 |
| Arch Linux（AUR） | `miyu-agent` | `miyu-core` | `miyu-agent-desktop` |
| macOS（Apple 芯片） | 安装脚本，或者 Homebrew 的 `miyu-agent` | 安装脚本加 `--core`，或者 Homebrew 的 `miyu-core` | 下载 `.dmg`，或者 Homebrew 的 cask `miyu-agent-desktop` |
| Windows（x86_64） | 安装脚本 | 安装脚本加 `-Core` | 下载 `.msi` |

所有的文件都在发行版页面 <https://github.com/miyu-agent/miyu/releases> 上。Linux 的 x86_64 和 aarch64 都有发行包；Intel 芯片的 Mac，以及 32 位和 ARM 的 Windows 目前没有发行包。macOS 需要 12 或更新的版本，在更老的 macOS 上运行安装脚本时，脚本会提示 `需要 macOS 12 或更新的版本，…`，不安装任何东西。Linux 的发行包需要 glibc 2.39 或更新的版本，例如 Ubuntu 24.04、Debian 13、Fedora 40 及更新的版本。

一般只装一种就够了。macOS 和 Windows 的桌面版已经带着终端界面，装了桌面版就不用再装终端版。如果两种都装了：

- 在 Linux 上，两者共用一份核心，并且必须是同一个版本。先装哪个都可以，包管理器会把核心换成桌面版带的那一份。
- 在 macOS 和 Windows 上，两者各带一份核心。在终端里运行 `miyu` 时，用的是 `PATH` 里排在前面的那一份；两份版本不同时，新版本的核心会接管旧版本的核心。卸载其中一种不影响另一种。

## 安装终端版

### 使用安装脚本（Linux、macOS）

运行：

```sh
curl -fsSL https://shorin.xyz/miyusetup | sh
```

> 需要系统里有 `curl` 和 `tar`。

`https://shorin.xyz/miyusetup` 是一个短链接，打开后会跳转到仓库里的安装脚本 `packaging/install.sh`。如果你想直接使用原地址，可以把命令里的短链接换成 `https://raw.githubusercontent.com/miyu-agent/miyu/main/packaging/install.sh`，效果相同。

可以在 `sh -s --` 后面加参数：

| 参数 | 作用 |
|---|---|
| `--version <版本>` | 安装指定的版本，例如 `--version 2026.12.0` |
| `--prerelease` | 把预发布版也算进来，安装其中最新的一版 |
| `--core` | 只安装核心，不安装终端界面 |
| `--home` | 不安装系统包，把 Miyu 装进你的家目录，不需要 `sudo` |
| `--uninstall` | 卸载 |

例如只安装 2026.12.0 这一版的核心：

```sh
curl -fsSL https://shorin.xyz/miyusetup | sh -s -- --version 2026.12.0 --core
```

不加 `--version` 和 `--prerelease` 时，脚本安装最新的正式版。如果还没有正式版，脚本会停下并提示 `还没有正式版`，不会安装任何东西，下面给出加了 `--prerelease` 的完整命令，复制运行就能安装预发布版。脚本让你换个参数重新运行时，都会这样给出能直接复制运行的完整命令。

脚本和 `miyu upgrade` 一样，读取 GitHub 发行版页面的订阅 `https://github.com/miyu-agent/miyu/releases.atom` 来挑选版本。这个订阅是普通网页，不受 GitHub 接口匿名访问每小时 60 次的限制，所以几个人共用一个出口的网络也能正常安装。标签带 `-` 的版本（例如 `v2026.11.0-rc.6`）是预发布版，只有加上 `--prerelease` 时才会算进去。如果某一版没有上传安装包，脚本会跳过它，接着看更旧的一版。如果读回来的不是订阅（例如网络门户或者代理把它换成了网页），脚本会提示 `无法读取发行版列表：… 返回的不是 Atom 订阅，检查网络或代理后重试`。加了 `--version` 时，脚本不读取订阅，直接下载那一版。

脚本每做完一步显示一行，最后一行告诉你是否安装成功，例如：

```
Miyu 安装程序

  ✓ 找到最新版本   2026.12.0
  ✓ 下载           终端版（28.2 MB）
  ✓ 核对签名和哈希
  ✓ 安装           系统包 miyu-core、miyu-tui、miyu-agent

✓ Miyu 2026.12.0 安装成功

  开始使用       miyu
  登录时自动启动 miyu service enable
  升级           miyu upgrade
  卸载           curl -fsSL https://shorin.xyz/miyusetup | sh -s -- --uninstall
```

包管理器等命令自己的输出不显示在屏幕上，而是写进一个日志文件。如果某一步失败，脚本会显示 `✗` 和失败的原因，例如 `✗ 安装失败：apt-get 退出码 100`，接着显示日志的最后 10 行和日志文件的位置。需要输入 `sudo` 的密码时，提示照常显示在终端里。在终端里运行时，下载会显示进度条，`✓`、`✗`、`!` 带颜色；如果输出交给了管道或者文件，或者设置了环境变量 `NO_COLOR`，脚本就不显示进度条，也不带颜色。

#### 在 Linux 上安装系统包

如果你的 Linux 上有 `apt-get`、`dnf`、`zypper` 或 `pacman`，并且没有加 `--home`，脚本会用 `sudo` 安装发行版页面上的系统包：

- 终端版是 `miyu-core`、`miyu-tui`、`miyu-agent` 三个包，加了 `--core` 时只安装 `miyu-core`。
- 核心放在 `/usr/lib/miyu/`，`/usr/bin/miyu` 是指向它的链接，终端界面放在 `/usr/share/miyu/packages/tui/`。
- 安装之前，脚本一定会校验签名。如果这台机器没有支持 Ed25519 的 `openssl`（需要 OpenSSL 3），脚本会停下并提示先安装 `openssl`，因为用 `sudo` 安装的东西必须先确认来源。
- 如果已经装了桌面版，脚本只安装 `miyu-tui` 和 `miyu-agent`，核心由桌面版提供；如果桌面版不是这一版，脚本会把它一起换成这一版。
- 如果你以前用这个脚本把 Miyu 装进了家目录，脚本会停下并给出完整的命令：要改装系统包，先运行加了 `--uninstall` 的那一条卸掉家目录的那一份，再重新安装；要继续使用家目录的那一份，运行加了 `--home` 的那一条。

#### 装进家目录

在 macOS、没有这几种包管理器的 Linux 上，或者加了 `--home` 时，脚本把 Miyu 装进你的家目录，不需要管理员权限，也不需要 `sudo`。安装完成后：

- 每个版本放在自己的目录 `~/.local/lib/miyu/releases/<版本>/` 里，压缩包里的整个目录都在这里。`~/.local/lib/miyu/current` 指向正在使用的那个版本。
- `~/.local/lib/miyu/install.toml` 记录了安装方式：`channel = "script"`，以及装的是终端版（`bundle = "agent"`）还是只有核心（`bundle = "core"`）。
- `~/.local/bin/miyu` 是指向 `~/.local/lib/miyu/current/miyu` 的链接。
- 再运行一次脚本安装其他版本时，脚本把新版本放进 `releases/`，再让 `current` 指向它，只保留现在的和上一个版本。如果那个版本已经在 `releases/` 里，脚本不再下载，只切换 `current`。
- 如果以前的版本是直接放在 `~/.local/lib/miyu/` 下的（2026.11.0-rc.5 及更早的安装脚本），脚本会先停掉它、删掉旧文件，再按上面的样子安装。
- 在 Linux 上，脚本还会写入 `~/.local/share/mime/packages/miyu.xml`（如果设置了 `XDG_DATA_HOME`，就写在它下面），让系统能识别 `.miyu` 软件包文件。
- 脚本不会修改 shell 的配置。如果 `~/.local/bin` 不在 `PATH` 里，脚本会在最后用黄色的 `!` 提示 `… 不在 PATH 中，需要在 shell 的配置文件里加一行：`，下一行就是要加的 `export PATH="…/.local/bin:$PATH"`，把它加进 shell 的配置文件即可。如果 `PATH` 里先找到的是别处的 `miyu`，脚本也会这样提示；如果那是 macOS 桌面版的系统托盘装的命令行工具（`/usr/local/bin/miyu` 指向 `Miyu.app` 里的 `miyu`），提示里会告诉你在系统托盘的菜单里选「移除命令行工具…」，之后终端里用的就是刚安装的这一份。

如果要安装的版本已经在使用，脚本会提示 `已安装 …；如果要升级，运行 miyu upgrade`，不做任何修改。

### 使用安装脚本（Windows）

在 PowerShell 里运行（Windows PowerShell 5.1 和 PowerShell 7 都可以）：

```powershell
& ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows)))
```

`https://shorin.xyz/miyusetupforwindows` 同样是一个短链接，会跳转到仓库里的 `packaging/install.ps1`，原地址是 `https://raw.githubusercontent.com/miyu-agent/miyu/main/packaging/install.ps1`。

参数加在命令的最后：`-Version <版本>`、`-Prerelease`、`-Core`、`-Uninstall`，作用和上面的表格相同。`-Home` 也可以写，但在 Windows 上不改变什么，因为脚本总是装进你的用户目录。例如：

```powershell
& ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows))) -Version 2026.12.0
```

安装完成后：

- 每个版本放在 `%LOCALAPPDATA%\Programs\Miyu\releases\<版本>\` 里，`%LOCALAPPDATA%\Programs\Miyu\current` 指向正在使用的那个版本，`install.toml` 在 `%LOCALAPPDATA%\Programs\Miyu\` 下，写着 `channel = "script"` 和 `bundle`。和 Linux、macOS 一样，只保留现在的和上一个版本。
- 脚本会把 `%LOCALAPPDATA%\Programs\Miyu\current` 加进当前用户的 `PATH`，只加一次，只修改你自己的环境变量。之后新开的终端可以直接运行 `miyu`，运行安装脚本的那个窗口也可以立即使用。
- 如果你还装了桌面版的 `.msi`（在 `%LOCALAPPDATA%\Programs\Miyu Desktop\`），脚本不会改动它，只会提示两份各带一份核心。

脚本的输出和 Linux、macOS 上的一样，每做完一步显示一行，「安装」那一行写着装到了 `%LOCALAPPDATA%\Programs\Miyu`。如果控制台显示不了 `✓` 这类符号（Windows PowerShell 5.1 的老控制台，输出编码又不是 UTF-8），脚本会改用 `[OK]`、`[X]`、`[!]`。

### 脚本的校验步骤

安装脚本在安装之前会按顺序做三项检查：

1. 下载这一版的 `SHA256SUMS` 和它的签名 `SHA256SUMS.sig`，用写在脚本里的发版公钥校验签名。
2. 下载压缩包或者系统包，校验 SHA-256。
3. 装进家目录时，解压后运行一次新的 `miyu --version`，确认版本正确；安装系统包时，装完运行一次 `/usr/bin/miyu --version`。

任何一步不通过，脚本都会停下，不安装任何东西。校验签名需要支持 Ed25519 的 `openssl`（OpenSSL 3 及以上；Windows 上用 Git for Windows 自带的即可）。macOS 自带的是 LibreSSL，无法校验；Windows 自带的工具也不支持 Ed25519。安装系统包时无法校验签名，脚本会停下；装进家目录时无法校验签名，脚本只校验 SHA-256，然后继续安装，「核对哈希」那一行显示黄色的 `!` 和原因：

| 情形 | 脚本的提示 |
|---|---|
| `openssl` 不支持 Ed25519（macOS 上使用自带的就是这种情况） | `没有核对签名（这台机器的 openssl 不支持 Ed25519，不是签名有问题），只核对了 SHA-256` |
| Linux、macOS 上没有 `openssl` | `没有核对签名（这台机器没有 openssl），只核对了 SHA-256` |
| Windows 上没有 `openssl` | `没有核对签名（这台机器没有 openssl，Windows 自带的工具不支持 Ed25519，不是签名有问题），只核对了 SHA-256` |

如果想自己校验签名，可以使用提示下一行给出的 `gh attestation verify <文件> -R miyu-agent/miyu`。

### 从 AUR 安装（Arch Linux）

使用你习惯的 AUR 助手（例如 `paru`）运行：

```sh
paru -S miyu-agent
```

AUR 上有这几个包：

| 包 | 内容 | 安装位置 |
|---|---|---|
| `miyu-agent` | 终端版，本身不带文件，依赖同一版本的 `miyu-core` 和 `miyu-tui` | |
| `miyu-core` | 核心和命令行 | `/usr/lib/miyu/`，`/usr/bin/miyu` 是指向它的链接，另外安装 `/usr/share/mime/packages/miyu.xml` |
| `miyu-tui` | 终端界面 | `/usr/share/miyu/packages/tui/` |
| `miyu-agent-desktop` | 桌面版：核心、网页界面和系统托盘在一个包里，需要 `gtk3` 等系统库 | 核心和 `miyu-core` 相同；网页界面在 `/usr/share/miyu/packages/webui/`；系统托盘是 `/usr/bin/miyu-applet`，以及应用菜单项和图标 |

- `miyu-agent-desktop` 提供 `miyu-core`，并且和它互斥。先装了终端版再装桌面版时，pacman 会问你是否删除 `miyu-core`，回答「是」以后终端界面改用桌面版带的核心。
- `miyu-core` 和 0.7 那一代的旧包 `miyu` 互斥，安装时 pacman 会让你确认替换旧包。
- `install.toml` 写在 `/usr/lib/miyu/`，内容是 `channel = "aur"`。

### 使用 Homebrew 安装（macOS）

Miyu 的 tap（Homebrew 的第三方软件源）是 `miyu-agent/tap`，和 LiteMiyu 共用同一个。依次运行：

```sh
brew tap miyu-agent/tap
brew install miyu-agent/tap/miyu-agent
```

| 名字 | 种类 | 内容 |
|---|---|---|
| `miyu-agent` | formula | 终端版，依赖下面两个 formula |
| `miyu-core` | formula | 核心和命令行，放在 formula 的 `libexec/` 里，`miyu` 链接到 Homebrew 的 `bin/`；`install.toml` 的内容是 `channel = "brew"` |
| `miyu-tui` | formula | 终端界面，安装到 Homebrew 前缀下的 `share/miyu/packages/tui/` |
| `miyu-agent-desktop` | cask | 桌面版，见下一节 |

这些包都只能在 Apple 芯片的 Mac 上安装。

## 安装桌面版

桌面版把核心、网页界面和系统托盘装在一起。安装后从应用菜单打开 `Miyu` 就可以使用，不需要打开终端。到发行版页面 <https://github.com/miyu-agent/miyu/releases> 下载：

| 系统 | 文件 |
|---|---|
| Linux | `miyu-agent-desktop-<版本>-linux-<架构>.deb`、`.rpm`、`.pkg.tar.zst`，需要 GTK 3 |
| macOS Apple 芯片 | `miyu-agent-desktop-<版本>-macos-aarch64.dmg`，打开以后把 `Miyu.app` 拖进 `应用程序`；带终端界面 |
| Windows x86_64 | `miyu-agent-desktop-<版本>-windows-x86_64.msi`，安装界面有简体中文、英文、日文三种文字，安装程序会按照 Windows 的显示语言自动选择，其他显示语言使用英文；带终端界面，附带一份 PowerShell 7 |

在 macOS 上也可以用 Homebrew 安装：

```sh
brew tap miyu-agent/tap
brew install --cask miyu-agent/tap/miyu-agent-desktop
```

如果想在终端里使用桌面版带的 `miyu`：

- **macOS**：先把 `Miyu.app` 拖进「应用程序」文件夹，再从系统托盘的菜单里选「安装命令行工具…」，按提示输入电脑的密码，托盘会把 `Miyu.app` 里的 `miyu` 链接到 `/usr/local/bin`。如果 `PATH` 里已经有 Homebrew 装的 `miyu`，托盘只提示你，不会再链接。装好以后，这一项会变成「移除命令行工具…」，点击它并输入密码，就会去掉这个链接。
- **Windows**：`.msi` 只装给当前用户，装在 `%LOCALAPPDATA%\Programs\Miyu Desktop\`，不需要管理员权限。安装时有一个「添加到 PATH」的勾选框，默认是勾上的，装完以后新开的终端可以直接运行 `miyu`。

> 如果你装过 rc.6 以前的 `.msi`（它装在 `Program Files` 里），新的 `.msi` 不会替换它。先在「设置 → 应用」里卸掉旧的那一份，再安装新的。

系统托盘的用法可以看 [系统托盘](heads/applet.md)。

### 第一次打开时放行

桌面版的安装包没有签名，第一次打开时系统会拦一下：

- **Windows**：安装时如果出现「Windows 已保护你的电脑」，点「更多信息」，再点「仍要运行」。
- **macOS**：第一次打开 `Miyu.app` 时，系统会提示无法验证开发者。打开「系统设置 → 隐私与安全性」，在下方找到 `Miyu` 那一条，点「仍要打开」。你也可以在终端里运行：

  ```sh
  xattr -dr com.apple.quarantine /Applications/Miyu.app
  ```

放行一次以后，以后打开就不会再拦。

## 确认安装成功

运行：

```sh
miyu --version
```

如果输出 `miyu 2026.12.0` 这样的一行，说明安装成功。版本号的格式是「年.月.这个月第几版」。

在终端里运行 `miyu` 就会打开终端界面。第一次打开时会进入新手引导，带你配置模型供应商、选择主题和人格，详细的见 [快速上手](quickstart.md)。

## 安装的内容

终端版的压缩包是一个目录，里面包含以下内容：

- 核心的程序：`miyu`（核心和命令行；核心就是 `miyu` 在后台运行时的状态）、`miyu-sandbox`、`miyu-extract`。Linux 和 macOS 上还有 `miyu-watchdog`：如果核心意外退出，它会结束核心启动的命令和扩展；Windows 上用系统自带的作业对象做这件事，所以没有这个程序。在 Windows 上这些程序都带 `.exe` 后缀，例如 `miyu.exe`。
- 终端界面的程序 `miyu-tui`。
- `resources/`：核心的出厂资源，以及终端界面的软件包 `resources/packages/tui/`。
- `LICENSE`、`THIRD-PARTY-LICENSES.txt`、`README.txt`。`README.txt` 说明了自己解压压缩包之后怎么使用：Linux、macOS 上是 `把这个目录加进 PATH，或者在 ~/.local/bin 里放一个指向 miyu 的链接`，Windows 上是 `把这个目录加进 PATH（或者直接写 miyu.exe 的完整路径）`。
- 安装脚本写入的 `install.toml`。

只有核心的压缩包少了终端界面。终端版不带网页界面：如果你想用网页界面，可以运行 `miyu pkg install webui`，或者安装桌面版。

桌面版除了核心，还带着网页界面的程序 `miyu-web`、它的软件包 `packages/webui/`，以及系统托盘 `miyu-applet`；macOS 和 Windows 的桌面版另外带着终端界面 `miyu-tui` 和它的软件包 `packages/tui/`。

终端界面和网页界面是两个软件包，在 `miyu pkg list` 里可以看到它们，编号是 `tui`、`webui`。系统包、AUR 和 Homebrew 把它们安装到系统目录下的 `share/miyu/packages/`，核心会到这些位置查找：

| 系统 | 系统包管理器安装的软件包的查找位置 |
|---|---|
| Linux | `XDG_DATA_DIRS` 里每一个目录下的 `miyu/packages/`，末尾始终兜底接上 `/usr/local/share:/usr/share`。只认和核心装在同一个前缀下的目录（核心在 `/usr/lib/miyu/` 时认 `/usr/share`），用安装脚本装在家目录里的 Miyu 不读这一层。Linuxbrew 安装的软件包不会被自动找到，需要你自己把 Linuxbrew 的 `share` 目录加进 `XDG_DATA_DIRS` |
| macOS | Homebrew 前缀下的 `share/miyu/packages/`，前缀是 `miyu` 所在目录的上一级 |
| Windows | 没有这个位置，只查找安装目录和数据根里的软件包 |

因为每次升级都会整个替换 `resources/`，所以不要在安装目录里放自己的东西。

你的会话、设置和密钥都不在安装目录里，而是在数据根（Miyu 存放你的数据的目录）里：默认是 `~/.miyu`，Windows 上是 `%USERPROFILE%\.miyu`；如果设置了环境变量 `MIYU_HOME`，就是它指向的目录。安装、升级和卸载都不会改动数据根。

## 升级

用安装脚本装进家目录的、发行页里的 deb、rpm、pacman 系统包，以及桌面版的 `.msi` 和 `.dmg`，都可以运行：

```sh
miyu upgrade
```

桌面版也可以在系统托盘的菜单里点 `检查更新…`，有新版时确认升级即可。

可以加的参数：

| 参数 | 作用 |
|---|---|
| `--check` | 只检查有没有新版，不升级 |
| `--format` | `--check` 的输出格式：`text`（默认）或 `json`，JSON 里每一项的意思见 [命令行](cli.md#miyu-upgrade) |
| `--rollback` | 回到上一版，只对安装脚本装进家目录的 Miyu 有效 |
| `--prerelease` | 把预发布版（标签带 `-` 的版本，例如 `-rc.6`）也算进来 |
| `--yes` | 不询问 `升级 Miyu … → …？[Y/n]`，直接升级 |
| `-h`、`--help` | 显示帮助 |

`miyu upgrade` 读取安装标记 `install.toml` 判断 Miyu 是用哪种方式安装的。安装脚本装进家目录的，它在安装目录的顶层（`~/.local/lib/miyu/install.toml`，Windows 上是 `%LOCALAPPDATA%\Programs\Miyu\install.toml`）；系统包装的在 `/usr/lib/miyu/`；`.msi` 装的在 `miyu.exe` 旁边。`.dmg` 和 Homebrew 的 cask 装的 `Miyu.app` 里没有这个文件，`miyu upgrade` 按程序所在的位置判断。

| `channel` | 安装方式 | `miyu upgrade` 的行为 |
|---|---|---|
| `script` | 安装脚本装进家目录 | 自己升级，过程见下文 |
| `deb`、`rpm`、`pacman` | 发行页里的系统包（安装脚本在 Linux 上装的就是它们） | 下载同名系统包的新版，核对以后交给包管理器安装；需要管理员权限时通过 `pkexec` 请求授权，没有 `pkexec` 的系统上输出一条完整的 `sudo` 命令让你自己运行 |
| `msi` | Windows 的桌面版 | 下载新的 `.msi`，核对以后交给 Windows 安装程序，提示 `已开始安装 Miyu …：Windows 安装程序会停下正在运行的 Miyu，装好以后重新打开托盘`。因为 `.msi` 只装给当前用户，所以不会弹出管理员确认 |
| `dmg` | macOS 的桌面版 | 下载新的 `.dmg`，核对以后换掉整个 `Miyu.app`。如果 `Miyu.app` 所在的目录没有写权限，会提示 `无法升级：没有 … 的写权限`，此时需要你自己下载 `.dmg` 安装 |
| `aur` | AUR | 和 `pacman` 一样：下载发行页里同名的 `.pkg.tar.zst`，核对以后交给 `pacman -U`。AUR 上的包装的就是发行页里的这几份文件，所以结果相同，也不需要 AUR 助手；升级以后它记作发行页的系统包（`pacman`）。用 `paru -Syu` 这类 AUR 助手照常升级也可以 |
| `brew` | Homebrew 的 formula | 提示 `当前的 Miyu 由 Homebrew 安装，使用包管理器升级`，下一行是 `brew upgrade` |
| `cask` | Homebrew 的 cask（桌面版） | 提示 `当前的 Miyu 由 Homebrew 安装，使用包管理器升级`，下一行是 `brew upgrade --cask miyu-agent-desktop` |

如果 Miyu 是用安装脚本装进家目录的，`miyu upgrade` 会这样升级：

1. 读取 GitHub 发行版页面的订阅 `https://github.com/miyu-agent/miyu/releases.atom`，选出比当前版本新的最新一版。这个订阅是普通网页，不受 GitHub 接口匿名访问每小时 60 次的限制，所以几个人共用一个出口的网络也不会因此升级失败。标签带 `-` 的版本是预发布版，只有加上 `--prerelease` 时才会算进去。如果某一版没有上传安装包，`miyu upgrade` 会跳过它，接着看更旧的一版，但不会选比当前版本旧的。如果没有可以升级的新版本，会提示 `已是最新版本 …`。
2. 下载这一版的 `SHA256SUMS` 和 `SHA256SUMS.sig`，用编译进程序的发版公钥校验签名，然后询问你是否升级。直接回车或者输入 `y` 表示升级。如果不是在终端里运行、读不到回答，会提示 `已取消：没有收到确认`，此时需要加上 `--yes`。
3. 下载这一版的压缩包，校验 SHA-256，解压后运行一次新的 `miyu --version`。
4. 把新版放进安装目录的 `releases/<版本>/`，核对以后把 `current` 换过去。`releases/` 里只保留当前的和上一个版本，更旧的会删掉；在 Windows 上，正在运行的那一版删不掉，会提示 `提示：旧版目录 … 仍在使用，下次运行 'miyu upgrade' 时删除`。
5. 提示 `已升级 Miyu … → …`，下一行是 `提示：运行 'miyu upgrade --rollback' 可以回到上一版`。

任何一步出错，升级都会停下，已经安装的版本保持不变。如果新版有问题，运行 `miyu upgrade --rollback` 就会把 `current` 换回上一版，并提示 `已回退 Miyu … → …`。

如果程序不在 `releases/` 下的版本目录里（用 2026.11.0-rc.5 及更早的安装脚本安装的），`miyu upgrade` 会提示 `无法升级：这是旧版安装脚本装的（程序不在 releases/ 下的版本目录里）`，并提示 `重新运行一次安装脚本，它会换成新的目录布局`。在 Linux 上，重新运行的安装脚本会提示家目录已经有一份，按提示先加 `--uninstall` 卸掉，再安装系统包；或者加上 `--home`。

升级不会停止正在运行的核心和网页服务，它们仍然是旧版。下次运行 `miyu` 时，新版会发现还在运行的旧版核心，让它停下并启动新版；旧核心上执行到一半的回合会记成「重启了」。如果想马上换成新版，运行：

```sh
miyu core stop
miyu web stop
```

这样下次打开终端界面或网页界面时，启动的就是新版。如果安装了开机启动服务，并且希望服务继续管理核心，再运行 `miyu service enable`：Linux 的 systemd 用户服务和 macOS 会立即启动新版；Linux 的桌面自启动和 Windows 会在下次登录时启动新版。详细的见 [常驻和服务器](service.md#让服务立即接管)。

### 更换安装方式

`channel` 由安装方式决定，不要手动修改 `install.toml`。如果想从一种安装方式换到另一种：

1. 按照下面「卸载」一节卸载现在的 Miyu。
2. 用新的方式安装。

数据根不受影响，更换之后会话和设置都还在。

## 卸载

每种安装方式卸载时都只删除程序，保留数据根。

| 安装方式 | 卸载方法 |
|---|---|
| 安装脚本（Linux、macOS） | `curl -fsSL https://shorin.xyz/miyusetup \| sh -s -- --uninstall` |
| 安装脚本（Windows） | `& ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows))) -Uninstall` |
| AUR | `sudo pacman -Rns miyu-agent miyu-tui miyu-core`；桌面版是 `sudo pacman -Rns miyu-agent-desktop` |
| Homebrew | `brew uninstall miyu-agent miyu-tui miyu-core`；桌面版是 `brew uninstall --cask miyu-agent-desktop` |
| 桌面版 | Linux 用包管理器卸载 `miyu-agent-desktop`，例如 `sudo apt remove miyu-agent-desktop`；Windows 在 `设置 → 应用` 里卸载；macOS 把 `Miyu.app` 拖进废纸篓 |

在 Linux 上，如果终端版是安装脚本安装的系统包，加 `--uninstall` 的脚本会用包管理器卸掉 `miyu-agent`、`miyu-tui`、`miyu-core`，不会动桌面版。

卸载装进家目录的 Miyu 时，脚本会先停掉开机启动的服务（`miyu service disable`）和核心（`miyu core stop`），再删除整个安装目录（包括 `releases/` 里的所有版本）、`~/.local/bin/miyu` 链接和 `.miyu` 文件类型；在 Windows 上还会从你的 `PATH` 里去掉安装目录。如果目录不是安装脚本安装的，卸载脚本不会改动它。脚本会显示数据根保留在哪里（如果不再需要，可以自行删除），最后一行是 `✓ 已卸载 Miyu`。

在 Windows 上，如果还有 Miyu 的程序开着，安装目录就删不掉，此时脚本会报错 `无法删除 …（…）：还有 Miyu 的程序正在运行` 并停下，`PATH` 也不会修改。关掉终端界面、网页界面等 Miyu 的程序，再运行一次脚本下面给出的命令即可。

其他安装方式需要你在卸载之前自己先停掉服务和核心：

```sh
miyu service disable
miyu core stop
```

### 删除数据

如果连数据也不要了，卸载程序之后再删除这几个位置：

| 内容 | Linux | macOS | Windows |
|---|---|---|---|
| 数据根 | `~/.miyu` | `~/.miyu` | `%USERPROFILE%\.miyu` |
| 缓存 | `~/.cache/miyu`（如果设置了 `XDG_CACHE_HOME`，就在它下面） | `~/Library/Caches/Miyu` | `%LOCALAPPDATA%\Miyu\cache` |

如果设置了 `MIYU_HOME`，数据根就是它指向的目录。**数据根里是全部的会话、记忆、设置和保存的密钥，删除之后找不回来**，需要保留的内容先备份。

## 从 0.7 旧版迁移

旧版的数据不会自动迁移过来。由于旧版的数据目录也是 `~/.miyu`，而这一版的核心识别不了它、会无法启动，所以要先把它移到别处。Linux、macOS 上运行：

```bash
mv ~/.miyu ~/.miyu-0.7
```

Windows 上在 PowerShell 里运行：

```powershell
Rename-Item $HOME\.miyu .miyu-0.7
```

迁移用的命令 `miyu migrate` 由迁移软件包提供，需要先安装这个软件包：

```sh
miyu pkg install migrate
```

然后按照 [从 0.7 旧版迁过来](migrate.md) 一步步操作即可。
