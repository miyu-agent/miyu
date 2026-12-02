# 下一版发版说明的草稿

每一步合进 main 时在下面插一条（新的在最上面），发版那天整理成 Release 的说明。

## 改动

- 修复了 Windows 上 rc.8、rc.9 新建会话失败的问题：只要人格、预设和其他设置跟以前建过的某个会话一样（大多数新会话都是这样），新建时就会提示「内部错误，详见运行日志」，派子代理、导入会话的原始包也会同样失败，会话中途换成别的会话用过的人格或预设也可能换不过去。Linux、macOS 不受影响。（WIN-7）
- 在群聊、陌生人私聊这类关在沙盒里的会话中，如果这一轮是你本人或者白名单成员直接叫 AI 的，这一轮按照会话的权限级别运行：完全放开时运行命令不再进沙盒，也能读取工作区以外的文件（例如 `/sys/devices/system/cpu/possible`）。群友叫的、判官判定要回复的、到时间查看一下的、定时任务开始的轮仍然关在沙盒里；群主和群管理员不算白名单成员。如果这一轮进行中并进了其他群友的话，之后的工具调用也关进沙盒。接入通讯平台的桥在消息的 `as` 里写 `trusted` 标出白名单成员，在 `session.respond` 里写 `direct` 标出直接叫 AI 的消息；桥更新以前，这些会话的行为和原来一样。（SEC-9）
- 刚启动 Miyu 时，终端界面新会话的预设框不会再一直显示「正在加载」。列出预设时不再等模型目录读取完成；每个预设占多少 token 最多估算一秒，没有估算完的先不显示，下次列出预设时再显示。（PR-12）
- 软件包可以在自己的配置页上显示它依赖的软件包的一项设置：在清单里写 `[settings.<名字>] from = "<前缀>.<名字>"`，例如语音助手写 `from = "say.voice"`，它的配置页上就会出现朗读的「默认音色」。两边改的是同一项设置，所以在任何一边修改都会生效，两边显示的值也始终一致。引用写错了的软件包无法安装，会提示 `bad_setting_ref`；依赖的软件包被卸载、或者新版本里没有了这一项时，这一项只是不再显示。（PK-11）
- `miyu pkg search` 在软件源里搜索时，其他语言的名字、说明和来源仓库的名字也能搜到，例如搜 `voice` 能搜到来源仓库是 `miyu-voice` 的 `say`。编号或者当前语言的名字里搜到的排在前面，只在其他语言或者来源仓库里搜到的排在后面。界面不是英文时，`package.list` 和 `package.info` 多给一格英文说明 `summary_en`。（PK-10）
- Miyu 写会话记录、附件和一次性调用的用量时不再等系统把它们真正写到磁盘上，而是交给系统在后台写，重度使用时写磁盘的量少了一大半。Miyu 自己崩溃或者被结束时，写过的内容照样都在；断电、系统崩溃或者死机时，最后几十秒写的内容可能丢失，当时正在进行的那一轮会标成没有完成。改设置、改密钥、信任项目配置这类很少发生的写入，照旧立即写到磁盘上。（IO-1）
- 碰到旧版 Miyu 留下的数据目录时，提示改成先把它移走（例如改名成 `~/.miyu-0.7`）再打开 Miyu，并写明移走以后怎么导入旧数据；不再提示设置 `MIYU_HOME`。（FH-9）
- 正在安装、卸载或升级软件包的时候，网页界面上其他的操作不用再等它完成：可以接着查看别的软件包、发消息。刷新页面或者网络断开时，正在进行的安装也会完成，不会只装一半。（PK-9）
- 出厂不再带「软件工程师」人格（`software-engineer`），软件包 `base-persona-engineer` 也去掉了。新会话和子代理没有选择人格时，照旧不使用人格。已经开着的、用过这个人格的会话照常继续；如果你把 `persona.default` 设成了它，`miyu check` 会提示它已经不存在，新会话按没有设置处理。（PE-9）
- 高危命令不再弹出确认，认出来的毁灭性命令一律直接拒绝：删除根目录、家目录、系统目录，删除、移走整个 Miyu 数据根（`trash` 工具删除也一样），`git push --force`、`git reset --hard`、`git clean -f`、丢弃改动、删除 stash 这几种破坏性的 git 操作，格式化磁盘，直接写入磁盘设备，让容器接管整台电脑。开放权限和只读下都会拒绝。删除工作目录、删除目标要到运行时才能确定的命令、关机重启、下载后直接执行、容器使用宿主的一部分设备不再拦截，和其他命令一样运行。设置页 `隐私与安全` 里的 `受保护的命令` 一组随之去掉；如果你的配置里写过 `permission.confirm.git`、`delete`、`power`、`pipe_to_shell`、`container` 这几个键，Miyu 会提示未知的键，删掉这几行即可。`$'\x2f'` 这类转义写法和 `~用户名` 会先解开再判断。`miyu ask` 里被拒的命令不再印两遍「未执行」。（SEC-8）
- 安装脚本的输出更清楚了：每做完一步显示一行 `✓`，最后一行写明 `✓ Miyu <版本> 安装成功`，并列出开始使用、登录时自动启动、升级和卸载的命令；需要你自己处理的事（例如 `~/.local/bin` 不在 `PATH` 里）用黄色的 `!` 列在下面。包管理器的输出不再刷满屏幕，而是写进日志文件；某一步失败时，脚本显示 `✗` 和原因，再显示日志的最后 10 行和日志的位置。在终端里下载会显示进度条。脚本让你换个参数重新运行时，会给出能直接复制运行的完整命令。Windows 上的安装脚本也是同样的样子，出错时不再显示一大段 PowerShell 的错误信息。（RL-19）
- Windows 的桌面版只有一个安装包 `miyu-agent-desktop-<版本>-windows-x86_64.msi`，不再按语言分三个。安装界面有简体中文、英文、日文三种文字，安装程序会按照 Windows 的显示语言自动选择，其他显示语言使用英文。（RL-18）
- 安装脚本有了短链接：Linux、macOS 用 `curl -fsSL https://shorin.xyz/miyusetup | sh`，Windows 在 PowerShell 里用 `& ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows)))`。短链接跳转到仓库里的 `packaging/install.sh`、`packaging/install.ps1`，原来的地址照样能用。（DOC-34）
- 用安装脚本装在家目录的 Miyu 不再读系统包管理器装在 `/usr/share/miyu/packages/` 的软件包：机器上另有一份旧版的系统包时，旧的终端界面不会盖住新版自带的。`miyu pkg list` 里被盖住的那一份写出它的版本和被谁盖住。（RL-17）
- 用 AUR 安装的，`miyu upgrade` 也能自己升级了：和发行页里的 pacman 包一样，下载新版的 `.pkg.tar.zst`、核对以后通过 `pkexec` 交给 `pacman -U`，不需要 AUR 助手。用 `paru -Syu` 这类 AUR 助手照常升级也可以。（RL-17）
- 安装文档改成按版本选：终端版、桌面版，也可以只装核心；桌面版第一次打开时怎么放行也写在里面。Windows 上装过以前的 `.msi` 的，先在「设置 → 应用」里卸掉旧的，再装新的（新的只装给当前用户，不会替换旧的）。（RL-14）
- 用安装脚本安装的 Miyu 每一个版本放在单独的目录里（`~/.local/lib/miyu/releases/<版本>/`，Windows 是 `%LOCALAPPDATA%\Programs\Miyu\releases\<版本>\`），`current` 指向正在使用的那一版。`miyu upgrade` 把新版放进新目录、核对以后再切换，保留当前和上一版；新加 `miyu upgrade --rollback` 回到上一版。用旧版安装脚本安装的，请重新运行一次安装脚本。（UP-8）
- 桌面版可以在软件里升级：托盘菜单里点「检查更新…」，有新版时确认升级。Windows 上会下载新的 `.msi` 交给 Windows 安装程序，装好以后托盘自动重新打开；macOS 上会下载新的 `.dmg`，核对以后替换 `Miyu.app`。用 Homebrew 的 cask 安装的，`miyu upgrade` 会提示运行 `brew upgrade --cask miyu-agent-desktop`。（UP-7）
- Homebrew：`brew install miyu-agent/tap/miyu-agent` 装终端版；桌面版是 cask，`brew install --cask miyu-agent/tap/miyu-agent-desktop`。`miyu-webui` formula 和 `miyu-applet` cask 不再发。（RL-12）
- `miyu upgrade` 认得发行页里的 deb、rpm、pacman 软件包：会下载同名软件包的新版，核对以后交给包管理器安装，需要时通过 `pkexec` 请求授权（没有 `pkexec` 时输出一条 `sudo` 命令让你运行）。新加 `miyu upgrade --check`（`--format json` 输出一行 JSON），只检查有没有新版、不升级。升级不会停止正在运行的核心和网页服务，命令会提示怎么重启。（UP-6）
- 升级以后，新版的 `miyu` 发现同一个数据根上还在运行旧版的核心，会让它停下并启动新版；旧核心上执行到一半的回合会记成「重启了」。比当前版本新的核心、同一版本的核心不受影响。（HO-1）
- 还没起标题的会话用第一句话当标题时，太长截过的末尾会加「…」，不再像话说了一半。（PV-5）
- 安装脚本装的是终端版。Linux 上认出 apt、dnf、zypper、pacman 的，会用 sudo 安装系统包，安装前一定核对签名，机器上没有 OpenSSL 3 时会停下；不想用 sudo 的加 `--home`，照旧装进家目录。只要核心的加 `--core`（Windows 是 `-Core`）。用 rc.5 的安装脚本装过的，请先 `--uninstall` 再重跑，或者加 `--home`。（RL-11）
- 桌面版在 macOS 上是 `miyu-agent-desktop-<版本>-macos-aarch64.dmg`，在 Windows 上是三种语言的 `miyu-agent-desktop-<版本>-windows-x86_64-<语言>.msi`，和别的文件在同一个 Release 里、同一份 `SHA256SUMS`。macOS、Windows 的桌面版是全家桶，带核心、终端界面、网页界面和托盘；Linux 的桌面版带核心、网页界面和托盘。安装包没有签名，第一次打开要按安装文档放行。（RL-10）
- Linux 另有 deb、rpm、pacman 包：`miyu-agent` 是终端版，`miyu-agent-desktop` 是桌面版（核心、网页界面、托盘）。两个装在同一台机器上时只留一份核心，但要同一版。AUR 上的 `miyu-agent` 改成终端版，桌面版是 `miyu-agent-desktop`；`miyu-agent-git` 不再发。（RL-9）
- 终端版的压缩包只带核心和终端界面，不再带网页界面；要网页界面的，运行 `miyu pkg install webui`，或者装桌面版。只要核心的，Windows 上也有 `miyu-core-<版本>-windows-x86_64.zip` 了。托盘改由核心仓库统一打包，不再单独发版。用 rc.5 的安装脚本装的，`miyu upgrade` 升不到这一版，请重跑一次安装脚本。（RL-8）
