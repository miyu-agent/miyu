## 施工单 LW-42、LW-43：macOS 上核心省着用分配器，钥匙串的证书在子进程里读

状态：LW-42 做完（2026-12-09），Linux、Mac 上测过、量过，等合；LW-43 在下一个提交。LW 线（轻量化）。2026-12-09 项目主人定：把 LiteMiyu2 在 macOS 上省内存的经验搬到 Miyu。两件各一个提交。

### 目的

- LW-42：macOS 上常驻的核心照省空间的路数用系统的分配器（`MallocSpaceEfficient=1`），核心起的命令、子进程不受影响。
- LW-43：macOS 上核心读钥匙串里的根证书挪到一个读完就退的子进程里，读钥匙串留下的几兆内存不再留在常驻的核心里。证书校验的结果不变。

### 现状

- 常驻的入口只有核心 `miyu core`：头拉起的走 `crates/miyu/src/main.rs` 的 `core()`（带上 `tuned::on`），`miyu core start` 也用它；launchd 的用户代理（`packaging/macos/miyu.plist`）和人直接运行的走 `main` 开头的快路（`running_core`）或 `dispatch` 的 `Command::Core`，进核心之前调 `tuned::relaunch`；在终端前台跑的先当前台壳（`miyu-core` 的 `front.rs`），壳另起的那一个才进核心。网页、托盘、终端界面不在这个仓库。
- 分配器：glibc 上 LW-12 已经有「拉起的一方设环境变量、没带着的重新执行自己一次」这一套（`crates/miyu-heap/src/launch.rs`、`crates/miyu/src/tuned.rs`），macOS 上 `launch::vars` 交回空的，什么都不设。macOS 上只有 LW-18 的「安静下来调 `malloc_zone_pressure_relief`」。
- 证书：`crates/miyu-http/src/tls.rs` 的 `roots()` 在第一次验对方的证书时（V-33，`tls/deferred.rs`）调 `rustls_native_certs::load_native_certs()`，在核心进程里读。macOS 上它经 `security-framework` 读钥匙串的信任设置。
- 框架：`Cargo.lock` 里 `rustls-native-certs` 0.8.4 → `security-framework` 3.7 → `core-foundation`，程序链接时就链上 Security、CoreFoundation；reqwest 的 `rustls-tls-native-roots` 也带着它。另外 `iana-time-zone` 链 CoreFoundation，`miyu-fs` 在 macOS 上为回收站链 Foundation（`objc2-foundation`，`crates/miyu-fs/Cargo.toml` 第 31～34 行）。Mac 上核对过（`otool -L` 编出来的 `miyu`、`dyld_info -dependents`）：程序直接链着 Security、CoreFoundation、Foundation、CoreServices；Foundation 再拉 CFNetwork，CFNetwork 拉 Security。
- 「防 fork 炸弹」：这个仓库里没有这一类机制（`git grep`），那是旧版 Miyu 的。和重新执行有关的只有 LW-12 的那一套、CS-11 的前台壳、量尺拉起核心时带上 `launch::vars`（`crates/miyu-perf/src/sandbox.rs`）。

### LiteMiyu2 的做法（`litemiyu2/docs/线-主干.md` 帮手一百四十五 KC-1、一百六十三 MC-4）

- KC-1：读钥匙串改由程序自己另起的短命子进程做，证书经标准输出交回（头一行带版本，每张四个字节的长度加证书，长度 0 收尾；至多 4096 张、每张 64 KiB、一共 8 MiB）；起不来、退出码不是 0、5 秒没读完、交回的不对，都退回在进程里读。Mac Studio 上说完一句：`phys_footprint` 7200 → 3392 kB。
- MC-4：Security、CoreFoundation 用到时才 `dlopen`（程序不再链它们，起来时 RSS 7008 → 2512 kB）；长时间开着的入口在 `main` 最前面设好那两个环境变量 `exec` 自己一次，进来的那一份把它们和记号从环境里删掉。两样一起：全屏说一句 `phys_footprint` 3072 → 1392 kB。只量了 `ask` 和全屏说一句，长会话、多线程重负载没量。

### 怎么搬

**LW-42**（`heap.md`「省着用的分配器」）

1. 接进 LW-12 那一套，不另起一套：`launch::vars` 改成照名字读拉起的一方的环境变量，macOS 上交回 `MallocSpaceEfficient=1` 加记号 `MIYU_THRIFTY_MALLOC`（`launch/thrifty.rs`）；人自己设了 `MallocSpaceEfficient` 的不加。`tuned::on`、`tuned::relaunch`、量尺都经它，不用各改各的。
2. 子进程不带：不照 LW-12 那样只在命令的环境里恢复，而是照 LiteMiyu2，核心进来以后头一件事（`tuned::relaunch` 开头，`launch::arrive`）看到记号就把记号和那一项从自己的环境里删掉。这样命令、MCP 服务、扩展、读证书的子进程都拿不到，和人在自己的终端里跑的一样。删环境变量要 `unsafe`，放在 `miyu-heap`（本来就是放开了 `unsafe` 的那一个），删之前问 `pthread_is_threaded_np`：已经有别的线程的不删，照样当省着用的（子进程会带着，只是慢一点）。
3. 带着记号进来的不再重新执行：删掉以后再看「缺不缺」就又缺了，会一直执行下去。
4. 核心起来那一行 `DEBUG heap tuned` 多记 `thrifty`（这个进程是不是带着记号进来的）。
5. **只设 `MallocSpaceEfficient=1`，不设 `MallocMaxMagazines=1`**（照协调人定的规则「变慢就退成只设前一个」，Mac 上量出来变慢了，见「量到的」第二张表）：16 个会话同时忙时核心的 CPU 时间 11 倍、每轮慢 5 倍多，4 个会话时 CPU 多九成；空闲时它只再省约 0.9 MB。
6. 重新执行对别处的影响（读代码核对过）：
   - launchd：`exec` 不换进程号，launchd 照旧认这个进程；`KeepAlive` 照退出码。同 LW-12 在 systemd 下。
   - 头拉起的、`miyu core start`：命令上已经带着，不重新执行，起来的时间不多。
   - 前台壳（CS-11）：壳不进核心、不重新执行；它起的那一个重新执行一次。
   - 单实例锁、运行日志、`run/socket`、进程号都在 `miyu_core::main` 里拿、记，`exec` 以后才开始，`exec` 之前没有打开要传下去的东西。
   - 量尺、macOS 排函数录清单：量尺照 `launch::vars` 带上，核心不重新执行；页探针经环境变量插进去，就算重新执行也带着。
   - 重新执行不成的（找不到自己、系统不让）照原样起来，`thrifty=false`。

**LW-43**（`http.md`「客户端」第 2 条，`cli/main.md`「怎么走」第 6、7 条）

1. 照 KC-1 用子进程，子进程就是 `miyu` 自己，头一个参数 `__system-roots`（`main` 最前面认，什么都不搭）：调的是同一个 `load_native_certs`，同一个用户、同一份环境（`SSL_CERT_FILE`、`SSL_CERT_DIR` 照它的规矩认），证书照 KC-1 的格式交回（头一行 `miyu-system-roots 1`，上限同 KC-1）。格式、起子进程、时限、退回都在 `miyu-http` 的 `system_roots.rs`，平台无关，Linux 的 CI 也测得到。
2. 只有 macOS 上的核心这样读：`crates/miyu/src/system_roots.rs` 的 `install` 在进核心之前记下自己这个程序。别的平台读的是几个文件，照旧在进程里读；一下就完的命令也照旧。
3. 不提前读：核心照 V-33 第一次验对方的证书时才起子进程，一次网都不上的核心不起。
4. 不做 MC-4 的「两个框架用到时才 `dlopen`」：Miyu 为回收站链着 Foundation，Foundation 经 CFNetwork 就把 Security、CoreFoundation 带进来（Mac 上核对过），只换掉证书这一处省不下装框架的那一块，却要在 `miyu-http` 里写二百多行 `unsafe` 的 FFI。要省这一块得把回收站、CoreServices 的用处也改成用到才装，另起一步。

### 不做什么

- 不动终端界面、网页、托盘（各在自己的仓库）；不给 `miyu ask` 这类一下就完的命令设分配器、起子进程。
- 不改 glibc 上 LW-12 的做法（它不删环境变量，命令里恢复）。
- 不改证书的读法、校验：只换读的地方。

### 验收

1. Linux：`cargo xtask check` 全过；`miyu-heap` 的 `launch::thrifty` 三条、`miyu-http` 的 `system_roots::tests` 四条、`miyu` 的 `thrifty`、`system_roots` 两组集成测试都过（Linux 上 `thrifty=false`、子进程交回的和在进程里读的是同样的几张）。去掉 `thrifty` 那一格、去掉主程序认 `__system-roots` 那一段，对应的测试都红。
2. Mac（macOS 26.6，Apple 芯片）：`cargo clippy --workspace --all-targets -- -D warnings` 过；`cargo test -p miyu-heap -p miyu-http`、`cargo test -p miyu --test all -- thrifty system_roots tuned` 过。改以前的核心 `heap tuned` 那一行没有 `thrifty`，`thrifty` 那一条照它判是红的；子进程交回的证书和在进程里读钥匙串的是同样的几张（测试程序另起一份读：cargo 会给它起的进程设上 `SSL_CERT_FILE`，两边都去掉；钥匙串每次读的先后不一样，排好再比）。
3. Mac 上量（沙箱数据根、自己写的假模型，不用真 key）：核心空闲、说一轮、握手一次（读钥匙串）以后的 `phys_footprint`、RSS，改前、只开 LW-42、只开 LW-43、两样都开各三遍；几个会话同时一轮轮说的耗时改前改后对照。

### 风险

- `MallocSpaceEfficient=1`：16 个会话同时忙时核心的 CPU 时间多约 18%、总用时多约 9%，4 个会话时多约 10%，一个会话时在浮动以内（「量到的」第二张表）。换来的是忙过以后占用 347 → 17 MB。
- 读证书的子进程：Mac Studio 上起一次读完约 86 ms（10 遍中位数，LiteMiyu2 量的在进程里读是 84～91 ms），子进程峰值 `phys_footprint` 约 8.7 MB；它在 tokio 的工作线程上等，最多 5 秒（原来在进程里读也是在这里等）。升级换了程序、核心还是旧的时，起的是新程序：格式的版本对不上的退回在进程里读。
- 钥匙串里人自己加、设成信任的 CA：子进程调的是同一个函数，同一个用户、同一份环境，读到的一样；集成测试在 macOS 上把子进程交回的和在进程里读的逐张比，Mac 上过。在 Mac 上试过往登录钥匙串加一张测试 CA 并设成信任（`security add-trusted-cert -r trustRoot`）：ssh 里改信任设置要在图形界面里输密码，报「no user interaction was possible」没设成；顺带导进去的那一张证书当场照 SHA-1 删掉了，钥匙串和原来一样。所以「人加的 CA」没有实测，只靠同一个函数、同一个用户、同一份环境这一点。

### 量到的

2026-12-09，Mac Studio（M4 Max，16 核，128 GB，macOS 26.6），照发行配置编（没排函数）：改前是 main `d3ad1adbc`，改后是这两步。沙箱数据根，假模型是本机回环上的 Python 小服务（OpenAI chat 的流式写法，一轮回 400 块、每块 100 个汉字；另开一个证书不受信任的 TLS 口）。核心直接运行 `miyu core`（改后的会重新执行自己一次），`MIYU_LOG=debug`。`phys_footprint` 是 `footprint <进程号>` 的读数（过了 10 MB 只到整 MB），RSS 是 `ps`；1 MB 照 1024 kB 算。

**占用**（每格三遍的中位数，MB；括号里是 RSS）。「说一轮」是 `miyu ask` 说一句、等 5 秒；「握手一次」接着用 `--model tls/...` 连那个不受信任的口（读一次系统根证书、握手失败，`miyu ask` 退出码 1），再等 5 秒。

| | 空闲 | 说一轮 | 握手一次（读钥匙串） |
|---|---:|---:|---:|
| 改前 | 27.0（40.5） | 32.0（50.0） | 36.0（55.1） |
| 只开 LW-42（改前的程序设 `MallocSpaceEfficient=1`） | 5.6（29.5） | 6.1（37.7） | 8.0（43.0） |
| 只开 LW-43（改后的程序设 `MallocSpaceEfficient=0`） | 27.0（40.4） | 32.0（50.0） | 32.0（50.6） |
| 两样都开 | 5.6（29.5） | 6.1（37.7） | 6.3（38.2） |

- 改前的占用大头是分配器小块区、大块区里写过、放掉了却还算在占用里的页（`footprint` 的分项：`MALLOC_SMALL` 20～23 MB、`MALLOC_LARGE` 8.6 MB）；设了 `MallocSpaceEfficient=1` 以后放掉的照「可回收」记（12～14 MB），不算进占用。
- 读钥匙串：改前多约 4 MB（36 − 32），只开 LW-42 时多约 1.9 MB，两样都开时多约 0.2 MB；只开 LW-43 时读数不变。核心的日志里没有 `system roots read here`（子进程都读成了），量完核心下面没有留着的子进程。
- 两样都开时 `heap tuned` 记 `thrifty=true`；只开 LW-42 那一行是改前的程序，没有这一格。
- 早一轮还量了两个都设（`MallocMaxMagazines=1` 也设）：空闲 4.7、说一轮 5.2、握手一次 5.3 MB，比只设前一个再少约 0.9 MB。

**几个会话同时说**（`load.py`：一个核心，K 个会话各起一个 `miyu ask` 一轮轮接着说，每轮回同上；核心的 CPU 时间是 `ps` 的前后差；三遍交替先后；数是三遍的中位数）

| K × 轮数 | 设法 | 总用时 | 核心 CPU | 每轮 p50 / p90 | 说完 5 秒后的占用 |
|---|---|---:|---:|---:|---:|
| 16 × 20 | 改前 | 0.79 s | 2.80 s | 27 / 40 ms | 347 MB |
| 16 × 20 | 只设 `MallocSpaceEfficient=1`（改后） | 0.86 s | 3.34 s | 29 / 44 ms | 17 MB |
| 16 × 20 | 两个都设 | 3.18 s | 32.9 s | 150 / 202 ms | 18 MB |
| 4 × 20 | 默认分配器 | 0.52 s | 1.04 s | 22 / 28 ms | 138 MB |
| 4 × 20 | 只设前一个 | 0.53 s | 1.14 s | 23 / 27 ms | 9.2 MB |
| 4 × 20 | 两个都设 | 0.66 s | 2.02 s | 30 / 39 ms | 7.5 MB |
| 1 × 40 | 默认分配器 | 0.64 s | 0.52 s | 15 / 18 ms | 130 MB |
| 1 × 40 | 只设前一个 | 0.67 s | 0.58 s | 15 / 18 ms | 6.5 MB |
| 1 × 40 | 两个都设 | 0.66 s | 0.57 s | 15 / 17 ms | 5.3 MB |

16 × 20 那两行（改前、改后）是最后一轮用改前、改后的程序量的；「两个都设」和 4 × 20、1 × 40 是改成只设前一个以前，用改后的程序换环境变量量的（「默认分配器」是设 `MallocSpaceEfficient=0`）。两个都设时核心的 CPU 时间随会话数涨得厉害，照协调人定的规则退成只设 `MallocSpaceEfficient=1`。
