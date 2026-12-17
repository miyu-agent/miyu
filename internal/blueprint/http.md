## HTTP：发请求、读流

### 是什么

HTTP 执行器：照驱动编码好的请求体发一次请求，流式地读回来，边读边交给驱动的解码器，解出来的增量马上交出去。读到说完、出错、连接断了或者被叫停为止：不照对方安静多久判错，也没有总时限（施工 TO-2）。一次只发一回：重试、接着说是内核的事（`kernel/session.md`）；编码、解码、分类是驱动的事（`drivers/openai-chat.md`）。请求体是驱动编好的片段清单，边编边发（施工 V-38）：编好的字共享着送，图片、PDF 的 base64 发的时候才从 blob 一小块一小块地读出来编；HTTP 客户端原来自己做的两样重发（307、308 跳转，h2 上对方没处理就拒了的）照它原来的条件、次数在这里补回来。

### 在哪

| 代码 | 管什么 |
|---|---|
| `crates/miyu-http/src/lib.rs` | 对外的几样 |
| `crates/miyu-http/src/client.rs` | 客户端：TLS、`User-Agent`、连接超时、代理、关自动解压（W-7 补） |
| `crates/miyu-http/src/tls.rs`、`tls/deferred.rs` | 整个进程共用的 TLS 配置（施工 V-5 上）；证书第一次验对方的证书时才读、才造验证器（施工 V-33，`Deferred`） |
| `crates/miyu-http/src/system_roots.rs`（施工 LW-43） | 系统的根证书可以在子进程里读：交回的格式、起子进程、时限、读不成退回在进程里读；子进程那一头（`serve`）；`crates/miyu/src/system_roots.rs` 认子进程的参数、macOS 上进核心之前记下程序 |
| `crates/miyu-http/src/loopback.rs` | 地址是不是回环（施工 8-11 补）：纯逻辑，不碰网络 |
| `crates/miyu-http/src/guard.rs`、`proxy.rs` | 地址闸、这一跳走不走代理（施工 U23 下下从 `miyu-net` 挪下来，规矩见 `net.md`「怎么走」第 3 到 5 条）：替人上网的几处共用一份 |
| `crates/miyu-http/src/endpoint.rs` | 端点：地址、key（可以没有，施工 8-6）、另配的头；打印时藏起 key、地址只写主机名；取主机名，日志也用它 |
| `crates/miyu-http/src/send.rs` | 发一次：头、读流、出错、叫停、运行日志 |
| `crates/miyu-http/src/body.rs` | 请求体（施工 V-38）：片段清单造流、能从头再造；blob 在阻塞线程里一小块一小块读、编成 base64；哈希跟着送出去的字节算，没送完的算完 |
| `crates/miyu-http/src/body/batch.rs` | 请求体里有 blob 的那一截（施工 PF-1）：从第一段 blob 起剩下的在一个阻塞任务里生成出来，攒满 1 MiB 交一块 |
| `crates/miyu-http/src/resend.rs` | 发出去、等到响应头（施工 V-38）：跟 307、308，对方没处理就拒了的再发，条件、次数照 reqwest 0.12.28 原来的 |
| `crates/miyu-http/src/get.rs` | 一次 GET（施工 8-7）：拉供应商的模型列表（拉 models.dev 的目录施工 LW-39 起走下一行） |
| `crates/miyu-http/src/stream.rs` | 边收边读的一次 GET（施工 LW-39）：拉 models.dev 的目录，请求压缩、边收边解 |
| `crates/miyu-http/src/post.rs` | 一次 POST、整个读完（施工 R-5 补）：远程的 embedding。带着头和 JSON 的请求体，有总时限、大小上限，出错的说法同一次 GET（`Failed`：原话不带地址，回的不是 2xx 的带状态码、响应头、最多 64 KiB 的响应体） |
| `crates/miyu-http/src/testkit.rs` | 测试用的假服务器，`testkit` 开关打开才编进去 |
| `crates/miyu-session/src/route.rs`（和 `route/` 下的几份） | 用它的：会话请求模型的端口，取 blob、编码、发；等的基数 `IDLE` |
| `crates/miyu-core/src/models.rs` | 造客户端和端点 |

### 对外的样子

| 名字 | 是什么 |
|---|---|
| `client(Proxy)` | 造一个客户端（`Client`，就是 reqwest 的）；造不出来交回 reqwest 的错 |
| `fetcher(Proxy)` | 造一个 GET 用的客户端（施工 8-7）：同上，连接超时 10 秒 |
| `is_loopback_host(host)` | 主机名是不是回环（施工 8-11 补）：`localhost`（大小写不论）、`*.localhost`，或者回环的 IP（`127.0.0.0/8`、`::1`，IPv4 映射的也算） |
| `is_loopback_url(url)` | 地址的主机是不是回环（施工 8-11 补）；读不出主机名的当不是 |
| `Get` | 一次 GET 要的（施工 8-7）：`client`、`url`、`headers`（认证头这些，照先后）、`etag`（上次的 `ETag`，带上了发 `If-None-Match`）、`timeout`（整个最多多久）、`limit`（响应体最多多少字节） |
| `get(Get) -> Result<Got, String>` | GET 一次，整个读完（施工 8-7）。`Got::Body { bytes, etag }`：2xx；`Got::NotModified`：304。出错交回英文的一句：`HTTP <状态>`、`body over <N> bytes`、`timed out after <秒> seconds`、头写不进（只报头的名字）、连不上（reqwest 的错去掉地址再接起来） |
| `get_streamed(Get, read) -> Result<Streamed<T>, String>` | 边收边读的一次 GET（施工 LW-39）：请求带 `Accept-Encoding: gzip`（只有这一处带），回的 `Content-Encoding` 是 `gzip` 的边收边解（`flate2`），没写、写 `identity` 的照原样，别的报 `content encoding is not gzip`。正文经通道一块块交给阻塞线程里的 `read`（最多压 8 块，读得慢收的一方等着），`read` 读出什么交回什么（`Streamed::Read { value, etag }`；304 是 `Streamed::NotModified`）。`limit` 收到的、解开的各数一遍：`body over <N> bytes`、`body over <N> bytes once decompressed`。收的一方断了、超了上限的照收的一方的原话，不然照 `read` 交回的；时限、头、原话不带地址同 `get` |
| `Proxy` | `FromEnvironment`：照环境变量走代理，平时用；`Off`：不走代理，测试连本机的假服务器用 |
| `Endpoint::new(base_url, key)` | 发给谁：地址（例如 `https://api.deepseek.com`，路径由驱动接在后面）、key |
| `Endpoint::keyless(base_url)` | 只有地址、没有 key 的（本机的服务，施工 8-6）：不带认证头 |
| `Endpoint::with_header(名字, 值)` | 另配一个头，照先后 |
| `Attempt` | 发一次要的：`client`、`endpoint`、`driver`（`Driver`）、`body`（`Body`：驱动编好的片段清单，和 blob 从哪里读）、`path`（编码交回的 `Encoded.path`）、`idle`（有限地等的那两处的基数：说完以后再等的那一截、读出错的响应体时每一片；施工 TO-2 起不再拿它判卡住） |
| `Body::new(片段清单, BlobSource)` | 请求体（施工 V-38）；没有 blob 的片段清单、整份的字节可以直接 `into()` |
| `BlobSource` | 发的时候从哪里读 blob：`open(哈希, 从第几个字节起)`，在阻塞线程里调；核心照数据根里的 blob 读（`Blobs::open_at`） |
| `send(Attempt, cancel, on) -> Outcome` | 发一次；`cancel` 是一个 future，一完成就停；`on` 收一路上交出来的 `Progress` |
| `Progress` | `Sent { request, at }`：发出去了，`request` 是请求字节的内容哈希，`at` 是交给网络的那一刻（造不出请求的是报的那一刻）；`Delta(增量)` |
| `Outcome` | `Ended { usage, error }`：说完了或者出错了，`error` 是驱动的 `Classified`（分类、原话、要等多久）；`Cancelled`：被叫停了 |

| 常量 | 值 | 在哪 |
|---|---|---|
| 连接超时 `CONNECT_TIMEOUT` | 30 秒 | `client.rs` |
| GET 的连接超时 `FETCH_CONNECT_TIMEOUT` | 10 秒（`models.md`「怎么走」第二条第 3、10 条） | `client.rs` |
| 出错时读的响应体上限 `ERROR_BODY_LIMIT` | 64 KiB | `send.rs` |
| TCP 保活 `KEEPALIVE_IDLE`、`KEEPALIVE_INTERVAL`、`KEEPALIVE_RETRIES` | 闲 30 秒开始探、每 15 秒一次、连着 4 次没回音算断（施工 TO-2） | `client.rs` |
| 说完以后再等的那一截 `FINISHED_GRACE` | 10 秒，`idle` 短的取它的十分之一 | `send.rs` |
| 等的基数 `IDLE` | 180 秒：只定上面那一截和读出错的响应体时每一片等多久 | `crates/miyu-session/src/route.rs` |

### 怎么走

**客户端**

1. 一个核心一个（`crates/miyu-core/src/models.rs` 造一次），各会话拿它的克隆，连接池里的连接跨请求复用。照环境变量走代理的、不走代理的各造一个（`FromEnvironment`、`Off`，POST、GET 各一对），核心起来时一起造好，不每次请求新造。
2. TLS 用 rustls，根证书认两份：系统里装的、webpki 自带的。不用 OpenSSL。reqwest 编进了 HTTP/2。**一个进程只读一次证书**（施工 V-5 上）：`miyu_http::tls()` 第一次叫时读系统证书、拼好 TLS 配置（协议 TLS 1.2、1.3，ALPN 先 `h2` 后 `http/1.1`），以后每次交一份克隆；造客户端一律 `use_preconfigured_tls(tls())`，`miyu-net` 也用它。以前每造一个客户端就重读一遍系统证书（一千多个文件，十几毫秒），核心起来要造四个。**证书用到才读**（施工 V-33）：`tls()` 拼配置时不读证书，验证器换成 `tls/deferred.rs` 的 `Deferred`，第一次要验对方的证书时才读证书、造 rustls 自己的 `WebPkiServerVerifier`（参数和 `with_root_certificates` 造的一样：不给吊销列表），以后每一次原样交给它；几个连接同时第一次验的只造一次。只推迟、不改怎么验：证书链、主机名、有效期、签名全是那个验证器验的；不用造就答得出来的只有「支持哪些签名算法」，答的是密码学实现自带的同一张表。核心起来时不再先读（原来另起一个线程先叫一次）：起来时造好几个客户端（模型请求、拉列表、汇率、更新目录），一回一次网都不上的核心原来也要读三百多个文件、常驻约 100 KB 的证书库。第一次连对方时多花读证书的几毫秒，和一次网络往返比不显。用的是 rustls 的 `dangerous()` 接口（换验证器只有这一条路），2026-11-02 项目主人批。**macOS 上的核心在子进程里读**（施工 LW-43，`system_roots.rs`）：macOS 上读的是钥匙串里的信任设置（Security 框架），在进程里读一次会留下约 4 MB 还不回去的内存（LiteMiyu2 KC-1 在 Mac Studio 上量的），核心常驻，一直背着。所以核心进来之前记下自己这个程序（`system_roots::install`，只在 macOS 上），读系统的根证书时起 `miyu __system-roots`：它调同一个 `load_native_certs`，同一个用户、同一份环境（`SSL_CERT_FILE`、`SSL_CERT_DIR` 照它的规矩认），读到的一样，经标准输出交回：头一行 `miyu-system-roots 1`，接着每张四个字节的长度（大端）加证书，长度 0 收尾；至多 4096 张、每张 64 KiB、一共 8 MiB。起不来、退出码不是 0、5 秒没读完（到点杀掉）、超了上限、头一行对不上、截断、收尾以后还有字节的，记一行 `WARN`、退回在进程里读。别的平台、别的进程（一下就完的命令、测试）照旧在进程里读：读的是几个文件，没有要省的。
3. `User-Agent` 是 `miyu/<版本>`，版本是这个包的版本号。
4. 连上一个地址最多等 30 秒，连不上是可重试的错。**TCP 保活**（施工 TO-2，2026-12-07 项目主人定）：连接闲了 30 秒开始探，每 15 秒探一次，连着 4 次没回音算断（约 90 秒；`tcp_keepalive`、`tcp_keepalive_interval`、`tcp_keepalive_retries`，走代理的保的是到代理的那一段）。请求模型不照对方安静多久判错（「发一次」第 4、6 条），连接还在不在只认这一层：对方的机器没了、网络断了，读的那一头出错，照「连接断了」收。
5. `FromEnvironment` 照环境变量 `HTTPS_PROXY`、`HTTP_PROXY`、`ALL_PROXY`、`NO_PROXY`（小写的也认），这是 reqwest 的默认做法；不读 Windows、macOS 的系统代理设置。`Off` 一概不走代理。**地址落在本机的一律直连**（施工 8-11 补）：照 `is_loopback_url` 判，不管 `FromEnvironment` 还是 `Off`，主机是 `localhost`（大小写不论）、`*.localhost`，或者是回环的 IP（`127.0.0.0/8`、`::1`，IPv4 映射的也算）的都不走代理——环境变量里的代理不会自动放行回环地址，`NO_PROXY` 没写回环地址的机器探不到本机的服务。挑哪个客户端（照环境变量的、不走代理的）由上一层照每次请求的地址选（`miyu-session` 的 `ModelData::fetcher_for`、`Routes::client`/`Routes::direct`），`miyu-http` 本身不挑，只给判断的方法（`is_loopback_host`、`is_loopback_url`）。不改 `NO_PROXY` 的读法，也不读系统的代理设置。
6. 链接卡片（`miyu-net`，施工 W-7）另有自己的客户端，不经 `miyu-http`：每一跳先过地址闸；不走代理的钉住本机解析好的地址，走代理的先在本机解析一遍过闸再交给代理；走不走代理照同一套环境变量，判法也是 reqwest 用的那一份（`hyper-util` 的 `Matcher`）。见 `net.md`「怎么走」第 3、5 条。
7. **不自动解压**（W-7 补）：`miyu-net` 开了 reqwest 的 `gzip`、`brotli`、`deflate`、`zstd` 这几个特性，让 B 站这类不管请求带不带 `Accept-Encoding` 都压着发页面的站也能解开。cargo 的特性是整个工作区合起来的——这几个特性一开，`miyu-http` 的客户端也会被动跟着编进去。为了请求模型那条路一个字节不变（不多带 `Accept-Encoding`、不自动解压），`client.rs`「照连接的时限造」里明确调用 `no_gzip()`、`no_brotli()`、`no_deflate()`、`no_zstd()` 四个方法关掉——这几个方法 reqwest 不管对应特性开没开都存在，就是为了防着被别的包带起来这种情况。改完用请求形状探针确认字节零变化。拉 models.dev 的目录要压缩（施工 LW-39）也不开它们：`get_streamed` 自己在那一次请求上带 `Accept-Encoding: gzip`、自己解，客户端照旧关着。

**发一次**

1. 地址是 `base_url` 去掉末尾的 `/`，接上 `path`：地址后面多写了斜杠，也不会成两个。
2. `POST`，请求体是驱动编好的片段清单拼起来的字节，一个字节不改，`Content-Length` 照片段清单算（施工 V-38 以前是整份的字节，长短一样）。头照这个先后加：
   - 认证头：有 key 的，照驱动交回的（`Driver::auth(key)`，施工 8-6：`openai-chat` 是 `Authorization: Bearer <key>`；施工 8-12：`anthropic` 是 `x-api-key: <key>`、`anthropic-version: 2023-06-01`，照这个先后，`drivers/anthropic.md`）；没有 key 的不带。头的值写得不对的，不发，出错 `other`，原话只说是认证头。
   - `Content-Type: application/json`
   - `Accept: text/event-stream`
   - 端点另配的头，照先后；和上面同名的，换掉上面那个，不是再加一个（施工 4-9 再补三下）。名字、值写得不对的，不发，出错 `other`（下面「出错」）。值是路由照档案的模板换好的（施工 8-14，`models.md`「怎么走」第一条第 4 条），这里不认模板。
   - `User-Agent` 由客户端带上。
3. 造请求、真的发，`Sent` 在任何增量之前报，带上请求字节的 SHA-256 和交给网络的那一刻：连不上的、造不出请求的（地址、另配的头写得不对）、发的时候被叫停的也报过，`model.called` 里照样有发给了谁、请求的哈希。响应头回来（或者出错、叫停）以后才报，不挡在请求上线前面（施工 PERF-1）；`provider.test` 量到第一个字多久照 `at` 算。
   - **边编边发**（施工 V-38，`body.rs`）：片段清单照先后一段段交给 HTTP 客户端。编好的字照原样交，共享着、不拷；碰到第一段 blob，从这一段起剩下的全部交给一个阻塞任务生成（施工 PF-1，`batch.rs`）：blob 一次读 48 KiB（3 的倍数，编出来正好 64 KiB）、编成 base64，字照拷，攒满 1 MiB 交过来一块（最多压一块），比 1 MiB 还大的一段字不拷、照原样交；送完就扔：一张大图的原图和 base64 都不在内存里整份出现，手里最多是压着的一块、正在攒的一块、客户端正在写的一块。为什么攒：原来一段 blob 一个阻塞任务、64 KiB 交一块，2 MB、夹着二十来张小图的请求体要交七八十块，每一块都要阻塞线程和运行时的线程互相叫醒一次，CPU 被抢时每叫醒一次都要重新排队（bm 2026-11-13 压测：收齐一个请求体中位 307 ms、1.6 s、3.0 s，不压时 4 ms）。blob 读出来比编码时量的短了、长了、读不了：请求体出错，请求断掉，照「发不出去」分类。
   - 哈希跟着交出去的字节一路算（几条流共用一份，重放的从算过的地方接着算）。对方没等送完就回了响应头（401、413 这类）、被叫停、造不出请求的：剩下的照样生成出来算完（要读 blob 的在阻塞线程里），不往外送；剩下的读不出来的，照生成出来的那些算（请求本来也已经出错了）。
   - `Sent` 报完，手里的请求体放掉：还在送的那一条流送完放；等模型回答时手里不留整份请求。
   - **重发**（施工 V-38，`resend.rs`）：请求体是流，reqwest 自己那两样重发拿不到请求体了（它只重放整份在内存里的），照 reqwest 0.12.28 原来的条件、次数补回来，每一次从同一份片段清单从头造：
     - 307、308：`Location` 照当前的地址解析，解析不了的照原样交回这个 3xx；最多跟 10 次，第 11 次报 `error following redirect: too many redirects`（同 reqwest）；方法、请求体不变；头从原来的那一份起，跨过主机（主机名、端口或协议不一样；跨过一次，后面每一跳都算，施工 AU-003）的去掉 `Authorization`、`Cookie`、`Cookie2`、`Proxy-Authorization`、`WWW-Authenticate`，再去掉标了敏感的头（造请求时标：驱动给的认证头里值带着 key 的，`anthropic-version` 这类照带；端点另配的头一律标。Anthropic 的 `x-api-key` 不在 reqwest 那几样里），带上 `Referer`（上一个地址去掉用户名、密码、`#` 后面的；https 跳到 http 的不带）；地址不是 http、https 的，reqwest 当场报造不出请求。301、302、303 不用请求体（POST 改成不带请求体的 GET），reqwest 照旧自己跟，一跳里它自己的十次和这里的十次分开数。
     - 对方没处理就拒了：h2 上对方发来 `REFUSED_STREAM` 的重置，或者 `NO_ERROR` 的 `GOAWAY`（这个流在对方说的最后一个之后），立刻再发，一跳最多再发 2 次（reqwest 默认的 `retry`：`ProtocolNacks`、每个请求最多 2 次、没有预算）。HTTP/1 的连接在写请求之前就断了的，hyper 自己拿着没动过的请求换连接重发，照旧。
     - 整个这一步（几跳、几次重发）不限时，同下一条。
4. 等响应头：不限时（施工 TO-2：原来最多等 `idle`，过了算空闲超时）。模型想很久才开口、中转站攒着整段才回的都照等；连接断了照「发不出去」，人要停的照叫停（第 8 条）。
   - 地址写得不对（造不出请求）：出错 `other`，不重试（施工 4-9 再补三下：原来交给驱动分类，落成 `retryable`，白等 5 次）。
   - 发不出去（连不上、域名解析、TLS）：没有状态，交给驱动分类，响应体是 reqwest 的错连同它的来由，一层层用 `: ` 接起来。
   - reqwest 的错先去掉地址再写进原话，这里、下面读到一半断了的都是（施工 4-9 再补三下：原来带着整个地址，有的供应商把 key 放在地址里，原话又记进 `model.called`）。
5. 不是 2xx 的：一片片读响应体，每一片最多等 `idle`；读到 64 KiB、读完、读出错、等超时，就不读了，截到 64 KiB。连同状态、响应头（不是 UTF-8 的值，坏字节换掉）交给驱动分类。
6. 2xx 的：一片片读，没说完的一直等下一片（施工 TO-2，2026-12-07 项目主人定：原来「最近一次解出增量以后过了 `idle`」算空闲超时、`stalled`，整次请求另有 `idle` 的 10 倍的总时限；有的中转站把模型慢慢准备的一大段——例如很长的编辑——攒齐了才发，中间几分钟什么都不发、或者只发保活注释，被判成卡住丢掉重来）。对方多久不出新的内容、只发保活注释的都照等，连接断了读的那一头出错（客户端第 4 条的 TCP 保活），人要停的照叫停：
   - 读到一片，交给解码器，解出来的增量一条条交给 `on`；解码器说不用再读了（见到 `[DONE]` 或者出了错），停。
   - 读完了，停。
   - 读出错（读到一半断了），记下来由，停。
   - 解码器说 `finish_reason` 已经到了的（只差 `[DONE]`），从最近一次解出增量起最多再等 `FINISHED_GRACE`（10 秒，`idle` 短的取它的十分之一，施工 YC-8），等过了当说完了，照第 7 条收尾（施工 4-9 再补三下）。这是唯一有限地等的地方，等过了不算错。
7. 停下以后解码器收尾（它知道说没说完）：
   - 它说是 `retryable` 的、又是读到一半断了的，原话换成「连接断了：<来由>」。
   - 说完了才断的，算说完了。
   - 正常说完的，收尾交回的增量（流完了才冲刷出来的那一条解出的、收块的 `End`）也交给 `on`；出了错的，一条都不交。
   - 交回用量和出错；流里报的错，带着解码器留下的要等多久（施工 4-9 再补三下）。
8. **叫停**：发请求、等响应头、读每一片的时候，`cancel` 一完成（先看它，再看别的），马上交回 `Cancelled`，丢掉连接，不再交出任何东西（`Sent` 照第 3 条报过）。
9. 一次只发一回：怎么收场都交回去，不自己重试（第 3 条的跳转、对方没处理的重发是 HTTP 客户端原来自己做的，施工 V-38 照旧做，不算）。

**会话怎么用它**（`crates/miyu-session/src/route.rs`、`route/send.rs`，施工 8-6 起每个会话一个路由：发给哪一家、带哪个 key 照配置挑，`session/actor.md` 第 8 条）

1. 每次请求派一个任务，不占会话的 actor；任务带着会话的 span，这里的日志行跟着写上会话编号。
2. 请求里引用的图片、文件 blob 存处里没有的，先换成一句话（施工 BL-1，`session/actor.md`「8. 经路由请求」第 8 款）。照驱动列的清单，在阻塞线程里取 blob：照字放进消息的文件（`Driver::blobs_whole`）取整份的字节；照原样发的图片、PDF 只核对、量大小（`Blobs::check`），发的时候再读（施工 V-38）。取不出来的（坏了、读不了，换过以后又没了的）不交。清单是空的（多数请求）不跳阻塞线程（施工 PERF-1：两核的机器上那一跳偶尔要等一两毫秒，正落在投影里）。
3. 编码成片段清单（`Driver::fragments`）。缺了 blob 的（有、却读不了的）：不发、不报 `Sent`，当场说完，分类 `other`，原话「编码要用的 blob <哈希> 取不出来」。编完，交进来的请求（主请求的那一份）、取来的字节当场放掉；旁路请求、一次性的入口换人还要再发，借着请求，每发一次重新编。发的时候 blob 照 `Blobs::open_at` 读：编码前核对过、没变过的直接读，变过的先整份核对。
4. 发：`idle` 是 180 秒（只定说完以后那一截、读出错的响应体，不判卡住）；`Sent` 报给内核「发出去了」，带上端点、模型、哈希；增量一条条报；`Ended` 报用量、出错，出错里的要等多久交给内核（`kernel/session.md`：要等超过 2 分钟的不等，这一轮以出错结束）；`Cancelled` 什么都不报。

### 出错

| 什么时候 | 分类 | 原话 |
|---|---|---|
| 地址、另配的头写得不对 | `other`，不重试 | `地址或者头写得不对：<原话>`：地址的是 reqwest 的错连同来由，头的是头的名字和哪里不对，不写值（值也可能是密钥） |
| 对方的证书没有通过校验（施工 TLS-1） | `other`，不重试 | `证书不被信任：<原话>`。原话是 reqwest 的错连同来由，不带地址。判断的依据是错误的来由里有 rustls 的 `InvalidCertificate`：签发者不被信任、证书过期、主机名不符都属于这一种。因为重新连接的结果不会改变，所以当场报错；连接被拒绝、DNS 失败等其他失败仍然交给驱动分类 |
| 发不出去 | 驱动分，没有状态：多半是 `retryable` | reqwest 的错连同来由，不带地址 |
| 不是 2xx | 驱动分 | `HTTP <状态>: <原话>`（`drivers/openai-chat.md`） |
| 读到一半断了、没说完 | `retryable` | `连接断了：<来由>`，不带地址 |
| 流里报的错、流坏了 | 解码器分 | 见 `drivers/openai-chat.md` |

原话给查问题的人看，记进 `model.called`，不进上下文，也不进运行日志。

### 运行日志

来源 `miyu::http`（日志里写成 `http`），`DEBUG` 级，每次发两行：

| 行 | 什么时候 | 键 |
|---|---|---|
| `sent` | 开始发之前 | `host`、`bytes`（请求多少字节） |
| `ended` | 正常说完 | `host`、`status`、`took_ms` |
| `failed` | 出错 | `host`、`status`（收到了响应头才有）、`class`、`retry_after_ms`（有才写）、`took_ms` |
| `cancelled` | 被叫停 | `host`、`took_ms` |

- 系统的根证书在子进程里没读成、退回在进程里读的（施工 LW-43），记一行 `WARN system roots read here error=<为什么>`：起不来、读不了的带系统的原话，别的是 `exited: <退出码>`、`timed out after 5 seconds`、`over 8388608 bytes`、`bad output: <哪里不对>`。
- `host` 是 `base_url` 里的主机名，读不出来写 `?`。用时从开始发算起，毫秒的整数。
- 不写：key、请求体、回复里的字、地址的路径和参数（有的供应商把 key 放在地址里）、出错的原话（可能回显请求里的字）。
- 在会话里发的，行上带着会话编号。一行怎么排见 `log.md`：

```text
2026-09-27 21:03:18.411 DEBUG http     0199d1e6-3b7a-7c41-8e5d-2f6b4c9f02a3 sent host=api.deepseek.com bytes=5120
2026-09-27 21:03:20.104 DEBUG http     0199d1e6-3b7a-7c41-8e5d-2f6b4c9f02a3 ended host=api.deepseek.com status=200 took_ms=1693
```

**端点打印出来**（`{:?}`）：`base_url` 只写主机名（路径和参数里可能有 key，施工 4-9 再补三下），key 写成 `***`，另配的头只写名字，值不写。

### 守着它的

| 测试 | 守哪几条 |
|---|---|
| `crates/miyu-http/tests/untrusted.rs` | 本机起一个用自签名测试证书做 TLS 握手的服务器：发一次请求，结果是 `other`，原话以「证书不被信任：」开头、带 rustls 的原话、不带地址和密钥，服务器只看到一次握手（施工 TLS-1） |
| `crates/miyu-http/tests/send.rs` | 先报 `Sent`、增量和直接解码一样；`Sent` 的时刻是交给网络的那一刻，不是响应头回来的那一刻（施工 PERF-1，假服务器压着响应头）；发出去的方法、路径（多一个斜杠不成两个）、四个头、另配的头、请求体一字不差；不带 `Accept-Encoding`（W-7 补：`miyu-net` 开的 gzip/brotli/deflate/zstd 不该带出来）；见到 `[DONE]` 就停；HTTP 出错交给分类、要等多久、HTTP 状态码（施工 3-5 三补）；说到一半停住比 `idle` 长得多、之后接着说完的照常收完，增量一条不少（施工 TO-2，原来空闲超时）；`finish_reason` 到了只差 `[DONE]` 时停住，算说完；另配的头换掉同名的；地址、头写坏了是 `other`；流里限速带着要等多久、没有 HTTP 状态码；叫停马上停、连接断开；没人听是 `retryable`，原话里没有地址，没有 HTTP 状态码；说到一半断开是 `retryable`；声明了长度没写够是「连接断了：」；打印端点只写主机名，不漏 key 和头的值 |
| `crates/miyu-http/tests/resend.rs`（施工 V-38） | 307、308 带着整份请求体跟过去，同一主机照带认证头、带 `Referer`，跨了主机（端口不一样）去掉 `Authorization`，第 11 次报 reqwest 那句原话；303 照旧由 reqwest 改成不带请求体的 GET；h2 上 `REFUSED_STREAM`、`NO_ERROR` 的 `GOAWAY` 立刻再发、最多再发 2 次、最后一回收到整份，三次都拒的放弃；请求体还没送完就回 401 的，对方只收到一部分、`Sent` 的哈希照样是整份的；对照：reqwest 自己拿着整份请求体时条件、次数一样（升级改了这里先红） |
| `crates/miyu-http/tests/resend.rs`（施工 AU-003）、`src/resend/tests.rs` | 跨了主机，Anthropic 的 `x-api-key`、端点另配的头都不带，不是密钥的照带；A → B → B 的第二跳照样不带（原来又装回去）；同一个端口换了协议算跨了主机；去掉标了敏感的和 reqwest 那几样，别的照留 |
| `crates/miyu-http/tests/responses_idle.rs`（施工 AU-013、TO-2） | Responses 的工具调用开了头以后先停 1 秒（比 `idle` 长得多），参数再一片片来：照常收完，参数照整段交（原来 `stalled`） |
| `crates/miyu-http/src/body/tests.rs`（源码里的单元测试，施工 V-38） | 同一份片段清单造两条流，字节一样、和整份编的一样、`Content-Length` 一样；送了 0～3 块就停的、两条流送到不同地方的，哈希都是整份的，还在送的那一条照样送完；blob 读出来短了、没有、没有读 blob 的地方的，流出错；夹着 24 张小图的 2 MB 请求体交给客户端的块数照 1 MiB 一块算、字节和整份编的一样（施工 PF-1，原来交 98 块） |
| `crates/miyu-http/src/body/tests/measure.rs`（量尺，施工 PF-1，`#[ignore]`） | 挤在两个核上、进程里烧几条线程时，发那个 2 MB 请求体到对方收齐多久、交了几块、停下等了几回；只量不断言 |
| `crates/miyu-http/tests/reply_measure.rs`（量尺，施工 PF-2，`#[ignore]`） | 照压测的假模型回 6 帧、一帧一次写，挤在两个核上时：对方收齐请求体到交出 `Sent`、对方写完到 `send` 收场、到另一个任务收到各多久；可以另起忙着的任务；只量不断言 |
| `crates/miyu-http/tests/send_limits.rs`（施工 TO-2） | 只发保活注释一阵、一个字节都不发一阵、压着响应头一阵（都比 `idle` 长得多）以后接着来内容的，照常说完；内容一直在来、比原来的总时限（`idle` 的 10 倍）长的照常说完；只差 `[DONE]` 停住的不等满 `idle`（施工 YC-8） |
| `crates/miyu-http/tests/auth.rs`（施工 8-6） | 认证头照驱动：`openai-chat` 带 `Bearer`，带 `x-api-key` 的驱动不带 `Authorization`；没有 key 的端点一个认证头都不带；打印端点不漏 key |
| `crates/miyu-http/tests/stream.rs`（施工 LW-39） | 请求带 `Accept-Encoding: gzip`、解开一字不差、后一半还没到就开始读；不写的照原样、304；两种上限、别的写法、坏的压缩、半路断了、不是 2xx、超时，原话里没有地址 |
| `crates/miyu-http/tests/get.rs`（施工 8-7） | 带头、带 `If-None-Match`、交回 `ETag`；304；不是 2xx 的、超过上限的、超时的各说一句；连不上的原话里没有地址和 key；`fetcher()` 也不带 `Accept-Encoding`（W-7 补） |
| `crates/miyu-http/tests/log.rs` | 说完、限速、连不上、地址读不出主机名、叫停，各记哪两行；key、请求体和回复里的字、路径和参数、出错的原话一个字都不记 |
| `crates/miyu-http/src/loopback.rs`（源码里的单元测试，施工 8-11 补） | 认回环：`127.0.0.1`、`127.1.2.3`、`localhost`（大小写不论）、`foo.localhost`、`[::1]`、`[::ffff:127.0.0.1]`（带不带方括号都认）；不认：`10.0.0.1`、`example.com`、`localhost.example.com`；`is_loopback_url` 照地址的主机判、读不出主机名的当不是 |
| `crates/miyu-http/src/tls.rs`、`tls/deferred/tests.rs`（源码里的单元测试，施工 V-33） | 拼配置、造客户端一张证书都不读，每一份都先说 `h2`；第一次验证书时才造验证器、只造一次，问支持哪些算法不造；每一样答的（几张真证书、读不懂的、空的，几个主机名，带不带中间证书、OCSP）和直接造的 `WebPkiServerVerifier` 逐字一样；另有一条要连外网、门禁不跑的：正常的站连得上，过期的、主机名不对的、自签的、来历不明的根签的被拒 |
| `crates/miyu-http/src/system_roots/tests.rs`（施工 LW-43） | 交回的格式来回一样（带中文、零字节的），空的那一张跳过；版本对不上、截断、收尾以后还有字节、一张超过 64 KiB、超过 4096 张的不认，正好 4096 张的认；假的子进程（`cat`、`sh`、`yes`、`sleep`）好的读得回来，起不来、退出码不是 0、乱写、写个没完都报原因，睡着不写的、关了输出不退的到点杀掉、当场回 |
| `crates/miyu/tests/system_roots.rs`（施工 LW-43） | 真的 `miyu __system-roots`：照常的环境下（去掉 `SSL_CERT_FILE`、`SSL_CERT_DIR`：cargo 会给它起的进程设上前一个）交回的和在进程里读的（测试程序另起一份读）是同样的几张，排好再比（macOS 上读的是钥匙串，每次的先后不一样；人加的 CA 也在里面）；`SSL_CERT_FILE` 指一张自签的测试证书时交回的正好是那一张；起不来的、不认这个参数的报原因 |
| `crates/miyu-session/tests/http.rs` | 经驱动和 HTTP 请求一次；限速了等够再请求，日志里的出错带着 429；打断了断开连接；缺 blob 出错、不发；断了走接着写的路径；回完头停 1 秒（比 `idle` 长）的照等、不重来（施工 TO-2）；图片照字节发出去 |
| `crates/miyu-session/tests/http_log.rs` | HTTP 的两行带上会话编号 |
| `crates/miyu/tests/no_proxy.rs`（施工 8-11 补） | 真的核心：代理的环境变量指到一台没人听的本机端口，供应商的地址是本机回环上的假服务器——列模型、发一次请求、`provider.test` 照样连得上；供应商的地址不是回环的，代理的环境变量指到一台记请求的假代理，列模型、发请求都经它转发 |

### 出处

- `05-内核接口.md` 第七节「HTTP 执行器」：发、读、出错、打断、一次只发一回、缺 blob、连接复用、密钥不进日志。
- 施工 V-38：请求体边编边发，reqwest 原来的两样重发照它补回来（施工单 `V-38-请求体边编边发.md`）。
- 施工 PF-1：有 blob 的那一截攒成 1 MiB 一块交，CPU 被抢时不再一块一排队（施工单 `PF-1-被抢CPU时每一步偏长.md`）。
- 施工 PF-2：CPU 被抢时核心晚知道收完，查下来是回复到了以后线程排上 CPU 的那一下，这一路没有可省的跳（施工单 `PF-2-核心晚知道发完收完.md`）。
- `15-模型与供应商.md` 第五节：原来空闲超时的基数 180 秒、照思考强度放大（施工 8-18）；2026-12-07 项目主人定（施工 TO-2）：不照安静多久判错，只认连接真断（TCP 保活），总时限去掉。
- `28-运行日志.md` 第二节（一行怎么写）、第四节（写什么，不写什么）。
- `07-存储.md` 第九节：密钥永远不进日志。

### 还没有的

- 等第一个字的时候定时给头发心跳（同上；`03-事件模型.md` 第五节 `status` 那一格）。
- 连接预热（`15-模型与供应商.md` 第五节）。
- 子进程的传输：借用 agent CLI 的订阅（`05-内核接口.md` 第七节 `transport`）。
- 出错换 key、换端点：8-9。
- 一次 GET 不记运行日志：用它的一方（读目录、拉列表）照结果记。
