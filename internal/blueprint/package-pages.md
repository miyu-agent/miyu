## 软件包页和软件后台

状态：「清单多的几格」「`package.list` 每一项多的几格」「程序不在就当没装」「开关」「`config.schema` 里包的配置项」施工 F-6 上做了，「`package.file`」「`package.methods`、`package.call`、`method.call`」施工 F-6 中做了（2026-10-10）；「网页软件怎么给后台页」「框和网页之间怎么说」「终端」是网页、终端的会话照着做的图纸。2026-10-10 主会话起草，网页、终端、接入QQ 三个会话同一天对过（改了五处：开关的格叫 `enabled`；界面包的配置项不看程序在不在；通道只交一次；响应头照 `web-ui.md`；`context` 多 `colors`）。设计 `30-插件框架.md` 第十三节：第 1 到 7 条项目主人定，这一页是第 8 条的技术形状。照它施工 F-6 上、F-6 中；网页软件给后台页的文件、框和网页之间的通道由网页的会话做，`miyu web --package` 也是它的。

### 是什么

头的「软件包」页列装了的软件，点进去是核心照清单生成的信息页；带自己页面（后台页）的软件，网页软件给它一个占满窗口的独立页面，把软件自己的页面放在隔离的框里显示（2026-10-15 项目主人定：页面本身不嵌在设置里，从设置的「软件后台」、信息页点进去，设计 `30-插件框架.md` 第十三节第 5 条）。这一页写清单多的几格、协议多的几样、网页软件怎么给页面、框和网页之间怎么说话。

### 清单多的几格

```toml
[package]
icon = "message-circle"   # 可以不写：Lucide 的图标名，没有 logo 时的退路
logo = "art/logo.png"     # 可以不写：包自带的图标，一张 PNG 或 WebP（施工 F-18 上）；有它的头用图

[page]                    # 软件后台页，可以不写；只有扩展（process）、内置包（builtin）能写
dir = "page"              # 包目录 packages/<编号>/ 下的子目录，入口是里面的 index.html
# server = true           # 或者：后台页由程序自己起的网页服务给（施工 BP-1），和 dir 只写一样，只有扩展能写

[tray]                    # 托盘菜单里的一行，可以不写；要先有 [page]（施工 TR-2）
name = { en = "Open IM connections", zh = "打开通讯平台接入界面" }
```

1. `icon`：小写字母开头，只有小写字母、数字、`-`，最多 64 个。核心只查写法，不查 Lucide 里有没有；头认不出的照没写画。不合写法的 `bad_icon`。
1. `logo`（施工 F-18 上，2026-10-28 项目主人「放一张图就行，超了大小就压缩」）：包目录里一张 PNG 或 WebP 的相对路径（写法同 `[page] dir`，扩展名是 `.png`、`.webp`），不合写法的 `bad_logo`。头照先后：有 logo 用图，没有的用 `icon`，都没有的用默认。一张就够，不分尺寸。
   - 上限：不超过 256 KiB，宽高都不超过 512 像素（`miyu_config::package::LOGO_MAX_BYTES`、`LOGO_MAX_SIDE`），不求正方形（头照自己的框裁）。
   - 谁压：`miyu pkg pack` 打包时查，超了的在打进包的那一份上缩（PNG 照 PNG、WebP 编无损 WebP，透明照留），源文件不动，印一句（`cli/pkg.md`）；不在、不是 PNG / WebP、缩不下去的打包失败。
   - 核心只查、不解码不缩（看开头的字节认格式、只看文件头量宽高，同人格的头像，`packages/logo.rs`）：不在（照真实路径，出了包目录的也算不在）、不是 PNG / WebP、超了上限的当没有图标，包照装，`miyu check` 报警告 `logo_missing`、`logo_not_image`、`logo_too_big`。本地开发目录同一个上限。
   - 图用 `package.logo` 读（下面「`package.logo`」）；软件源里的包的图标随索引走（施工 F-18 下，下面「软件源里的图标」）。
2. `[page] dir`：相对包目录的路径，写法同 `pages_dir` 的规矩（不能是绝对路径，不带 `..`、`\`、`:`），不合的 `bad_page_dir`。别的种类写了 `wrong_kind`。目录里没有 `index.html` 的不报错，`package.list` 不带 `page`，`miyu check` 报一条警告 `page_missing`。
   - `[page] server = true`（施工 BP-1，2026-11-09 项目主人定：不装网页也能看软件后台）：后台页是程序自己起的网页服务（im 的页面服务就是），和 `dir` 只写一样。程序登记的 `status` 方法回应里写 `web`：服务实际听的端口，还没听上的不写（im 和网页 10-19 定的写法，这里写成规矩）。两样都写、`server` 不是 `true`、不是扩展（内置包没有程序）写的 `bad_page_source`，报在 `server` 那一行。`package.file` 回 `no_page`：没有目录可读。
3. 包目录照 `miyu_store::packages::Found::files_dir` 算：出厂的是资源目录的 `packages/<编号>/`，装上的是数据根的 `opt/<编号>/`（装包时清单旁边的同名目录一起拷，F-5 上）。
4. `[tray] name`（施工 TR-2，托盘 `miyu-applet` 的蓝图 `app.md` 第 4 条「软件包挂的入口」，2026-11-03 项目主人定）：托盘菜单里挂一行，写法同 `[package] name`，点了用浏览器打开这个包自己的后台页（`miyu web --package <编号>`）。一个包至多一行，只能是「打开它的后台页」：不写目标，也就没法指到命令、网址、别的包。没写 `[page]` 的、写了 `name` 以外的格的 `bad_tray`；别的种类写了 `wrong_kind`。

### `package.list` 每一项多的几格

| 格 | 有的时候 | 是什么 |
|---|---|---|
| `icon` | 清单写了 | 照原样 |
| `logo` | 清单写了、合规矩 | 图标的版本：内容的 SHA-256 前 16 位十六进制，头照它换缓存；图用 `package.logo` 读（施工 F-18 上） |
| `page` | 有后台页 | `true`：清单写了 `[page]`，`index.html` 在；写 `server = true` 的写了就算（施工 BP-1） |
| `page_server` | 后台页由程序自己的服务给 | `true`（施工 BP-1）：头照下面「不靠网页打开软件后台」第 2 条跳过去，不放进框里 |
| `tray` | 有后台页、清单写了 `[tray]` | `{"name"}`：托盘菜单里那一行的字，照连接的语言挑（施工 TR-2）。托盘只列开着的（`enabled` 不是 `false`） |
| `status` | 读成了的 | `running`、`starting`、`dormant`、`stopped`、`off`、`ready`、`program_missing` 之一，见下 |
| `enabled` | 有开关的 | 开关现在是开是关，见「开关」 |

### `package.logo`（施工 F-18 上）

`package.logo {"package"}`：读一个装着的包自带的图标，回应 `{"package", "logo", "media_type", "data"}`：`logo` 是版本（同列表那一格），`media_type` 是 `image/png` 或 `image/webp`，`data` 是 base64；清单没写、不合规矩的三格都是 `null`。照装着的找，没装的 `unknown_package`。扩展照能力表能调。不复用 `package.file`：它只读后台页目录里的，没有后台页的包回 `no_page`。形状同 `persona.avatar`。

写了 `from`（施工 F-18 下，同 `package.install` 的 `from`：`official` 或配置里起的源名）的读那个软件源索引里的，装没装都行，见下一节。不认识的源 `unknown_source`，索引里没有的编号 `unknown_package`，哪一处都没下成的 `download_failed`。

### 软件源里的图标（施工 F-18 下）

1. 收录（`miyu-index build`）从包文件里取出清单写的图标：在包目录里、开头是 PNG / WebP、不超过 256 KiB 的才收，写进输出目录的 `logos/<SHA-256>.png`（或 `.webp`），和 `index.json` 一起发；索引那一条多 `logo: {"path", "sha256", "size"}`（`path` 相对软件源的地址）、`icon`（清单的 Lucide 名）。不合的这一条不带 `logo`、记一笔，包照收。没变的包文件照上一份索引沿用、不再下载时（施工 DL-4，`packages.md` 第 13 条），图标照输出目录里上一份的那一份读（Actions 取上一份时一起取），哈希、大小对不上的这个仓库照旧下载。
2. `package.search` 每一行多 `icon`、`logo`（图标的版本，同 `package.list` 那一格）：索引里有的才写。搜索不带图，头要图照 `source` 那一格调 `package.logo {"package", "from"}`。
3. 核心读：照那个源的地址先后（官方的先镜像）下 `<地址><path>`，大小、哈希都对上才收，先写临时文件、对上了才改名；存在那个源自己的目录 `logos/` 下，下一次哈希对得上的不再下，存下一张以后目录里索引已经不提的删掉。
4. 别人的软件源写的索引不全信：`path` 不是正好 `logos/<sha256>.png`、`.webp` 的（出了 `logos/`、带 `..`、带查询串），`size` 超过 256 KiB 的当没有图标，搜索不带、读回 `null`、不去下。下来的再照装着的包那一套认（PNG / WebP、每边不超过 512），不合的同样当没有。

`status`：

1. `program_missing`：要程序的包（扩展、界面、小程序），程序不在包文件夹的 `bin/`、也不在 `miyu` 旁边（找法同 `packages.md`「转交」，施工 F-8 上再补）。
2. `off`：关着。扩展、带了服务的 `bundle` 的开关关着；出厂的包卸掉了（`removed: true`）。
3. `running`、`starting`、`dormant`、`stopped`：扩展照 `extension.status` 的 `state`，`waiting` 算 `starting`。停下的原因照旧在 `extension.status`；人用 `extension.stop` 停了进程的（施工 EX-9）也是 `stopped`，`enabled` 照旧是 `true`，和停用的 `off` 分得开。`bundle` 照它带的 MCP 服务合起来算（施工 X-3 上）：有停下的 `stopped`，全在休眠的 `dormant`，至少一个在跑而其余在跑或休眠的 `running`，别的 `starting`；每个服务的状态、停下的原因随 X-4 给头。
4. `ready`：别的。内置包装着，小程序、界面的程序在；只带技能、脚本的 `bundle`（施工 X-13 上，没有开关，技能、脚本照预设开关）。

头照它写「运行中」「启动中」「休眠中」「已停止」「已停用」「已启用」「程序未安装」。

### 程序不在就当没装

`status` 是 `program_missing` 的扩展、小程序（核心拉起的那两种）：

1. 它的配置项不进 `config.schema`、参考文件，和没装一样；写在配置文件里的不报不认识（同没装的包，`config.md`）。
2. `package.enable`、`extension.enable` 拒绝，`program_missing`。
3. 它带的功能不进预设（`preset.get` 照「写了没装」列，`installed: false`）。内置包没有程序，不会是这一种。
4. 程序放回去以后：核心下一次重读清单时照新的算。装卸以后、核心起来时都重读；人手放回程序的要重启核心，或者再开一次开关（`package.enable` 先重查一遍程序在不在）。
5. 界面包（`ui`）的程序不在，`status` 照样写 `program_missing`，配置项照旧在：界面不是核心拉起的，它的配置项就是给那个界面自己读写的，连得上核心的界面自己就是程序在的证明（终端的会话 2026-10-10 提：开发时界面的程序不在 `miyu` 旁边，引导写 `tui.icons` 会被拒）。

### 开关

列表上的开关，头只管开、关，怎么做由核心照种类定：

| 种类 | `enabled` | `package.enable` | `package.disable` | `package.restart`（施工 X-4） |
|---|---|---|---|---|
| 扩展 | 开关开着 | 同 `extension.enable`（要批的能力照它的 `approve`、`needs_approval`） | 同 `extension.disable` | 同 `extension.restart`，再重启它带的 MCP 服务 |
| 出厂的内置包（不是必需的） | 没有卸掉 | 同 `package.install {package}`：装回来 | 同 `package.remove {package}`：卸掉（在数据根记一笔） | `not_restartable` |
| 带了 MCP 服务的 `bundle`（施工 X-3 上） | 开关开着（没写的关着） | 起它带的 MCP 服务 | 停下服务，它们的工具出目录 | 重启它带的服务 |
| 界面、小程序、吉祥物包、主题包，只带技能、脚本、内容的 `bundle`（施工 UX-1 补：人人有开关） | 照 `extensions.json` 的 `on`，没写的开着 | 记成开着 | 记成关着：它带来的都不在（`packages.md`「关掉某个包」） | `not_restartable` |

1. 参数 `{package}`，`package.enable` 另可带 `approve`（同 `extension.enable`）。回应同 `package.list` 的一项。`package.restart` 关着的 `package_off`。
   - 停用和停进程是两回事（施工 EX-9，项目主人 2026-12-03 定）：这张表的开关是停用，关着的包带来的一切都不在；开着的扩展只想停一下进程、包照样开着的，用 `extension.stop`、`extension.start`（`extensions.md`「怎么走」第 10 条）。`package.enable` 开一个开着却被停了进程的扩展，照样拉起它。
2. 没有的包 `unknown_package`；程序不在的 `program_missing`（施工 BS-1 上中起没有必需的包）。
3. 信息页的「卸载」照旧是 `package.remove`：出厂的包卸掉和关掉是一回事，头只给一处（列表的开关）；装上的包卸掉是删文件，只在信息页给。

### `config.schema` 里包的配置项

1. 包的配置项（清单的 `[settings]`、核心替内置包声明的）多一格 `package`：包的编号。页一律是 `packages`，组是包的编号，组名照包的名字。头照 `package` 把它们画在那个软件的信息页上。
2. `connections` 页去掉：F-4 起平台接入的配置项放进 `connections`，现在和别的包一样。
3. 页和组只由核心定，清单写不了；键是 `<包的编号>.<名字>`，撞不到核心的、别的包的。
4. 核心自己的页：`general`、`models`、`advanced`（`permissions` 施工 F-4 再补并进 `general`）。

### `package.file`

读一个包的后台页里的一份文件。网页软件给框里的页面时用，只给出示本机令牌、登录令牌的连接（扩展调回 `local_only`）。

| 参数 | 类型 | 说明 |
|---|---|---|
| `package` | 字符串，必写 | 包的编号 |
| `path` | 字符串，必写 | 后台页目录里的相对路径，`/` 隔开；空的是 `index.html` |
| `offset` | 非负整数，可以不写 | 从第几个字节读起，不写是 0 |

包带了网页部分的（`[web] dir`，施工 WB-2，`packages.md`「网页部分」）：`path` 照包目录写、在网页目录下的先认，给那一份普通文件，出了网页目录的 `not_found`；后台页里和网页目录同名开头的路径被它盖住。

回应 `{"data": <base64>, "size", "eof"}`：一次最多 512 KiB（同 `fs.read`），`size` 是整份多大，`eof` 读到头了没有。媒体类型不给：网页软件照扩展名查它自己给页面用的那张表（`web.json` 的 `types`），核心不另放一份（施工 F-6 中定）。

1. 路径：`/` 隔开的一段段，有空段、`.`、`..`、`\`、`:`、控制字符的 `bad_params`（以 `/` 开头的就有空段）；换成真实的位置以后跑出后台页目录的（链接指出去的）、不是普通文件的、没有的 `not_found`。
2. 没有这个包、没装的 `unknown_package`；没有后台页的 `no_page`。

### `package.methods`、`package.call`、`method.call`

后台页调它自己的程序：程序先登记方法，头经核心转过去。

1. **登记**：扩展连上以后发 `package.methods {"methods": [{"name", "timeout_ms"?}]}`。
   - `name`：小写字母开头，小写字母、数字、`_`、`.`、`-`，1 到 64 个；同一次里不重复；`timeout_ms` 同工具的，1000 到 600000，不写是 30000。
   - 换掉这一份上一次登记的；不用另批能力：只有人的头在这个软件自己的页上调得到。
   - 不缓存：连接断了、扩展停了就没有了，调到的回 `program_not_running`。
   - 不是核心拉起的扩展的连接调它，`not_an_extension`。名字写法不对、重复、时限不在范围里的 `bad_params`，什么都不换。回应 `{"methods": 个数}`。
2. **调**：头发 `package.call {"package", "method", "params"?}`：出示本机令牌、登录令牌的连接（人：各个头、宿主页、命令行、人在终端起的程序）调得到哪个包登记的全部。扩展（核心拉起的那条连接）照包编号只调得到自己（施工 BUS-5，设计 67 B5）：`package` 写了别的包的回 `own_package_only`（`data.package`），先于找包，那个包在不在都是这一句；调自己要声明 `packages.call`、人批过（没声明的 `needs_approval`），只调得到自己清单 `[export] methods` 里的（别的 `not_exported`，`data.method` 是哪一个）。调别的软件走总线（「软件之间互相调」）。
   - 没有这个包 `unknown_package`；它的程序没连着、还没登记方法 `program_not_running`；没登记这个方法 `unregistered`，`data.method` 是哪一个。
   - 核心发反向请求 `{"jsonrpc":"2.0","id":"core-<n>","method":"method.call","params":{"method","params","from"?,"language"?}}` 给扩展，等它回，回什么交回什么（`result` 原样）。扩展调的（调自己的、经 `bus.call` 调别的包的）带 `from`：调的那个包的编号，核心照连接填、调的一方写不了；人调的不带（施工 X-18）。`language`（施工 ML-1，网页 W-1208 要的）：调的那个连接这一刻的界面语言，照斜杠命令 `command.call` 的写法（`hello::Shaken::now`：`ui.language` 是 `auto` 的照那个连接握手报的 `locale`）；头经 `package.call`、`bus.call` 的是头的，包经 `bus.call` 的是那个包连接的。核心自己经总线调的（施工 SD-1 兜底放语音，`bus::call_by_core`）不带。
   - 扩展回了错：`method_failed`，`data.message` 是它说的那一句，`data.code` 是它的错误码（没有的不写）。扩展回的那一行超过 1 MiB 的核心没读（`protocol.md`「一行最长」，施工 YC-5补）：也是 `method_failed`，`data.code` 是 `line_too_long`，当场回、不等时限。到了 `timeout_ms` 没回：`method_timeout`，核心不再等，扩展晚回的扔掉。等着时连接断了：`program_not_running`。
   - 在后台答：这个连接后面的请求不等它（同 `link.preview`，`methods::answered_later`）。
3. 扩展这边：收到 `method.call` 照自己的方法表办；不认识的回 JSON-RPC 的 `-32601`（核心交回 `method_failed`）。
4. **推给页面**（施工 IM-1 中下二，im 设计 07 第 4.6 节第 3 样，形状 2026-10-27 主会话定）：扩展的状态变了，不让页面轮询，推过去。
   - 扩展发 `package.emit {"event", "data"?}`：推给订了这个包的连接；`event` 写法同方法名，`data` 写成 JSON 最多 256 KiB，不对的 `bad_params`；不是扩展的连接 `not_an_extension`。回 `{}`，没人订着也是。
   - 页面（经网页转、或者 im 网页直连）发 `subscribe {"stream": "package", "package"}`：回 `{}`，不补以前的；没装的包 `unknown_package`；一个连接一个包一个，同一个包再订换新的；人能订，扩展订不了（`local_only`）。
   - 推 `package.event {"package", "event", "data"}`。广播一条是「包、换行、那一行」（`backstage/events.rs`），订阅的转发任务只挑自己订的包的（`subscriptions/listed.rs` 的 `Listed::PackageEvents`）。掉了队推 `resync {"stream": "package", "package"}`，这个订阅停下，页面重新订、重新拉一遍。
   - 不存盘：没订着的收不到。

**软件之间互相调**（施工 X-18，设计 `34-表情包.md` 第五节第 3 条；施工 BUS-1 到 BUS-5 改成只走总线，设计 `67-总线.md`）：

1. **给出来**：被调的包在清单 `[export]` 里声明总线上的名字（`provides`、`plugs`），名字底下的方法照 `<名字>.<方法>` 写进 `methods`：`provides = ["pics"]`、`methods = ["pics.add", "pics.search"]`（只有扩展包能写；`methods` 里的每一个都要在声明的某个名字底下，写错 `bad_export`，`packages.md`），照旧经 `package.methods` 登记；没写进 `[export]` 的只有人的连接调得到。
2. **调**：调的扩展声明 `packages.call`、人批过，发 `bus.call {"name", "method", "params"?, "package"?}`（`protocol.md`）：照名字，不写对方的包编号；核心找到提供的那一家，照上面第 2 条转过去，多带 `from`。被调的照 `from` 认是谁（例如表情包记下「接入QQ 放进来的」）。扩展发 `package.call` 写别的包的编号的 `own_package_only`（施工 BUS-5：留着这条路，作者照旧会把对方的包名写死，总线就白做了）。
3. **不做的**：不限调用频率、不记账；被调的一方自己挡（看 `from`）。

### 网页软件怎么给后台页（网页的会话做，`web-ui.md` 跟着写）

1. `POST /page`：`Authorization: Bearer <登录令牌>`，正文 `{"package"}`。网页软件照这个令牌连核心，`package.list` 查它有没有后台页，没有的 404；有的造一张票据（同媒体地址的票据，第三条第 4 款），回 `{"url": "/p/<票据>/<包的编号>/"}`。
2. `GET /p/<票据>/<包的编号>/<路径>`：票据不认识、包对不上的 404；照 `package.file` 一块块读、一块块写。相对路径照目录解析，页面里的相对地址自然带着票据。
3. 响应头照 `web-ui.md`（网页的会话施工时在几种浏览器上实测后写定）。要守的几条：沙箱，只许脚本、表单；不许联网（`connect-src 'none'`）；只许嵌在网页软件自己的页面里；`nosniff`、`no-referrer`、`Cache-Control: no-cache`。框的来源是空的（`null`），ES 模块脚本、`@font-face` 字体照跨源取，`/p/` 的回应要带 `Access-Control-Allow-Origin`：票据本身就是凭据，不多开口子。
4. 框：`<iframe sandbox="allow-scripts allow-forms" allow="clipboard-write" src="<url>">`，不给 `allow-same-origin`；`clipboard-write` 让页面能把令牌这类字写进剪贴板，不给读（2026-10-10 网页的会话实测：不给时 `navigator.clipboard.writeText` 报 `NotAllowedError`）：页面在一个空的来源里跑，读不到网页的存储、口令，`connect-src 'none'` 让它连不了网、连不了 `/ws`。
5. 有后台页在给，网页软件不算空闲（同 `/media`）。
6. 页面在哪（2026-10-15 项目主人定）：网页里一个软件一个独立的整页，有自己的网址（网页自己的路由，能收藏、能在新标签页打开），框占满这一页，网页只留一条很窄的顶栏（返回、软件的名字）；入口在设置的「软件后台」那一页（列 `package.list` 里 `page` 是真的软件，点了跳过去）和这个软件的信息页上；主界面的左栏不另加一组。`miyu web --package <编号>` 打开的就是这一页。不让浏览器直接打开 `/p/…` 的地址当顶层页面：它和网页同一个来源，没有框隔着就读得到网页的登录令牌。

### 框和网页之间怎么说（网页的会话做）

1. 框第一次载入完，网页造一个 `MessageChannel`，把一头经 `postMessage({"miyu": "port"}, "*", [port])` 交给框；以后两边只在这条通道上说。只交这一次：框后来再载入，不管是跳到自己目录里别的页还是跳出去，都不再交。沙箱里的框能把自己导航到外面的网址，网页分不出载入的是谁。所以后台页要做成单页。
2. 照 JSON-RPC 2.0 的写法：框发请求，网页回；网页另发推送（不带 `id`）。
3. 方法表，只有这几样：

| 方法 | 参数 | 网页怎么办 | 回 |
|---|---|---|---|
| `context` | 无 | 照网页这时的样子答 | `{"package", "language", "theme": "light" \| "dark", "colors"?}`：`colors` 是网页这时的几个主色（`accent`、`surface`、`surface_2`、`text`、`text_soft`、`line`、`danger`），可以没有 |
| `settings.get` | 无 | `config.schema`、`config.get`，只留 `package` 是它的项 | `{"items": [...], "values": {键: 最终值}}`；密钥照 `config.get` 的写法，不给值 |
| `settings.set` | `{"changes": [...]}`，写法同 `config.set` | 每一项的键要是 `<它的编号>.` 开头，不是的整个不办，回 `forbidden`；照 `config.set` 写进系统配置。密钥类型的项给的是字的，网页照设置页画密钥框的办法先 `secret.set` 存成密钥、再写成 `{ secret = … }` 的引用（2026-10-10 主会话定：接入QQ 的令牌要在后台页上生成、换） | `config.set` 的回应 |
| `call` | `{"method", "params"?}` | `package.call`，`package` 照框是谁的填，框写不了 | `package.call` 的回应 |

4. 推送：`settings.changed {"keys"}`（`config.changed` 里有它的项时）、`theme.changed {"theme", "colors"?}`。
5. 别的方法回 `-32601`；写法不对的回 `-32600`。网页认的一律照它给框的那个包，框说自己是谁不算数。

### 不靠网页打开软件后台（施工 BP-1～BP-3，2026-11-09 项目主人定）

发版前检查第 14 条：`miyu web --package <编号>` 要装了网页才有，不装网页也该看得了软件后台。项目主人定：核心加一个命令，静态后台页由核心按需起服务给（开着才起，闲了就关，常驻不多占）。

1. **命令** `miyu pkg page <编号>`（施工 BP-2，`cli/pkg.md`）：照 `package.list` 找；没装 `unknown_package`，没有后台页的说一句、退出码 1。打开的网址印出来，浏览器没开成的照样能复制。托盘那一行改调它（托盘的会话做）。
2. **程序自己起服务的**（`page_server`）：`package.call {"package", "method": "status"}`，回应里的 `web` 是端口；程序没在跑、没有这个方法、没写 `web` 的说一句「没在运行」、退出码 1。再要一张 `login.ticket`，开 `http://127.0.0.1:<端口>/#miyu=<base64url(JSON {v: 1, scheme, ticket, lang})>`（网页 `external.js` 的写法；命令行不知道网页的颜色，不带 `colors`，`scheme` 照系统的深浅、读不到的写 `light`，`lang` 照界面语言）。网页碰到 `page_server` 的照这一条直接跳过去，不再开框（网页的会话做）。
3. **目录里的**（施工 BP-3）：`package.page {"package"}`，核心按需起本机的后台页服务，回 `{"url"}`，命令行交给浏览器。
   - 服务：只听 `127.0.0.1` 上系统给的端口；第一次要的时候起，十分钟没有请求、也没有开着的推送流就关，关了票全作废。
   - 票：每要一次发一张，32 个随机字节，认一个包；服务开着就一直有效（页面会反复取文件、调方法）。只给出示本机令牌、登录令牌的连接（扩展调回 `local_only`）。
   - `GET /h/<票>/`：核心自己的宿主页，照网页「框和网页之间怎么说」那一套给框交通道、答 `context`、`settings.get`、`settings.set`、`call`，推 `settings.changed`、`theme.changed`、`package.event`、`resync`。深浅照系统，不带 `colors`。
   - `GET /p/<票>/<编号>/<路径>`：后台页的文件，照 `package.file` 的路径规矩，响应头照网页的那一套（沙箱只许脚本、表单，`connect-src 'none'`，只许嵌在同源的宿主页里，`nosniff`、`no-referrer`、`no-cache`）。
   - `POST /r/<票>`：宿主页替框调核心，一次一个 JSON-RPC 请求，只认上面四样，包照票认；`GET /e/<票>`：推送流（`text/event-stream`）。
   - 宿主页经核心进程里的一条连接调核心：同一套握手、同一套权限（本机令牌），不另开口子。

### 平台接入的软件：我的平台账号（2026-10-10 项目主人定）

1. 平台接入那个软件（`package.list` 里带 `connection` 的）的信息页上多一项：你在这个平台上的号，名字照平台写（接入QQ 的是 QQ 号），只填号码。`connection` 带 `owner_builtin: true` 的（平台 `voice`，施工 SG-2）不画这一项：语音只在本机用，主人不用填号。
2. 头替人写成配置 `external.bindings.<平台>:<号>`，值写 `owner`（`config.set`，`config.md` 的 `external.bindings`）。平台照这一项的 `connection.platform`，不写死 QQ。
3. 删掉一个号是 `unset` 那一键。配置里手写的、别的平台的照样认，信息页只列这个平台的。

### 终端

1. 「软件包」页、信息页照上面的协议画；`page: true` 的写一行「这个软件有自己的页面，在网页里打开」，接一条打开它的命令：包有自己的命令、命令里有打开后台页的子命令的（下面第 3 条），写那一条（接入QQ 是 `miyu onebot web`）；没有的写 `miyu web --package <编号>`。
2. `miyu web --package <编号>`：同 `miyu web`，打开的地址直接到「软件后台」里这个软件（网页软件的路由，`cli/web.md`）。
3. 约定（2026-10-10 主会话定，接入QQ 的会话提的）：有自己命令（清单的 `[command]`）、又有后台页的包，在自己的命令里放一个打开后台页的子命令，叫 `web`：跑 `miyu web --package <编号>`，退出码照传。通用的 `miyu web --package <编号>` 照留。

### 接入QQ 怎么挪过来（接入QQ 的会话做）

挪好了：接入QQ 的页面在 `packages/onebot/page/`，页面要的操作是桥登记的方法（`status`、`connection.token`），经 `package.call` 调（施工 O-28 上）；桥自己起的网页（`web` 端口、开它的 `miyu-onebot web`、一次性码）去掉了（施工 O-28 下）；`miyu onebot web` 随施工 O-28 补加回来，跑 `miyu web --package onebot`（上面「终端」第 2 条）。细节见接入QQ 仓库的 `onebot.md` 第一条「后台页」。

### 守着它的

| 测试 | 守哪几条 |
|---|---|
| `crates/miyu-config/src/package/look/tests.rs`（施工 F-6 上） | `icon`、`[page] dir` 读得出；写法不对的 `bad_icon`、`bad_page_dir`，报在那一行；`[page]` 只给扩展、内置包 |
| `crates/miyu-config/src/package/look/tests.rs`（施工 BP-1） | `[page] server = true` 读成程序自己起服务，托盘照样能挂；两样都写、`server` 不是 `true`、内置包写的 `bad_page_source`；两样都不写的照旧要 `dir` |
| `crates/miyu-endpoint/tests/page_host.rs`（施工 BP-3） | `package.page` 交回宿主页的地址；宿主页、后台页的文件和响应头（宿主页的内容安全策略、后台页的沙箱、`nosniff`、`no-referrer`、`Access-Control-Allow-Origin: *`、不设 cookie）；票只开它的包，别的包、跑出目录、不认识的票 404，别的域名 421，方法不对 405；宿主页替框调核心照票认包、只认四样（`context` 带要票的连接的语言，`settings.get` 只给它自己的项（同网页照配置清单的 `package` 认）、没写的照默认，`settings.set` 写进系统配置、写别的包的键 `forbidden`，`call` 照包转过去）；没有包目录里的后台页 `no_page`、没装 `unknown_package`；开着的服务照用、每次一张新票；闲够了就关、开着推送流的不算闲、关了再要重起 |
| `crates/miyu-endpoint/src/backstage/host/events/tests.rs`、`bridge/tests.rs`（施工 BP-3） | 配置变了只推它自己的键；新密钥的名字照键起、最多 64 个字 |
| `crates/miyu-endpoint/tests/backstage.rs`（施工 BP-1） | 程序自己起服务的 `package.list` 带 `page`、`page_server`，`package.file` 回 `no_page`；写目录的不带 `page_server` |
| `crates/miyu-config/src/package/look/tests.rs`（施工 TR-2） | `[tray] name` 读成分语言的名字，扩展、内置包都能写；写了 `name` 以外的格（`page`、`url`、`command`、`package`）、没写 `[page]` 的报 `bad_tray`、`detail` 和行号对；少了名字、名字是空的、吉祥物包写了照各自的代码 |
| `crates/miyu-endpoint/tests/package_switch.rs`（施工 F-6 上，托盘入口施工 TR-2） | `package.list` 的 `status`、`enabled`、`icon`、`page`（目录里没有 `index.html` 的不带）、`tray`（照连接的语言，没有后台页入口的不带）；开关开、关扩展，出厂内置包卸掉、装回来；必需的、界面、程序不在、没有的拒绝；程序不在的配置项不进 schema、功能不进预设，界面的照旧；`miyu check` 报 `page_missing` |
| `crates/miyu-endpoint/tests/package_settings.rs`（施工 F-6 上改） | 包的配置项带 `package`，核心自己的不带；平台接入的在「软件包」页，没有 `connections` 页 |
| `crates/miyu-endpoint/tests/extensions.rs`（施工 F-6 上改） | 程序不在的 `extension.enable` 回 `program_missing` |
| `crates/miyu-endpoint/src/backstage/file/tests.rs`、`calls/tests.rs`（施工 F-6 中） | 后台页里的路径怎么拆、哪些不收；方法名的写法 |
| `crates/miyu-endpoint/tests/backstage.rs`（施工 F-6 中） | `package.file` 读入口、子目录、从中间读、超过 512 KiB 分两块；出目录的、目录、没有的、没有后台页的、没有的包；链接指出去的（Unix）；测试用的扩展登记三个方法，调得到、回错、超时、没登记、包没有、关掉以后没连着；扩展登记不了写法不对的名字、调不了 `package.call`、`package.file`，人登记不了方法 |
| `crates/miyu-endpoint/tests/package_call_ext.rs`（施工 X-18，BUS-5 改） | 扩展照包编号调别的包：导出的、没导出的、没有的包都是 `own_package_only`，没有转过去；同一个方法经 `bus.call` 调得到、带 `from`；照包编号调自己导出的调得到、没导出的 `not_exported`；没声明 `packages.call` 的 `needs_approval`；人照包编号调得到登记的全部（导出的、没导出的），不带 `from` |

### 还没有的

- 第三方包的后台页能不能直接用核心的别的能力（读会话这些）：现在只能经它自己的程序。
- 后台页要看密钥：`settings.get` 不给值，要给看的由它的程序经方法交回（接入QQ 的令牌就这样，项目主人 2026-10-08 定了令牌能看能复制）。核心不为后台页开交出密钥的口子。
- 后台页的文件改了要不要推给开着的框：现在不推，重开就是新的。
