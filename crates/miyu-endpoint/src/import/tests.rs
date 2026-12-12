//! 只读存档入口统一判（施工 SE-1 补）：直接照 `import::CHANGING` 和 `schedule.add` 逐个走完整连接层，
//! 顺序、后台两条路都用带计数的假斜杠命令和未载入断言守着：存档一律回 `archived` 且处理器一次都没被调到，
//! 普通会话照常走到处理器。

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use miyu_kernel::id::SessionId;
use miyu_session::testkit::{Play, Script};
use miyu_store::bundle::Marker;
use miyu_store::resources::ResourceRoot;
use miyu_tool::Catalog;

use super::CHANGING;
use crate::Core;
use crate::commands::{Call, Ran, Running, Said, Slash};
use crate::test_support::{resources, temp_root};

const TOKEN: &str = "token-import-tests";

/// 带计数的假斜杠命令：顺序（`later = false`）和后台（`later = true`）各登记一条。
struct ProbeCommand {
    name: &'static str,
    later: bool,
    hits: Arc<AtomicUsize>,
}

impl Slash for ProbeCommand {
    fn name(&self) -> &'static str {
        self.name
    }

    fn summary(&self) -> &'static str {
        "commands/summary/clear"
    }

    fn later(&self) -> bool {
        self.later
    }

    fn run<'a>(&'a self, _call: Call<'a>) -> Running<'a> {
        let hits = Arc::clone(&self.hits);
        Box::pin(async move {
            hits.fetch_add(1, Ordering::SeqCst);
            Ok(Ran {
                events: Vec::new(),
                said: Said::plain("commands/cleared"),
            })
        })
    }
}

struct Pipe {
    read: BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>,
    write: tokio::io::WriteHalf<tokio::io::DuplexStream>,
    _task: tokio::task::JoinHandle<()>,
}

impl Pipe {
    fn connect(core: Arc<Core>) -> Self {
        let (client, server) = tokio::io::duplex(64 * 1024);
        let task = tokio::spawn(crate::serve(server, core));
        let (read, write) = tokio::io::split(client);
        Self {
            read: BufReader::new(read),
            write,
            _task: task,
        }
    }

    async fn call(&mut self, id: &str, method: &str, params: Value) -> Value {
        let line = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        })
        .to_string();
        self.write
            .write_all(format!("{line}\n").as_bytes())
            .await
            .expect("写得进");
        self.write.flush().await.expect("冲得出");
        loop {
            let mut buf = String::new();
            let n = self.read.read_line(&mut buf).await.expect("读得出");
            assert!(n > 0, "连接提前断了");
            let value: Value = serde_json::from_str(&buf).expect("合 JSON");
            if value.get("id") == Some(&json!(id)) {
                return value;
            }
        }
    }

    async fn hello(&mut self) {
        let reply = self
            .call(
                "h1",
                "hello",
                json!({
                    "protocol": [1, 1],
                    "head": {"kind": "test", "version": "0.0.0"},
                    "locale": "zh-CN",
                    "caps": {"input": true},
                    "token": TOKEN,
                }),
            )
            .await;
        assert!(reply.get("error").is_none(), "{reply}");
    }
}

fn mark_archived(core: &Core, session: &SessionId) {
    let dir = core.root.session_dir(session);
    let marker = Marker {
        archive: true,
        miyu: String::new(),
        exported: String::new(),
    };
    let bytes = serde_json::to_vec(&marker).expect("写得出");
    std::fs::write(dir.join("imported.json"), bytes).expect("落得了盘");
}

/// 拒绝清单里的每个方法，不管走顺序还是后台，对只读存档都回 `archived` 且处理器一次都没被调到；
/// 普通会话照常走到处理器一次。
#[tokio::test]
async fn every_method_in_changing_list_is_refused_before_dispatch() {
    let (root, _dir) = temp_root("import-changing");
    miyu_session::testkit::install_sample_persona(&root);
    let sync_hits = Arc::new(AtomicUsize::new(0));
    let later_hits = Arc::new(AtomicUsize::new(0));
    let mut core = Core::new(
        root,
        ResourceRoot::at(resources()),
        Arc::new(Script::new([Play::Says("好。")])),
        Catalog::default(),
        None,
        TOKEN.to_string(),
    );
    core.commands.register(Arc::new(ProbeCommand {
        name: "probe-sync",
        later: false,
        hits: Arc::clone(&sync_hits),
    }));
    core.commands.register(Arc::new(ProbeCommand {
        name: "probe-later",
        later: true,
        hits: Arc::clone(&later_hits),
    }));
    let core = Arc::new(core);
    let mut client = Pipe::connect(Arc::clone(&core));
    client.hello().await;

    // 造两个会话：一个标成只读存档并从内存会话表移出，一个留作普通会话。
    let archived_str = client
        .call("c1", "session.create", json!({"cwd": "~"}))
        .await["result"]["session"]
        .as_str()
        .expect("造得出")
        .to_string();
    let archived_id = SessionId::parse(&archived_str).expect("合写法");
    let live_str = client
        .call("c2", "session.create", json!({"cwd": "~"}))
        .await["result"]["session"]
        .as_str()
        .expect("造得出")
        .to_string();
    core.sessions.forget(&archived_id).await;
    mark_archived(&core, &archived_id);
    assert!(core.sessions.loaded(&archived_id).await.is_none());

    // 逐个照 `CHANGING` 清单走完整连接层（`command.run` 顺序、后台各走一遍）。
    let mut cases: Vec<(&str, Value)> = Vec::new();
    for &method in CHANGING {
        match method {
            "command.run" => {
                cases.push((
                    method,
                    json!({"session": archived_str, "text": "/probe-sync"}),
                ));
                cases.push((
                    method,
                    json!({"session": archived_str, "text": "/probe-later"}),
                ));
            }
            "job.stop" => {
                cases.push((method, json!({"session": archived_str, "job": "j1"})));
            }
            _ => {
                cases.push((method, json!({"session": archived_str})));
            }
        }
    }
    cases.push((
        "schedule.add",
        json!({
            "target": {"session": archived_str},
            "when": {"every_seconds": 60},
            "prompt": "ping",
        }),
    ));

    for (n, (method, params)) in cases.into_iter().enumerate() {
        let reply = client.call(&format!("r{n}"), method, params).await;
        assert_eq!(
            reply["error"]["data"]["reason"],
            json!("archived"),
            "{method} 应回 archived，实际：{reply}"
        );
    }
    assert_eq!(
        sync_hits.load(Ordering::SeqCst),
        0,
        "顺序命令处理器不应被调到"
    );
    assert_eq!(
        later_hits.load(Ordering::SeqCst),
        0,
        "后台命令处理器不应被调到"
    );
    assert!(
        core.sessions.loaded(&archived_id).await.is_none(),
        "存档会话不应被任何处理器载入"
    );

    // 普通会话照常走到处理器一次。
    let ok_sync = client
        .call(
            "live-sync",
            "command.run",
            json!({"session": live_str, "text": "/probe-sync"}),
        )
        .await;
    assert!(ok_sync.get("error").is_none(), "{ok_sync}");
    assert_eq!(sync_hits.load(Ordering::SeqCst), 1);

    let ok_later = client
        .call(
            "live-later",
            "command.run",
            json!({"session": live_str, "text": "/probe-later"}),
        )
        .await;
    assert!(ok_later.get("error").is_none(), "{ok_later}");
    assert_eq!(later_hits.load(Ordering::SeqCst), 1);

    let ok_stop = client
        .call(
            "live-stop",
            "job.stop",
            json!({"session": live_str, "job": "j1"}),
        )
        .await;
    assert_eq!(
        ok_stop["error"]["data"]["reason"],
        json!("unknown_job"),
        "普通会话照常进 job.stop 处理器：{ok_stop}"
    );
}
