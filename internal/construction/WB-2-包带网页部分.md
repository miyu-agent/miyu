# WB-2 任何软件包都能带网页部分

状态：待验收（2026-11-30）

## 为什么

2026-11-30 项目主人定：网页界面的设计是全部元素可改、任意位置加元素，每个位置都是挂载位，网页包想往哪挂就往哪挂。可是核心的软件包只有外观包带得了网页代码（`[theme.web] dir`，施工 TH-1），扩展、`bundle` 这些只能交界面块的数据，网页的那套设计用不上。项目主人：「开。不开的话webui的设计就没意义了。」

施工号：WB-1 已经被「交给浏览器以后不等它退出」占了，顺延用 WB-2。

## 蓝图改哪几节

- `packages.md`：新加「网页部分」一节；「每种包能写的表」下面补一句（外观包以外都能写 `[web]`）；`package.list` 每一项的表多 `web` 一行；出错表多 `bad_web_dir`。
- `protocol.md`：`package.list` 那一段、装之前看一眼的那几格、`package.file`。
- `package-pages.md`：「`package.file`」多一段。

## 改了什么

1. **清单**（`miyu-config`）：新表 `[web]`，只有 `dir`、必写，写法同 `[page] dir`、`[theme.web] dir`，写错报新码 `bad_web_dir`（三种语言的一句照 `bad_theme_dir`）。读法在 `package/web.rs`，`Manifest` 多一格 `web: Option<String>`。`fields.rs` 的表清单加 `web`（冻结的格式只加不改），作者文档对它的测试跟着查。
2. **哪种能写**（`kinds.rs`）：外观包以外的都能写，`[web]` 不参与认种类，只带它的包是 `bundle`。外观包写了报 `wrong_kind`：它的网页部分就是网页主题，用 `[theme.web]`。
   - `ui` 包也能写：它已经能带 `[mascot]`（给头的数据），网页部分同样是交给网页这个头的数据，核心不跑它，没有理由在这里挡。网页头自己的页面照旧在 `[ui] pages_dir`。
3. **列出来**（`packages/fill.rs`）：`package.list`、`package.info`、`package.changed` 的那一项（同一个函数填）带了的多 `web: {"dir"}`，没带的不出这一格；装之前看一眼（`packages/preview.rs`）多 `web: true`。
4. **读文件**（`backstage/file.rs`）：`package.file` 的路径照包目录写、在网页目录下的先认，什么种类都一样，给那一份普通文件；链接出了包目录、出了网页目录的、不是普通文件的 `not_found`，同外观包那一支（共用 `under_web`、`Located::web`）。先认网页目录，所以带吉祥物的包（原来别的路径一律不给）、带后台页的包也给得出网页部分；后台页里和网页目录同名开头的路径被网页部分盖住，蓝图和作者文档写明了。
5. **`miyu check`**（`packages/status.rs`、`check.rs`）：网页目录不在（照真实路径，出了包目录、不是目录的也算）报错误 `web_missing`。外观包和网页部分的目录合成一个 `dir_problems` 交给 `check.rs`，目录在不在共用 `dir_missing`。
6. **打包、收录不用改**：`miyu pkg pack` 打整个包文件夹；`miyu-index` 照 `read` 读清单，`[web]` 是认得的表就过；`provides` 不列网页部分（同外观包、吉祥物）。
7. **文档**：作者文档 `manifest.md` 中英加 `[web]` 一节，`ui-surfaces.md` 中英「网页里的前端包」改成第三方能带网页包；协议参考 `packages.md` 中英（`web` 一格、看一眼、`package.file`）。

## 不做什么

- 网页包里面怎么写、挂到哪些位置由网页定、网页查，核心不认里面的东西。网页那边照 `package.list` 的 `web` 加载，由网页会话做。
- 不给网页部分加开关、权限或者大小上限（同外观包，2026-11-02 项目主人定不设限）。
- 不改 `package.file` 的参数：路径照包目录写，和后台页的路径撞名靠先后定，不另加一格区分。

## 验收

- `crates/miyu-config/src/package/web/tests.rs` 三个：外观包以外六种都读得到、只带它的是 `bundle`、行内表也认；外观包写了 `wrong_kind`；每种写错的代码、行号、哪一格。
- `crates/miyu-endpoint/tests/package_web.rs` 六个：列出来的形状、没带的没有这一格、读网页目录下的（二进制、分块）、出了目录的不给；带吉祥物的包两样都给；带后台页的扩展两样都给；从文件夹看一眼带 `web: true`、装得上；网页目录不在、是文件的 `web_missing`；链接指出网页目录、出了包目录的不给，`miyu check` 也当不在（Unix）。拿 main 的代码跑六个都红，改后绿。
- 门禁全过。

## 风险

- 后台页目录里以网页目录名开头的路径读不到后台页的那一份。只在一个包同时写 `[page] dir` 和 `[web] dir` 并且故意重名时发生，作者文档写了别这样做。
