# 下一版发版说明的草稿

每一步合进 main 时在下面插一条（新的在最上面），发版那天整理成 Release 的说明。

## 改动

- `miyu upgrade` 认得发行页里的 deb、rpm、pacman 软件包：会下载同名软件包的新版，核对以后交给包管理器安装，需要时通过 `pkexec` 请求授权（没有 `pkexec` 时输出一条 `sudo` 命令让你运行）。新加 `miyu upgrade --check`（`--format json` 输出一行 JSON），只检查有没有新版、不升级。升级不会停止正在运行的核心和网页服务，命令会提示怎么重启。（UP-6）
- 终端版的压缩包只带核心和终端界面，不再带网页界面；要网页界面的，运行 `miyu pkg install webui`，或者装桌面版。只要核心的，Windows 上也有 `miyu-core-<版本>-windows-x86_64.zip` 了。托盘改由核心仓库统一打包，不再单独发版。用 rc.5 的安装脚本装的，`miyu upgrade` 升不到这一版，请重跑一次安装脚本。（RL-8）
