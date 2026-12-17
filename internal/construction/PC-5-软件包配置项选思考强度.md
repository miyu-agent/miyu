## 施工单 PC-5：软件包配置项选思考强度

状态：做了（2026-12-17），等合。行为由主会话定（派工单「Behaviour to build」第 1 到 5 条），其余只有技术细节，按推荐定。

编号：派工单写的是 PC-4，可 PC-4 已经用过（`944aacf39`「终端会话的人格、预设从列表里挑」，蓝图 `config.md` 和代码注释里好几处「施工 PC-4」指它）。照 MC-2 的先例，这一步记成 PC-5；分支名照派工单的 `step/PC-4-effort-setting`。

### 目的

包的判断请求用哪个模型、哪一档思考强度，项目主人要能分开设、都用下拉选，档位照模型目录里那个模型的，不是写死的 low、medium、high。包原来就能声明 `type = "model"`；`choices_from` 每次开页不带参数问一次、包没跑时退回文字框，做不好跟着模型变的档位。加一种 `type = "effort"`，写明跟着这个包的哪一个 `model` 项；核心只认这个指向、只查写法，档位由头照 `model.list` 现读。核心不认识具体的包。

### 蓝图改哪几节

- `packages.md`「配置项」的表：`type` 加 `effort`，新加一行 `model`（指哪一项、几种指错）；「出错」加 `bad_effort_model`；「守着它的」加两行。
- `config.md`「类型」加「思考强度 `effort`」一行；「协议」`config.schema` 每一项的格加 `model`。
- `models.md`「协议」`model.call` 的 `effort`：写法和配置项共用一个检查，多「没有控制字符」。
- 设计 53 第四节的表加 `effort` 一行，注明施工 PC-5。

### 要的行为

1. 清单：`[settings.<名字>] type = "effort"`、`model = "<这个包的一项>"`（不在组里的写名字，组里的写 `<组>.<名字>`，不写前缀，同 `shown_when`）。`model` 没写、不是字、指的不在这个包里、不是 `type = "model"`、是它自己、是列表、是一组字段里的字段：清单读不成，报新的 `bad_effort_model`（读完全部的项再查，指后面写的项也行）。`effort` 不能当列表的元素（`bad_element`）、一组字段的字段（`bad_type`）。`max`、`lines`、`choices`、`choices_from` 这些别的类型的格不认（`unknown_key`）。`default` 照值的写法查（`bad_default`）。
2. 值：1 到 32 个字符、没有控制字符的字，照写的存、照写的交给包。没写是「照模型自己的设置」，同别的包配置项一样用 `config.set` 的 `unset: true` 删掉。核心不照指的模型的档位查。写法不对的 `bad_format`，期望说「1 到 32 个字符的思考强度」（三种语言）。
3. `config.schema`：`"type": "effort"`，多一格 `"model": "<指的那一项的完整键>"`（同那一项自己在 `config.schema` 里的 `key`）。不带档位、不带 `max`，协议上别的不加。
4. 改名供应商、池不碰它（不是模型引用）；`dangling`、`unknown_names` 不查它。

### 怎么做（按推荐定的技术细节）

1. `miyu-config`：`Kind::Effort { model }`，`model` 是指的那一项的完整键（拼配置项时接上前缀，留在进程里）；`as_str` 是 `effort`；查值、人敲的字、协议上的 JSON、TOML 都同文字读；JSON Schema 是 1 到 32 个字符的字；说法 `config/expected/effort`。
2. 写法的检查只有一份：`miyu_config::effort_written`（1 到 32 个字符，没有控制字符），配置项和 `model.call` 都用它。`model.call` 原来只数字符，这一步跟着多拒控制字符（档位名里不会有，`bad_params`）。
3. 清单：`SettingKind::Effort { model }`（清单里写的名字），`model` 那一格在读类型时读；指向在 `settings/effort.rs` 里、读完全部的项以后查，报在 `model` 那一行。引用依赖包的设置（PK-11）的 `type` 也认 `effort`。
4. 端点：`config.schema` 照 `Kind::Effort` 带 `model`；`model.call` 的检查换成共用的那一个。

### 不做什么

- 头（网页、终端）怎么画：各自的仓库，合了由主会话告诉它们形状。
- 核心不照档位查值；`choices_from` 不动；核心自己的配置项不用这种类型。

### 验收

1. `crates/miyu-config/src/package/settings/tests/effort.rs`：不在组里的、组里的、指后面写的都读成，拼成配置项是 `Kind::Effort`、键写全、控件 `text`；默认值照写法查；每一种指错报 `bad_effort_model`、报在 `model` 那一行；列表的元素 `bad_element`、字段 `bad_type`；`max`、`lines`、`choices`、`choices_from` 报 `unknown_key`。`crates/miyu-config/src/item/kind/tests.rs` 加 `effort` 的值：32 个字符收、空的、33 个、带控制字符的 `bad_format`，不是字的 `wrong_type`。
2. `crates/miyu-endpoint/tests/package_effort.rs`：真核心装一个带 `judge.model`、`judge.effort` 的包，`config.schema` 的那一项 `type` 是 `effort`、`model` 是 `<前缀>.judge.model` 且就是那一项的 `key`，别的格同普通文字项去掉 `max`；`config.set` 写 `high` 读得回、交给包的照原样，写空的、33 个字符的拒，`unset` 删掉以后 `config.get` 没有这一层的值。`model_call_effort.rs` 多带控制字符的 `bad_params`。
3. 先红：改之前清单不认 `effort`，这两份测试都读不成清单（`bad_type`），`model.call` 收带控制字符的。
4. `cargo xtask check` 全过。

### 风险

- 头只认 `type` 画控件，没跟着改的头见到 `effort` 当成不认识的类型：照文字框画就行，值照样写得进。合了以后把形状告诉两个头。
