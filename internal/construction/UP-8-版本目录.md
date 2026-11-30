# UP-8　安装脚本装的一版一个目录，升级换 current，能回退到上一版

## 为什么

项目主人 2026-11-30 定（rc.6 以前做）：安装脚本装在家目录的照 Codex standalone 的做法，一版一个目录。原来新版逐样对换进同一个目录，
中途出错要一样一样挪回去，Windows 上跑着的 `miyu.exe` 只能改名、不能删；也回不到上一版。安装脚本那一半归核心 RL-11，两边照同一份布局。

## 布局

- Linux、macOS：`~/.local/lib/miyu/releases/<版本>/`（压缩包第一层整份，自带 `resources/`），`~/.local/lib/miyu/current` 是相对链接，
  `~/.local/bin/miyu` → `~/.local/lib/miyu/current/miyu`。
- Windows：`%LOCALAPPDATA%\Programs\Miyu\releases\<版本>\`，`current` 是目录联接，`PATH` 写 `…\Miyu\current`。
- `install.toml` 在顶层；留两份（现在、上一版）。

## 怎么改

1. `miyu-store/src/releases.rs`：`top_of`（程序在 `<顶层>/releases/<版本>/` 里的交回顶层）、`stable`（换成 `<顶层>/current/<程序名>`）。
   交给包的程序的 `MIYU_PROGRAM` 用 `stable`：开着的网页软件升级以后拉起的是新的。
2. 安装标记：程序旁边没有的，在版本目录里的看顶层（`flow.rs` 的 `marked`）。
3. `upgrade/script.rs`、`upgrade/releases.rs`：新版在 `releases/.miyu-upgrade/` 解开、查、跑 `--version`，挪成 `releases/<版本>/`，再换 `current`
   （Unix 临时链接再改名；Windows 先 `remove_dir` 只拆联接、再 `cmd /C mklink /J`），换不过去的删掉新放的、`current` 不动；只留新版和换之前
   的那一版，跑着的不删，删不掉的下次删。原来逐样对换的那一套（`swap::swap`、`tidy`、两张名单）撤了，`swap.rs` 只剩解开、查缺什么。
   程序不在版本目录里的（rc.5 平铺的）说请重跑安装脚本（发版前不做旧兼容）。
4. `--rollback`：只给安装脚本装的；`current` 指回比现在旧的最新一版，没有的说清楚。
5. `miyu service enable` 写进服务文件的是 `stable` 的入口，不是解开链接以后的版本目录。
6. 资源照旧按程序真实位置找（每一版自带 `resources/`），不用改。托盘找 `miyu` 照 `PATH`、`~/.local/bin/miyu`，不受影响。

## 蓝图

- `cli/upgrade.md`：「在哪」、新加「安装脚本的目录」、「安装标记」、「怎么走」第 7～10 条、新加「回退」、「测试」。
- `cli/service.md`：跑的是哪一个 `miyu`、「守着它的」。
- 帮助页、用户手册 `docs/{zh,en}/guide/cli.md` 的 `miyu upgrade` 一节（命令行的帮助页只有中英两种，没有日文）。

## 不做什么

- 安装脚本、`--uninstall`、旧布局的清理：核心 RL-11。
- 平铺的旧布局不迁移。
- 回退不上网、不删版本目录。

## 验收

- 门禁全绿；三平台 CI 逐台 success（Windows 上 `current` 是真的联接）。
- 新测试：`upgrade/releases/tests.rs`（换、读 `current`；盖得过上次留下的、盖不了跑着的；只留两版和跑着的；回退挑哪一版；收拾暂存）；
  `upgrade/tests.rs`（解进 `releases/1.0.0/`、换 `current`、删更旧的、标记和顶层别的不动；回退、再回退没有更早的）；`tests/refused.rs`
  （`current` 换不过去的什么都不动；平铺的不升不退；别的渠道不退；没有写权限）；`miyu-store/src/releases/tests.rs`；`service/tests.rs`
  （服务文件写 `current/miyu`）；`tests/words.rs`。
- 先证明不修时会红：服务那一条换回真实位置就红；升级那一条照原来的逐样对换就红（这一步整个换了换法，原来的测试删了）。

## 风险和没核实的

- Windows 上 `mklink /J` 起 `cmd`、删联接只删重解析点：CI 的 Windows 上跑真的；正在跑的那一版在 `releases/` 里删不掉，留到下次。
- 开着的网页软件（`MIYU_RESOURCES` 指着旧版的资源）要重启才用新的资源（D-2 已经提示 `miyu web stop`）；它照 `MIYU_PROGRAM` 拉起核心用的是 `current`。
