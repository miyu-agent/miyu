# UP-7　桌面版在软件里升级：Windows 交给 msiexec，macOS 换掉整个 .app

## 为什么

打包施工单 v2（2026-11-30）定了桌面版 `miyu-agent-desktop` 的 Windows 是 MSI、macOS 是 dmg，由核心的发版打（RL-10）；托盘菜单的「检查更新…」
（托盘 AP-26）点了升级就跑 `miyu upgrade --yes --reopen`。UP-6 以后 `miyu upgrade` 认得安装脚本、系统包，认不得 MSI（托盘 AP-25 在
`miyu.exe` 旁边写了 `channel = "msi"`，读成不认识的标记）和 `.app`（没有标记，只说「不自动升级」）。`tauri-plugin-updater` 不能直接用
（施工单 v2 第三节：要挂在 Tauri 应用上、要另一把 minisign 的钥匙、macOS 只认 `.app.tar.gz`），所以照 `miyu upgrade` 现成的那一套做，
只从 Tauri 的源码里抄两处做法。

## 怎么改

1. **认装法**（`marker.rs`）：`channel` 多认 `msi`；没有标记的，程序在 `<名字>.app/Contents/MacOS/` 里的是桌面版的 `.app`（照位置认，不往签过
   名的包里放文件），Homebrew 的 `Caskroom/miyu-agent-desktop` 在的是 cask（说 `brew upgrade --cask miyu-agent-desktop`），不在的是 dmg。
2. **Windows**（`desktop/windows.rs`，2026-11-30 项目主人定 MSI 只装给当前用户、不要 UAC，托盘 AP-28）：照界面语言挑 `miyu-agent-desktop-<版本>-windows-x86_64-<zh-CN|en-US>.msi`，下载、核对，起
   `%SystemRoot%\System32\msiexec.exe /i <msi> /passive /promptrestart AUTOLAUNCHAPP=True`，不等它，马上退出：MSI 装之前停掉安装目录里的
   进程，`miyu upgrade` 自己也在里面；装完由安装程序打开托盘，`--reopen` 不再开。用 `std::process::Command`，不用 `ShellExecuteW`（工作区
   禁止 `unsafe`）。
3. **macOS**（`desktop/macos.rs`）：在 `.app` 旁边建 `.Miyu-upgrade/`（同一块盘），写不进的不提权；下载 dmg、核对；`hdiutil attach`；核对
   `Info.plist` 的 `CFBundleShortVersionString`（是新版本或者去掉预发布那一段的都认，Tauri 怎么写待核实）和里面的 `miyu --version`；`ditto`
   拷进暂存；`hdiutil detach`；两次改名换掉，第二次没成的挪回来。不用 `renamex_np`（`unsafe`）。
4. **D-2**：不停核心、不停网页服务。施工单 v2 原来写「先 `miyu web stop`、`core.stop {"handover": true}` 再换」，理由是旧核心按路径懒读
   `Contents/Resources/miyu/` 下的资源、`.app` 换了以后会读到新的；项目主人 2026-11-30 定的 D-2 覆盖它，这一步照 D-2 不停，提示怎么重启，
   新版的头下一次连核心时换掉旧核心（HO-1）。这一条的风险写在下面，交项目主人再看。
5. **`--reopen`**（`reopen.rs`）：`.app` 里的照 `open <.app>` 打开托盘。
6. `Host` 多一样 `launch`（起一个程序、不等它），`World` 多一样界面语言。

## 蓝图

- `cli/upgrade.md`：「是什么」「在哪」「安装标记」；新加「桌面版」一段；「只看不升」的 `channel` 多三种；「托盘发起的」；「测试」加一行。
- 帮助页 `help/{zh,en}/upgrade.txt`、用户手册 `docs/{zh,en}/guide/cli.md`。

## 不做什么

- 签名、公证不做（项目主人 2026-11-30）。
- 不提权：`/Applications` 写不进的让人自己下载 dmg。
- 真机上真升一次不在这一步：要 Mac 真机、Windows 虚拟机（真 MSI），等项目主人点头（rc.6 以后）。

## 验收

- 门禁全绿；三平台 CI 逐台 success（macOS、Windows 上只测拼法和暂存）。
- 新测试 `upgrade/tests/desktop.rs`：MSI 照界面语言挑、交给 `%SystemRoot%` 下的 `msiexec`、带 `/passive /promptrestart AUTOLAUNCHAPP=True`、
  不等、程序不动；`msiexec` 的位置照 `SystemRoot`、没有的照 `C:\Windows`；dmg 挂上、核对、`ditto`、卸下、换掉 `.app`、删暂存、说怎么重启；
  `Info.plist` 版本不对、`miyu --version` 不对、挂不上、拷不成的不动 `.app`、挂上的卸下；cask 说 brew 的命令、不上网。`marker/tests.rs`：
  `msi` 的标记、`.app` 的位置、cask 目录。
- 先证明不修时会红：`channel = "msi"` 原来报读不懂；`.app` 里的原来说「不自动升级」。

## 风险和没核实的

- D-2 和 dmg 换 `.app`：旧核心还在跑、按路径读资源，换了以后会读到新版的资源，直到它被换掉（下一次用 `miyu` 时，HO-1）。要不要在换之前
  停核心，交项目主人再定（推荐：只对 dmg 这一种在换之前 `core.stop {"handover": true}`、`miyu web stop`，因为它不像 deb、rpm 那样保留旧文件）。
- MSI 2026-11-30 改成只装给当前用户（托盘 AP-28）：`msiexec /passive` 装它不要 UAC、`AUTOLAUNCHAPP` 打开托盘，要在 Windows 虚拟机上核实。
- Tauri 写进 `Info.plist` 的 `CFBundleShortVersionString` 带不带预发布那一段：两种都认，真包上要看一眼。
- 资产名照施工单 v2 第一节第 2 条，第一路 RL-10 实际出的名字要对一遍。
