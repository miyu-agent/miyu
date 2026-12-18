# 施工单 IR-7：出厂组件升级装得上

状态：待验收（2026-12-18）

编号说明：IR-6 的施工单里把「`heads.toml` 记组件版本」留给了一张叫 IR-7 的后续单；那件事没有开工，这一张先用了 IR-7，那件事开工时另起编号。

## 目的

IR-2 让 `package.upgrades` 盘点出厂组件，但装的那一步没走通：2026.12.3 正式版里出厂的 `webui` 是 2026.12.3、官方源是 2026.12.4，`miyu pkg upgrade --yes` 报 `package_exists`（编号与内置软件包重复），整批中断，`miyu pkg reset` 也无从恢复。这一步让出厂组件真的能升成受管覆盖副本、在 `package.list` 里生效、`package.reset` 回得去。

根因：`package.upgrade` → `fetch::install` → `archive::install` → `manage::from_path` → `folder::source`，`source` 只要和出厂的同编号就拒，不看 `Arrival::managed_overlay`。IR-2 的测试只到盘点和分层读取，没有一条从 `package.upgrade` 装到数据根。

顺着整条路查过的：`clear_of_conflicts`（同编号不跟自己比，不挡）、`install::place`（不挡）、装完重读（挡在顺序上，见下面第 3 条）、`local::record`（照记 `managed_overlay`）、`approve::record`（挡在来路，见第 2 条）、`package.list` 的版本和来源（照认的那一份，`from`、`source` 都是 `official`）、开关（照编号记，不挡）、`package.reset`（不挡）、出厂版追上来自动回退（不挡）。

## 蓝图改哪几节

- `protocol.md`：方法表加 `package.reset`；「`package.upgrades`、`package.upgrade`」加「出厂组件的受管覆盖」和 `package.reset` 两条，盘点那一条的「出厂的不看」改成指向它；拒绝原因两张表加 `not_managed_overlay`。
- `packages.md`：「三层怎么认」写受管覆盖这个例外；「本地库」`desc` 加 `managed_overlay`；「装卸」第 3 条写只有升级的那一步不查同编号；「守着它的」加这一步的测试。
- 协议参考 `docs/{zh,en}/reference/packages.md`：`package.reset` 没有覆盖副本时的拒绝原因原来写 `bad_params`，代码从 IR-2 起回的是 `not_managed_overlay`（2026.12.3 已经这样发出去）。照代码改文档，不改代码：改代码就是改了已发的协议。`errors.md` 加这一行。

## 我定的

1. **只放行升级那一步**：`folder::source` 多一个 `overlay` 参数，`from_path` 照 `Arrival::managed_overlay` 交；看一眼（`preview.rs`）、人自己装的（文件夹、包文件、`{"source"}`）一律 `false`。`managed_overlay` 只有 `package.upgrade` 对盘点出的出厂组件才设，不从协议参数读。
2. **头一回升成覆盖副本，来路当没变**：本地库原来没有它（出厂的不进本地库），照 PK-3 的规矩算「来路变了」，开关文件里批过的能力（出厂扩展也要人批的 `login.page`、`provider.key`）会被清掉、升级后多问一遍。覆盖副本就是同一个出厂组件经官方源的新版，对人最不意外的是照旧接着用：`kept = managed_overlay || same_way(...)`。
3. **记下 `managed_overlay` 以后再重读一遍**：原来装完先重读、后记本地库，重读那一刻本地库还没有受管标记，覆盖副本照普通装上的无条件生效，缺程序、清单坏的要等下一次重读才退回出厂版。改成受管的那一步记完再重读，当场照规则选。
4. 一批里一个失败整批停（照 pacman `-Su`），不改；这一步修好以后出厂组件不再因为这个失败。

## 不做什么

- 不改协议形状，不加给模型看的字，核心不认识具体的包编号。
- 不改 `package.reset` 的拒绝原因（见上面「蓝图改哪几节」）。
- 内置包（`builtin`）若被收进官方源也会被盘点成能升，升了只换清单不换代码；官方源现在不收内置包，不在这一步处理。
- IR-2 留下的 Windows 运行中网页服务文件占用不在这一步。

## 验收

1. `cargo test -p miyu-endpoint --test all -- packages_upgrade_shipped`：六条全过。
   - `a_shipped_package_is_upgraded_into_a_managed_overlay`：盘点出能升，升了 `package.list` 是新版、`layer` 是 `home`、来源 `official`，升之前关掉的照旧关着，本地库记 `managed_overlay`，重启照旧。
   - `resetting_the_overlay_brings_the_shipped_version_back`：reset 回出厂版、覆盖副本和本地库那一份删了，再 reset 回 `not_managed_overlay`。
   - `installing_a_shipped_id_by_hand_is_still_refused`：升级前后从文件夹、包文件装同编号的都 `package_exists`。
   - `the_shipped_version_catching_up_takes_over_again`：出厂的追过覆盖副本，重启后出厂的生效、带 `overlay_fallback: not_newer_than_shipped`，照旧能 reset。
   - `an_incomplete_overlay_gives_way_at_once`：新版缺声明的程序，升完当场退回出厂版、带 `incomplete_unit`。
   - `approvals_of_a_shipped_extension_survive_its_upgrade`：出厂扩展批过的 `login.page` 升级后照旧。
2. 改前红：不改代码时六条都红在升级那一步（`package_exists`，「人自己装」那一条中间也要升一次）；去掉第 2、3 条修改各自让对应那一条变红；把第 1 条的判断反过来，「人自己装」那一条和原有的 `packages_install::a_wrong_or_clashing_manifest_installs_nothing` 变红。
3. 门禁全过。
4. 真用：用这一版编出的程序在沙箱里摆一个出厂 `webui` 旧版、官方源有新版，`miyu pkg upgrade --yes` 升得上，`miyu pkg -Qi webui` 是新版，`miyu pkg reset webui` 回出厂版。

## 风险

- 放行面只有 `managed_overlay` 这一格，它只在升级出厂组件时由代码设；`installing_a_shipped_id_by_hand_is_still_refused` 和原有的 `package_exists` 测试守着别的路。
- 多一次重读只在受管升级那一步发生，平常装包不变。
