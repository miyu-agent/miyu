# 其他：后台任务、给人看的字、运行状态行的词、链接卡片、画图

> <sub>本文档由 Anthropic 的 Claude Fable 5.2 生成。</sub>

| 方法 | 做什么 |
|---|---|
| [`job.stop`](#jobstop) | 停止一个后台命令或者子代理 |
| [`job.output`](#joboutput) | 读取一条后台命令的输出 |
| [`shell.output`](#shelloutput) | 读取人用 `!` 输入、还在运行的命令到目前为止的输出 |
| [`human.get`](#humanget) | 获取给人看的文字：工具的样子、说法的模板 |
| [`status.words`](#statuswords) | 获取运行状态行轮换的词 |
| [`link.preview`](#linkpreview) | 获取一个链接的卡片 |
| [`mermaid.render`](#mermaidrender) | 把 Mermaid 源码画成 SVG |

**谁能调用**：人和扩展都能调用；扩展调用 `job.output`、`shell.output` 需要能力 `events.read`，调用 `link.preview` 需要能力 `network`。

## `job.stop`

**参数**：`session`（任务是哪个会话派出去的）、`job`（任务编号，例如 `j1`）。

**回应**：`{}`，核心在任务的回报落盘以后才返回。后台命令会整组被杀掉；子代理会停掉它正在进行的这一轮，连同它派出去的任务一起停掉。如果是人停掉的，核心会给 AI 开一轮，让 AI 知道是你停掉的。

**出错**：`unknown_job`（没有这个任务，或者任务已经结束了）；`bad_params`（编号的写法不对）。

## `job.output`

**参数**

| 名字 | 类型 | 说明 |
|---|---|---|
| `session` | 字符串，必写 | 任务是哪个会话派出去的 |
| `job` | 字符串，必写 | 任务编号 |
| `tail` | 1 到 2000，默认 200 | 要读取最后几行 |
| `after` | 非负整数 | 已经拿到了前面多少个字节，只要后面的部分；和 `tail` 只能写一个 |
| `wait` | 布尔，默认 `false` | 带 `after` 时：如果没有新的输出、命令还在运行，就等到有新的输出或者命令结束再应答（在后台应答） |

**回应**

- 不带 `after` 时：`{"lines", "output", "running", "size", "truncated"}`：分别是一共有几行、最后 `tail` 行的内容、命令是否还在运行、读到的字节数、前面是否还有没交出的输出。
- 带 `after` 时：`{"more", "output", "running", "size"}`：下一次把 `size` 作为 `after` 填写；`more` 表示后面还有内容，这一次被上限截住了。

一次最多交出 128 KiB。如果头（连接核心的界面程序，例如终端界面、网页界面）要一直跟着看输出，就先不带 `after` 获取一次，之后带上 `after` 和 `wait` 获取。

核心只在磁盘上保留输出的开头 16 MiB 和最后 8 到 16 MiB。输出超过这个量以后，中间的部分会被丢掉，那里换成一行 `[... <字数> characters omitted ...]`，开头那一段之后的内容也会整段更换。这时带 `after` 跟着读会跳过或重复一部分输出；命令结束以后读到的内容就固定下来了。

```json
{"id":"o1","jsonrpc":"2.0","result":{"lines":2,"output":"building\nhalf\n","running":true,"size":14,"truncated":false}}
```

**出错**：`unknown_job`；`not_a_command`（这个任务是子代理：需要订阅它的子会话来查看）；`bad_params`。

## `shell.output`

人用 `!` 输入的命令（`session.send` 的 `shell: true`）在运行完以前只有这个方法能看到输出：头可以照它一边运行一边刷新显示，不用等 `shell.ran`。

**参数**

| 名字 | 类型 | 说明 |
|---|---|---|
| `session` | 字符串，必写 | 命令在哪个会话里 |
| `message` | 正整数，必写 | 写了 `shell: true` 的那条 `message.user` 事件的序号 |
| `tail` | 1 到 2000，默认 200 | 要读取最后几行 |
| `after` | 非负整数 | 已经拿到了前面多少个字节，只要后面的部分；和 `tail` 只能写一个 |
| `wait` | 布尔，默认 `false` | 带 `after` 时：如果没有新的输出、命令还没运行完，就等到有新的输出或者命令运行完再应答（在后台应答） |

**回应**：和 [`job.output`](#joboutput) 的样子完全相同。不带 `after` 时是 `{"lines", "output", "running", "size", "truncated"}`，带 `after` 时是 `{"more", "output", "running", "size"}`。输出是标准输出和标准错误合在一起的，和 `shell.ran` 的 `text` 来源相同，但是不截断（磁盘上的保留方式和 `job.output` 相同）。一次最多交出 128 KiB。

还在排队、没有开始运行的命令也可以读取：`running` 是 `true`，输出是空的；带 `wait` 时会等到它开始输出或者运行完再应答。命令运行完以后，最后一次读到的是整份输出，`running` 是 `false`。

核心记下这条命令的 `shell.ran` 以后，就删掉这份边运行边写的输出，之后再读取会返回 `unknown_shell`：头这时改为显示 `shell.ran` 的内容。

```json
{"id":"s1","jsonrpc":"2.0","result":{"lines":1,"output":"building\n","running":true,"size":9,"truncated":false}}
```

**出错**：`unknown_shell`（没有这条消息、它不是人用 `!` 输入的命令，或者它已经运行完、记下了 `shell.ran`）；`bad_params`。

## `human.get`

这个方法返回界面画工具、拼提示时用的文字，按语言区分。

**参数**：`language`（不填写时使用这个连接的语言）。

**回应**：`{"language", "said", "tools", "packages"}`，各字段如下：

| 名字 | 说明 |
|---|---|
| `said` | 从说法的编号映射到模板原文（`{name}` 这样的字段由头替换）。装着的扩展在自己包文件夹里写的句子也在里面，编号以 `software/<包的编号>/` 开头（见 [扩展](extensions.md#toolcalltoolcancel) 的「给人看的一句话」） |
| `tools` | 从工具名映射到 `{"name", "icon"?, "subject"?}`：分别是给人看的名字、图标，以及名字后面跟哪个参数的值。`subject` 是一个参数名，或者按先后排列的几个参数名组成的数组，此时显示第一个有值的参数（不空的字符串，或者第一项是不空的字符串的数组） |
| `packages` | 从工具名映射到它所属的软件包 |

核心每次都现读资源，所以开发时改了资源不需要重启。安装、卸载软件包，或者打开、关闭 MCP 服务以后，头会收到 `package.changed`、`mcp.changed`，这时重新获取一次即可。

```json
{"id":"h1","jsonrpc":"2.0","result":{"language":"zh","said":{"core/tool-results/unattended":"需要确认，无人确认"},"tools":{"read":{"icon":"→","name":"读取","subject":"file_path"}}}}
```

**出错**：`bad_params`（`language` 的写法不对）。

## `status.words`

这个方法返回运行状态行（AI 回答时输入框上面那一行）轮换的词，已经按语言合好：开着的词包（软件包清单的 [`[status_words]`](../dev/manifest.md#status_words)，出厂的 `运行状态行的词` 也是一个）的词按先后接起来，最后接人自己加的词（配置 `ui.status_words`）；同一档里重复的只留第一个。头照它画，不需要自己带词库。

**参数**：`language`（不填写时使用这个连接的语言）。只挑这种语言写的词，不退回别的语言；人自己加的词不分语言。

**回应**：`{"language", "dwell_ms", "quiet_ms", "idle_ms", "tiers"}`，各字段如下：

| 名字 | 说明 |
|---|---|
| `dwell_ms` | `[最短, 最长]` 毫秒：一个词至少停多久。头每换上一个词，在这个范围里随机定一次 |
| `quiet_ms` | 毫秒：最后一件事（新的一步、工具结果、开始写回答）之后安静多久，这一阵才算过去，过去了换一个词 |
| `idle_ms` | `[最短, 最长]` 毫秒：一直没有事时，一个词待多久换 |
| `tiers` | 按这一轮跑了多久分的几档，从小到大：每一档是 `{"after", "words"}`，`after` 是这一轮跑了几秒以后用这一档（等人确认、回答的时间不算），`words` 是这一档的词。所有词包都停用、也没有自己加的词时，`words` 是空的，头这时不写词，只画点、用时、重试这些 |

词变了（改了 `ui.status_words`、装卸或者开关了带词的包、换了界面语言）时，订阅了 `config` 流的连接会收到推送 `status.words.changed`，内容和这个方法的回应相同（见 [推送](pushes.md)）。

```json
{"id":"w1","jsonrpc":"2.0","result":{"language":"zh","dwell_ms":[12000,20000],"quiet_ms":2000,"idle_ms":[30000,45000],"tiers":[{"after":0,"words":["思考中","斟酌中"]},{"after":30,"words":["抽丝剥茧"]},{"after":90,"words":["深思熟虑"]}]}}
```

**出错**：`bad_params`（`language` 的写法不对）。

## `link.preview`

只有编译进了联网包（`base-net`）时才有这个方法，没有时返回 `unknown_method`。这个方法在后台应答。

**参数**：`url`。

**回应**：`{"card": {"url", "title", "description", "site", "kind", "image", "icon", "author"?, "duration"?}}`：`kind` 是 `video`、`article`、`page`；`image`、`icon` 是 `{"blob", "media_type"}` 或 `null`（用 `blob.get` 读取）；`duration` 的单位是秒。做不出卡片时返回 `{"card": null, "why"}`，`why` 是 `not_a_url`、`unsupported_scheme`、`no_preview`、`unreachable` 之一，这不算出错。

## `mermaid.render`

只有编译进了 Mermaid 包时才有这个方法，没有时返回 `unknown_method`。

**参数**：`source`：Mermaid 源码。

**回应**：`{"svg", "marks": {"text", "line", "label"}}`：分别是 SVG 的文字，以及 SVG 里文字、线、连线标签底色所用的三种记号色，头把它们换成自己主题的颜色。

**出错**：`mermaid_too_long`（源码超过 64 KiB）；`mermaid_failed`（无法画出，`data.detail` 是原话）。
