# HO-1　新版的 miyu 发现旧核心还在跑，叫它退下、换上自己

## 为什么

升级以后磁盘上已经是新程序，可是旧核心还开着。头连核心的流程是「先连；连不上才拉起」（`crates/miyu-ipc/src/start.rs`），连上了就用，版本一概不看；协议 1 只加不改，新头连旧核心照样握得上手。结果是旧核心会一直被用下去，直到有人敲 `miyu core stop`（`miyu upgrade` 最后只提示这一句）。桌面版和终端版各带一份核心时，谁先起来就一直是谁。

项目主人 2026-11-30 定（打包施工单 v2 的 D-1）：**直接打断、重启**。新版的程序发现同一个数据根上跑着旧版核心，不等回合跑完，当场让它停下、拉起自己；跑到一半的回合照现有的规矩记成「重启了」。

## 怎么改

照打包施工单 v2 第二节的补法：

1. **核心写版本**（`miyu-ipc`）：`Listener::publish` 写 `run/socket` 之前先写 `run/version`（一行，核心的版本）；`files::forget_location` 先删位置、再删版本。读到位置的头总能读到版本；这一版以前的核心不写，所以「有 `run/socket`、没有 `run/version`」就是可能比这一版老。
   - `miyu_ipc::core_version`：发出去的程序是编译时的版本号；`testkit` 构建另认测试口子 `MIYU_TEST_CORE_VERSION`。握手回应的 `core.version`、`run/version`、运行日志 `starting` 那一行都照它写。
   - `miyu_ipc::published`：照 `run/` 看在接连接的核心是哪一版：`Nothing`（没有 `run/socket`）、`Version`、`Unknown`（没有、读不出 `run/version`）。
2. **`core.stop` 认 `{"handover": true}`**（`miyu-endpoint` 的 `connection/stop.rs`）：带了就不写 `run/stopped`；`Activity` 记下停的原因（`Stop::Asked`、`Stop::Handover`），核心的 `serve.rs` 照它交回 `Stopped::Handover`，运行日志记 `stopped reason=handover`。方法表不变，只加参数，`methods-v1.txt` 不动。`connection.rs` 正好 500 行，`core.stop` 那一支挪进新文件。
3. **`miyu_ipc::hand_over`**（`start/handover.rs`）：拿拉起锁（等的时候不连核心）；调头给的 `retire`，交回假的什么都不做；等 `run/core.lock` 放开，最多 60 秒（同 `miyu core stop`），到了是 `Timeout`、不拉第二个；删掉 `run/stopped`（这一版以前的核心不认 `handover`，照人停的留下它）；照现有的 `spawn::launch` 拉起新的、等那一行。整段拿着拉起锁。
4. **`miyu-cli` 的 `takeover.rs`**：
   - `startup::connect_or_start` 先调 `older_away`：照 `published` 看，没在跑、记下的不比自己旧的什么都不做，常走的路只多读一个小文件；比自己旧、没记、读不懂的调 `hand_over`。
   - `retire` 在拉起锁里另开一条连接握手（不经 `link::hello`，不碰标准错误：`miyu acp` 的多线程运行时要求能跨线程），照回应的 `core.version` 用 semver 比（复用 `upgrade/plan.rs` 的 `Version`）；确实比自己旧，发 `core.stop {"handover": true}`。连不上、握不了手、不旧、读不懂、明说拒绝的不换；发了以后连接断了的当它接了。两个头同时来，后拿到拉起锁的那一个再看时核心已经是新的，什么都不做。
   - 只做「新换旧」：比自己新的不动，同版不动；一次最多换两次（`TIMES`）。
   - `packages::forward` 转交包的子命令以前调 `before_forward`：只接管、不拉起；换不成的说一句警告，照旧转交。`miyu help <名字>` 不接管。`forward` 多收一个拉起核心的命令（主程序的 `core`）。
   - `core status`、`core stop`、`upgrade`、`rescue` 不调：前两个不经 `startup::connect_or_start`，后两个不连核心。
   - 命令行各命令收的拉起命令从 `FnOnce` 放宽成 `Fn`：接管和连核心各要拉一次。主程序给的本来就是普通函数。
5. **旧核心正忙**：照 D-1 不看 `busy`，直接停；在跑的回合由核心停下会话时记成「重启了」（`core.md`「停下」第 4 条，原有的规矩）。

## 蓝图

- `ipc.md`：「在哪」加 `version.rs`、`start/handover.rs`；「`run/` 下的文件」加 `run/version`、`run/version.tmp`，和删、写的先后；新加一节「新版换下旧核心」；「守着它的」加三行。
- `core.md`：「停下」第 7 条的原因加 `handover`；第 10 条加 `handover` 参数和「新版接管旧核心」一段；「守着它的」加两行。
- `protocol.md`：方法表 `core.stop` 一行加 `handover` 参数。
- `docs/{zh,en}/reference/connection.md`：`core.stop` 的参数一格和一段说明。

## 不做什么

- 网页服务进程、托盘进程的新换旧不在这一步（D-2：`miyu upgrade` 装完只提示重启，不自动停）。
- `miyu-client` 的 `Core::connect`（终端界面、网页自己连核心）不接管：直接敲 `miyu` 打开终端界面时，主程序先经 `startup::connect_or_start` 连过一次核心，已经接管过了；`miyu web` 走包的转交，也接管过了。
- 旧核心 60 秒不走的不另加说法，照「等待核心启动超时」说。

## 验收

- 门禁全绿；三平台 CI 逐台 success。
- 新测试：
  - `crates/miyu-ipc/src/version/tests.rs`：报编译时的版本；开始接连接时 `run/version` 和 `run/socket` 一起出现、一起删；没有、空的 `run/version` 是 `Unknown`。
  - `crates/miyu-ipc/src/start/handover/tests.rs`：不用换的不拉、放回拉起锁；叫退时拿着拉起锁，旧核心放了锁、记号删了才拉；新核心起不来的照它说；旧核心一直不走是 `Timeout`（钟停住快进）。
  - `crates/miyu-core/tests/handover.rs`：`core.stop {"handover": true}` 先回 `{}`，跑到一半的回合记成重启了，原因 `handover`，不留 `run/stopped`。
  - `crates/miyu-cli/src/takeover/tests.rs`：哪些情形要握手；semver 比。
  - `crates/miyu/tests/takeover.rs`（真的主程序）：旧核心被换掉（`stopped reason=handover`、两条 `starting`、`run/version` 换成自己的、没有 `run/stopped`）；比自己新的、同版的不动；删掉 `run/version` 的旧核心照握手认出来；两个 `miyu core start` 同时接管只拉起一个；包加的子命令（跑的是 `miyu core status`）转交以前接管，报出来的是新版本。
- 先证明不修时会红：去掉 `older_away`、`before_forward` 两处调用和 `handover` 的判断，上面真主程序的接管四条、核心的那一条都红；同版、更新的那一条照旧绿。

## 风险

- 两份安装版本不同（桌面版、终端版各一份核心）时，新版的头每次都会换掉旧核心；旧版的头断线以后可能又把旧核心拉起来（它拉起的是它那一份程序）。一次连接最多换两次，不会无限来回，但两边交替用时会反复重启。项目主人接受了两份核心并存。
- 旧核心读到新版写的数据：见打包施工单 v2 第二节「现状」第 6 条，派生库会重建，日志不丢。
- 真机（Mac、Windows、Linux 桌面）上的升级后接管没有实测，留给 rc.6 以后的真机验收。
