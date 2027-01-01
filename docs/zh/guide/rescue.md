# 应急修复

> <sub>本文档由 Anthropic 的 Claude Opus 5.6 生成。</sub>

当 Miyu 坏了（核心无法启动、配置改坏了、界面打不开）的时候，可以用 `miyu rescue` 启动 mi，让 AI 帮你在终端里把 Miyu 修好。这一页介绍 mi 是什么、怎么安装，以及怎么用它修复 Miyu。

## 什么是 mi？

[mi](https://github.com/miyu-agent/mi) 是一个单独的终端 AI Agent，不使用 Miyu 的核心，也不读取 Miyu 的会话和记忆。它自己就能和模型对话、读写文件、运行命令，所以核心坏了的时候仍然可以工作。2026.12.3 以及更早的版本叫 LiteMiyu，命令 `litemiyu` 在新版里仍然可以使用，作用与 `mi` 相同，`miyu rescue` 启动的就是它。

mi 支持这些系统：

| 系统 | 处理器 |
|---|---|
| Linux | `x86_64`、`aarch64`、`loongarch64`、`riscv64` |
| macOS | Apple 芯片 |
| Android（在 Termux 里运行） | 64 位 ARM、`x86_64` |

mi 有三个程序：主程序 `mi`、配置程序 `mi-config` 和管理 MCP 服务的 `mi-mcp`，它们必须放在同一个目录里。如果你自己下载发行包，请保留解压以后的整个目录。

mi 的全部文件都在 `~/.mi-agent` 里，和 Miyu 的数据根（默认是 `~/.miyu`，Windows 上是 `%USERPROFILE%\.miyu`）互不影响：

| 内容 | 位置 |
|---|---|
| 配置 `config.toml`、密钥 `secrets.toml` | `~/.mi-agent/config/` |
| 会话、记忆 | `~/.mi-agent/data/` |
| 输入历史、崩溃的记录 | `~/.mi-agent/state/` |
| 模型的资料 | `~/.mi-agent/cache/` |

如果设置了环境变量 `MI_AGENT_HOME`，就存放在这个变量指定的目录里。

## 安装 mi

mi 需要单独安装。建议在 Miyu 还正常的时候就装好，推荐使用安装脚本：

```sh
curl -fsSL https://shorin.xyz/misetup | sh
```

也可以使用下面的方式安装：

| 方式 | 命令 |
|---|---|
| AUR（Arch Linux） | `paru -S mi-agent-bin` 或者 `yay -S mi-agent-bin` |
| Homebrew | `brew install miyu-agent/tap/mi-agent` |
| npm | `npm install -g mi-agent` |

更新、卸载、系统包和从 LiteMiyu 迁移的方法，可以看 [mi 的安装和迁移](https://github.com/miyu-agent/mi/blob/main/docs/安装和迁移.md)。

`miyu rescue` 会按照以下顺序查找 `litemiyu`：你运行的那个 `miyu` 所在的目录、`miyu` 实际所在的目录（解析链接之后）、`PATH`。`PATH` 里的相对目录不算在内。用上面几种方式安装 mi 时，都会同时装上 `litemiyu` 这个命令。

## 使用 miyu rescue

运行：

```sh
miyu rescue [<参数>…]
```

这条命令不连接核心，也不启动核心，而是做下面这几件事：

1. 根据 Miyu 的系统配置 `~/.miyu/etc/config.toml` 和密钥文件，算出默认模型（`models.chat`）连接哪一家供应商、使用哪个模型、什么接口、什么密钥。
2. 把这四项放进四个环境变量，交给 mi。如果其中某个变量你自己已经设置了，就保留你设置的值。

   | 环境变量 | 内容 |
   |---|---|
   | `LITEMIYU_RESCUE_BASE_URL` | 供应商的地址 |
   | `LITEMIYU_RESCUE_MODEL` | 模型名 |
   | `LITEMIYU_RESCUE_API` | 接口：`openai-chat`、`anthropic`、`openai-responses` |
   | `LITEMIYU_RESCUE_API_KEY` | 密钥；如果默认模型没有密钥，就不设置这个变量 |

3. 运行 `litemiyu --rescue`，把你写的参数原样接在后面传过去。退出码就是 mi 的退出码。

mi 自己的变量名以 `MI_AGENT_RESCUE_` 开头，例如 `MI_AGENT_RESCUE_MODEL`；上面以 `LITEMIYU_RESCUE_` 开头的是以前的名字，仍然有效。如果两个名字都设置了，mi 使用 `MI_AGENT_RESCUE_` 开头的那一个。

Miyu 的数据根在哪里不会传给 mi，所以修复时需要你告诉 AI。

指定模型的参数有三个，写了的参数会覆盖环境变量：`--base-url <地址>`、`--model <名字>`、`--api <种类>`。密钥只能通过环境变量传入。

> 如果用 `--base-url` 换成另一家供应商，请同时设置 `LITEMIYU_RESCUE_API_KEY`。否则从 Miyu 的配置里读到的密钥会发送到你写的新地址。

在下面几种无法填写的情况下，`miyu rescue` 会先输出一行警告，四个变量一个都不填，仍然启动 mi，由 mi 使用它自己的配置：

| 看到的提示 | 原因 |
|---|---|
| `miyu: 警告：无法读取 Miyu 的配置：…，由 litemiyu 自己查找模型` | 配置文件或密钥文件整份都无法解析，或者默认模型无法使用。如果只是某一项写错了，会跳过那一项，其他项仍然读取 |
| `miyu: 警告：对话模型使用扩展驱动 <包>/<驱动名>，litemiyu 不支持，由它自己查找模型` | 默认模型使用的是软件包自带的驱动 |

## 应急模式和平常模式的区别

应急模式是专门为修复问题准备的，和平常模式相比有这些不同：

- 会话、命令的输出和输入历史都只在内存里，不写入磁盘，也不修改 mi 的配置。所以即使磁盘满了、目录只读也能使用，退出以后就消失。需要保留的内容，请在退出之前让 AI 写进一个文件。只有你粘贴的图片会保存在 `~/.mi-agent` 里。
- AI 没有记忆和技能，也没有关于 Miyu 的专门说明，所以要修什么、文件在哪里，需要你在第一句话里说清楚。其他工具都可以使用。
- 输入框上边框的右侧显示 `应急模式`。命令列表里没有 `/sessions`、`/delete`、`/config` 和 `/export`；用 `/model`、`/effort`、`/preset` 切换时，只对当前会话有效。`Ctrl+G` 的外部编辑器无法使用。

mi 没有权限级别，文件和命令都会直接执行，不会询问你，Miyu 的数据根也可以修改。它只拦截几种最危险的命令，例如删除整个家目录，这项检查只能防止失误。

全部区别和指定供应商的方法，可以看 [mi 的应急模式](https://github.com/miyu-agent/mi/blob/main/docs/应急模式.md)。

## 修复示例

下面用一个例子演示完整的修复过程：你手动修改了 `~/.miyu/etc/config.toml` 之后，运行 `miyu` 时报错 `核心无法启动：…`。

1. 运行：

   ```sh
   miyu rescue
   ```

   屏幕会切换到 mi 的全屏界面，输入框上显示 `应急模式`。

2. 把情况告诉 AI，例如：

   ```text
   Miyu 的核心无法启动。它的数据根是 ~/.miyu，系统配置是 ~/.miyu/etc/config.toml，核心日志是 ~/.miyu/var/log/core.log。
   看日志最后几十行找出原因，把配置改好，告诉我改了哪里。
   ```

3. AI 会读取日志、修改文件，最后告诉你改了什么。按照它的说明自己检查一遍。
4. 按 `Ctrl+D`（输入框为空时）或者输入 `/exit` 退出。
5. 运行 `miyu`，确认核心能否正常启动。

如果配置文件整份都无法解析，第 1 步会先输出 `无法读取 Miyu 的配置` 的警告。如果 mi 自己也没有配置模型，它不会进入界面，而是输出缺少的内容后退出（退出码 `5`）：

```text
mi: 没有可用的模型，缺少 --base-url 和 --model
```

此时需要你自己把模型告诉它（把地址和模型名换成你的供应商的，示例里的密钥是假的）：

```sh
LITEMIYU_RESCUE_API_KEY=sk-example miyu rescue --base-url https://api.deepseek.com/v1 --model deepseek-chat
```

没有写 `--api` 时使用 `openai-chat`。没有提供密钥时仍然会进入界面，发送的请求不带密钥；如果供应商需要密钥，它会返回错误。

如果想以后不用手动输入这些，可以趁 Miyu 还正常的时候运行 `mi`，按照它的引导添加供应商并选择模型。环境变量和参数都没有提供模型时，应急模式会使用 mi 自己配置里的模型。

如果 `miyu` 这个程序本身坏了、无法运行，可以直接运行 `mi --rescue`，模型按照上面的方法通过环境变量和参数提供。

## 其他系统

mi 没有 Windows 版，所以在 Windows 上无法使用 `miyu rescue`。找不到 `litemiyu` 时，`miyu rescue` 会输出提示，退出码是 `1`。在 macOS 和 Windows 上输出的是：

```text
miyu: 未找到 litemiyu
提示：目前只支持 Linux
```

在 macOS 上看到这条提示时，说明还没有安装 mi。虽然提示里写着只支持 Linux，但是 mi 支持 Apple 芯片的 Mac，按照 [安装 mi](#安装-mi) 装好以后再运行一次即可。

在 Linux 上，提示会换成安装方法，其中写的是以前的包名 `litemiyu` 和以前的下载地址。请不要按照它安装，使用 [安装 mi](#安装-mi) 里的方式。

在 Windows 上，以及在没有安装 mi 的电脑上，如果核心坏了，需要你自己按照下面的步骤排查：

1. 查看核心日志的最后几十行，找出出错的原因：

   ```bash
   tail -n 50 ~/.miyu/var/log/core.log
   ```

   ```powershell
   Get-Content -Tail 50 $HOME\.miyu\var\log\core.log
   ```

2. 如果是手动修改把配置改坏了，用编辑器打开 `~/.miyu/etc/config.toml`，把改坏的那几行改回去。核心启动时，整份都无法解析的配置会被当作空配置，核心仍然能启动；此时运行 `miyu check`，按照它输出的行号修改即可。
3. 修改完成后，运行 `miyu core stop` 停止正在运行的核心，再运行 `miyu` 打开。

每种报错的含义和处理方法，可以看 [出了问题怎么查](troubleshooting.md#核心无法启动或无法连接)。

## mi 的日常用法

不带 `--rescue` 运行就是平常模式，会话和配置都会保存到磁盘：

```sh
mi            # 开始对话
mi -c         # 打开最近的会话
mi config     # 打开配置程序
mi ask "…"    # 发送一句话并输出回答，不进入全屏界面
```

第一次运行时会先进入引导，带你添加供应商、选择模型。在输入框里输入 `/help` 可以查看全部按键和命令。详细的用法可以看 [mi 的使用文档](https://github.com/miyu-agent/mi/blob/main/docs/README.md)。

## 修复失败时

如果还是修不好，带上 `~/.miyu/var/log/core.log` 的最后几十行，按照 [出了问题怎么查](troubleshooting.md#报告问题) 里的方法报告问题。
