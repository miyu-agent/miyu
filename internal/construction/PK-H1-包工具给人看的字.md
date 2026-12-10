# PK-H1　软件包的工具在时间线上有给人看的字

状态：已完成，等项目主人验收（2026-12-09）。

## 目的

im 会话提、项目主人 2026-12-09 同意：

1. 工具标题后面跟哪个参数（`subject`）能照先后写几个，取第一个有值的。`qq_send` 写 `["text","request","files"]`，只带了 `request` 的那次原来标题后面是空的。
2. 扩展的 `tool.call` 回应能带给人看的那一句 `human`，同内置工具的：记进 `tool.result`，照连接的语言换成字，不给模型。

## 动手前核对的

- `subject` 只有一套读法：出厂包的 `resources/software/*/human/*.json` 由 `Human::load` 读成 `miyu_store::human::Face`；im 照同一个 `Face`（`miyu_client::texts`）读自己包文件夹 `data/human/` 的字，再经 `provide` 的 `subject` 交给核心。核心不读第三方包的 `human/`。所以数组要在 `Face`、`provide`、`Tool::subject`、视图投影、`miyu ask` 一起认。
- 内置工具的说法：`Done.human` 进 `tool.result` 的 `human`（编号 `core/…`、`software/<出厂包>/…`）；视图投影照连接的语言用 `Human::say` 换（`view/project.rs`），`human.get` 把模板原文交给头。网页画核心算好的 `title`（`name`、`object`、`said`）；终端自己画：对象照 `human.get` 的 `tools.<名字>.subject` 从参数里取，结果那一句照 `tool.result` 的 `human` 和 `human.get` 的 `said` 换。

## 定下的（技术细节，照推荐定）

1. `subject` 读成 `miyu_kernel::tool::Subject`：字或者不空的字的数组，写回去照原样（一个的仍是字，`human.get`、登记缓存的旧写法一个字节不变）。有值是不空的字，或者头一项是不空的字的数组（同供应商侧工具的对象，DSR-4）。规矩只写在 `Subject::pick` 一处，核心的投影、`miyu ask`、终端都调它。放在内核：`miyu-view` 只依赖内核，`miyu-store`、`miyu-tool` 也都依赖它。
2. `human.key` 写全编号 `software/<包>/<名字>`，不写 `<包>/<名字>`：同出厂包的说法编号（`kernel/events-bodies.md`），im 自己的字也已经照 `software/im/…` 编号；记进日志的就是写的那一句。
3. 包的字放在包文件夹的 `human/<语言>.json`（同出厂包资源目录 `software/<包>/human/`、包带的 `skills/`、`kb/` 那种约定）。im 现在的字在 `data/human/`，要挪到包文件夹顶上（或者另放一份），核心不认包自己的 `data/` 约定。
4. 照英文那一份查：每种语言缺的那一句都照英文，英文那一份是准。
5. 只并 `said`（`Human::with_phrases`）：第三方包的 `tools`、`config` 不并，改不了核心自带工具的样子、配置项的名字；同名的照出厂的。只读清单有 `[process]` 的包、照全部装着的（关了的包以前记的那一句照样换得出），每次现读。

## 蓝图改哪几节

- `providers.md`：「怎么走」第 2 条 `subject`；回应那一段指到新的「给人看的那一句」五条；测试表加 `provide_human.rs`、`said/tests.rs`，`provide/tests.rs` 那一行补 `subject`。
- `view.md`：「标题那一句」的 `object`、`said`；测试表 `lines.rs`。
- `protocol.md`：`human.get` 第 2 条。
- `store/resources.md`：`Face` 的 `subject`、`Human::with_phrases`、`tools` 认的格。
- `client.md`：`texts` 多转 `Subject`。
- 参考文档 `extensions.md`（`provide` 的 `subject`、`tool.call` 回应的 `human` 和「给人看的一句话」）、`view.md`、`misc.md`（`human.get`），作者文档 `dev/extensions.md`，中英两份。

## 不做什么

- 不改头的仓库（下面「头要跟的」交给头）。
- `miyu ask` 照旧只读出厂的字：扩展的那一句在 `miyu ask` 里不换字。
- 不认数字、真假当有值（`qq_mute` 的 `seconds` 是数字，原来也不显示）。

## 头要跟的

- 网页：不用改。标题的 `object`、`said` 是核心照连接的语言算好的。
- 终端：钉到这一版核心后 `Face::subject` 的类型从 `Option<String>` 变成 `Option<Subject>`，编译会报；对象改成 `face.subject.as_ref().and_then(|s| s.pick(&args)).map(|(_, value)| value)`（`ui/timeline/hosted.rs` 的 `subject`、`app/sessions/notes.rs`）。结果那一句不用改：`human.get` 的 `said` 已经带着扩展的模板，`tool.result` 的 `human` 照旧换。

## 验收

- `cargo test -p miyu-kernel --lib subject`：读写、空的一串和别的写法读不成、取第一个有值的、全没值的。
- `cargo test -p miyu-store --test all human`：数组照读、交出去照原样、空的一串报是哪一份；`with_phrases` 只并说法、不盖同名、照英文、补单数、读不懂的报是哪一份。
- `cargo test -p miyu-view --test all lines`：只带 `request` 的照它、空字跳过数组取头一项、前面有值的照前面、都没值的没有对象。
- `cargo test -p miyu-endpoint --lib provide`：`subject` 一个、一串收，有不在参数里的、空的、不是字的拒；`said` 四种不合的各报原因。
- `cargo test -p miyu-endpoint --test all -- provide_human`：真核心加测试扩展，五件工具一起调，合的两件记进日志（出错的也记）、三件丢；请求里没有那一句；`view.page` 照中文换成字；`human.get` 两种语言的 `said` 有包的模板。
- 退回看见红：`pick` 只看第一个名字，上面三处 `subject` 的测试红；`provide` 只收字，`the_subject_names_one_of_the_parameters` 红；`said::vetted` 不收，`provide_human` 在日志那一步红；扩展的字不并，`provide_human` 在视图那一步红（`said` 全是 `null`）。

## 风险

- im 要同时挪字的位置、钉到这一版核心：旧核心收到数组的 `subject` 整份 `provide` 回 `bad_tool`，im 要在清单写最低的核心版本。
- 视图每次订阅、翻页多读几份包的 `human/<语言>.json`：只读有 `[process]` 的包，一般就几个。
