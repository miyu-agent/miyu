# UP-6　`miyu upgrade` 认发行版里的系统包，加上只看不升的 `--check`

## 为什么

打包施工单 v2（2026-11-30）定了三种体验：Linux 上终端版、桌面版都出 deb、rpm、pacman 包（核心 RL-9），安装脚本也改成装系统包（RL-11），
只要核心的另有一份压缩包。原来的 `miyu upgrade` 只认安装脚本装在家目录的压缩包，系统包装的读到标记 `channel = "deb"` 只会报读不懂；
托盘的「检查更新」（托盘 AP-26）要一个只看不升、能给程序读的口子；终端版压缩包不再带网页（RL-8），`miyu upgrade` 却要求新版里有
`miyu-web`。

项目主人 2026-11-30 定：D-2 `miyu upgrade` 装完不停核心、不停网页服务，提示一句怎么重启；D-9 托盘只在菜单里「检查更新」，不定时检查；
npm 一个都不发，这一步不加 npm 的渠道。

## 怎么改

1. **安装标记**挪进新文件 `upgrade/marker.rs`：`channel` 多认 `deb`、`rpm`、`pacman`；安装脚本的另认 `bundle = "agent" | "core"`，没写的是
   终端版。
2. **找发布**从 `flow.rs` 挪进 `upgrade/found.rs`：安装脚本、系统包、`--check` 共用。顺序和原来一样：公钥、系统先查（不上网），再读订阅、
   跳过没带文件的、下签名验、查清单。
3. **安装脚本那一路**照 `bundle` 挑 `miyu-<版本>-<系统>` 或 `miyu-core-<版本>-<系统>`；新版要有的程序照 `bundle` 定（`swap::wanted`）：
   核心的几个，终端版另要 `miyu-tui`，不再要 `miyu-web`；装着的旧版里的 `miyu-web` 照原来的名单清掉。
4. **系统包**（新文件 `upgrade/system.rs`）：照打包施工单 v2 第三节「Linux 的 deb、rpm、pacman」。
   - 查装了哪几个：`dpkg-query`（状态要是 `installed`）、`rpm -q`、`pacman -Q`，名单六个；别的包「提供」的名字不算。
   - 文件名照施工单 v2 第一节第 2 条：`<包>-<版本>-linux-<架构>.<后缀>`，终端版的虚包 `linux-any`，后缀 `deb`、`rpm`、`pkg.tar.zst`。
   - 下载到系统临时目录下的 `miyu-upgrade-<版本>-<进程号>/`（`0755`），对 SHA-256。
   - 命令一律绝对路径：`apt-get install -y`；rpm 照 `dnf`、`zypper --non-interactive install --allow-unsigned-rpm`、`rpm -U` 的先后；
     `pacman -U --noconfirm`。root 直接跑；有 `pkexec` 的经它（126 取消、127 没授权）；都没有的说整条 `sudo …`、包留着。
   - 包管理器经 `Host` 这一层，测试换替身；真的照绝对路径跑程序，root 照 `rustix::process::geteuid`（`rustix` 加 `process` 特性）。
5. **`--check`**（新文件 `upgrade/check.rs`）：只看不升，不要公钥、不认系统、不下签名和包、不问；`--format json` 印一行
   `{"current","latest","channel","self","command"}`。还没有正式版的当没有新版。
6. **`--reopen`**（新文件 `upgrade/reopen.rs`，帮助页不写）：托盘发起的，做完（成没成）再打开托盘：`miyu` 旁边的 `miyu-applet`，没有
   的照 `PATH` 找。
7. **D-2**：装完的提示改成「正在运行的核心仍然是旧版：运行 'miyu core stop' 重启」；系统包装了网页的连 `miyu web stop` 一起说。新版的头
   下一次连核心会自己换掉旧核心（HO-1）。

## 蓝图

- `cli/upgrade.md`：「是什么」「在哪」「安装标记」；「怎么走」第 1、6、8、10 条；新加「系统包」「只看不升」「托盘发起的」三段；「对外的
  样子」两个例子；「测试」加三行。
- 帮助页 `help/{zh,en}/upgrade.txt`、用户手册 `docs/{zh,en}/guide/cli.md` 的 `miyu upgrade` 一节。

## 不做什么

- msi、dmg、Homebrew cask 的升级：UP-7。
- npm：不发（项目主人 2026-11-30）。
- 不自己 `sudo`，不停核心、不停网页服务。

## 验收

- 门禁全绿；三平台 CI 逐台 success。
- 新测试：`upgrade/marker/tests.rs`（标记的几种写法、`bundle`）；`upgrade/tests/system.rs`（假的包管理器：deb 一起装、只剩配置文件的
  不算、`linux-any`、装完删掉；`pkexec` 的三种退出码；没有 `pkexec` 说整条 `sudo`、包留着；rpm 三种包管理器的先后、pacman；没装的不
  上网、少一个的问之前停、被改过的不装、答不升的不下、已是最新的不装）；`upgrade/tests/check.rs`（JSON 五格、不要公钥不下包不问、
  几种标记、只有预发布、订阅没拿到、给人看的两行）；`swap/tests.rs`（只有核心的不要终端界面、终端版不要网页、旧版的网页清掉）；
  `plan/tests.rs`（只有核心的压缩包名）；`tests/words.rs`（新的几句两种语言都说得出、装完怎么重启）。
- 先证明不修时会红：系统包、`--check` 的测试在改之前编不过（没有这些参数和分路）；`channel = "deb"` 的标记原来报读不懂。

## 风险和没核实的

- 资产名照施工单 v2 第一节第 2 条写的，第一路的 RL-9 实际出的名字要对一遍。
- 真的 `pkexec`、`apt-get`、`dnf`、`zypper`、`pacman` 只在 RL-9 的容器测试里能用 root 真升一次（V → V+1），这一步没有跑；图形界面里的认证框要
  真机看（rc.6 以后）。
- `zypper --allow-unsigned-rpm`、`pacman -Q` 碰到别的包「提供」的名字怎么回，都凭印象（施工单 v2 第七节第 3、4 条），容器里要核实。
