//! 只读存档入口统一判（施工 SE-1 补，施工 ARC-2 改）：直接照 `import::CHANGING` 和 `schedule.add` 逐个走，顺序、后台两条路都用
//! 带计数的假斜杠命令和未载入断言守着。人接着聊的先转成普通会话再走到处理器；人调别的、扩展调的一律回 `archived`，处理器一次都没
//! 被调到，会话还是存档；普通会话照常走到处理器。

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use miyu_kernel::id::{CommandId, SessionId};
use miyu_session::testkit::{Play, Script};
use miyu_store::bundle::{self, Marker};
use miyu_store::resources::ResourceRoot;
use miyu_tool::Catalog;

use super::{CHANGING, refused};
use crate::Core;
use crate::commands::{Call, Ran, Running, Said, Slash};
use crate::hello::Caller;
use crate::reverse::Peer;
use crate::test_support::{resources, temp_root};
use crate::wire::Request;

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
        ..Marker::default()
    };
    let bytes = serde_json::to_vec(&marker).expect("写得出");
    std::fs::write(dir.join("imported.json"), bytes).expect("落得了盘");
}

/// 人的头调了照旧拒的：存档里没有正在进行的东西。`CHANGING` 里别的都先转。
const REFUSED_TO_PEOPLE: [&str; 6] = [
    "session.interrupt",
    "session.withdraw",
    "session.respond",
    "session.answer",
    "session.set_state",
    "job.stop",
];

/// 登记了两条带计数的假命令的核心：`/probe-sync` 按顺序答、`/probe-later` 在后台答。
fn probed(root: miyu_store::root::DataRoot) -> (Arc<Core>, [Arc<AtomicUsize>; 2]) {
    miyu_session::testkit::install_sample_persona(&root);
    let hits = [Arc::default(), Arc::default()];
    let mut core = Core::new(
        root,
        ResourceRoot::at(resources()),
        Arc::new(Script::new([Play::Says("好。")])),
        Catalog::default(),
        None,
        TOKEN.to_string(),
    );
    for (name, later, hits) in [
        ("probe-sync", false, &hits[0]),
        ("probe-later", true, &hits[1]),
    ] {
        core.commands.register(Arc::new(ProbeCommand {
            name,
            later,
            hits: Arc::clone(hits),
        }));
    }
    (Arc::new(core), hits)
}

/// 造一个会话；要存档的标上，并从内存会话表移出。
async fn made(core: &Core, client: &mut Pipe, id: &str, archive: bool) -> SessionId {
    let reply = client.call(id, "session.create", json!({"cwd": "~"})).await;
    let session = reply["result"]["session"].as_str().expect("造得出");
    let session = SessionId::parse(session).expect("合写法");
    if archive {
        core.sessions.forget(&session).await;
        mark_archived(core, &session);
        assert!(core.sessions.loaded(&session).await.is_none());
    }
    session
}

fn is_archived(core: &Core, session: &SessionId) -> bool {
    bundle::archived(&core.root.session_dir(session))
}

/// 清单里的每个方法加 `schedule.add`，参数都是读得成的。
fn cases(session: &SessionId) -> Vec<(&'static str, Value)> {
    let mut cases: Vec<(&str, Value)> = CHANGING
        .iter()
        .map(|&method| {
            let mut params = match method {
                "session.send" => json!({"text": "接着说"}),
                "session.set_permission_level" => json!({"read_only": true}),
                "session.set_workspace" => json!({"dirs": []}),
                "session.configure" => json!({"model": null}),
                "command.run" => json!({"text": "/probe-sync"}),
                "job.stop" => json!({"job": "j1"}),
                _ => json!({}),
            };
            params["session"] = json!(session);
            (method, params)
        })
        .collect();
    cases.push((
        "command.run",
        json!({"session": session, "text": "/probe-later"}),
    ));
    cases.push((
        "schedule.add",
        json!({"target": {"session": session}, "when": {"every": 3600}, "prompt": "ping"}),
    ));
    cases
}

/// 核心拉起的扩展（`package` 有）、人的头（没有）调的一条。
async fn gate(core: &Arc<Core>, package: Option<&str>, method: &str, params: Value) -> Verdict {
    let caller = Caller {
        package: package.map(str::to_string),
        prefix: package.map(str::to_string),
        head: None,
        reverse: Peer::new(tokio::sync::mpsc::channel(1).0),
    };
    let request = Request {
        id: CommandId::parse("r1").expect("合写法"),
        method: method.to_string(),
        params,
    };
    refused(core, &caller, &request)
        .await
        .map(|refusal| refusal.reason)
}

/// 放行的没有，拒的是哪个原因。
type Verdict = Option<&'static str>;

/// 扩展调的一律拒、一个都不转；人调的，除了那六个都转了再放行。`CHANGING` 多了一个方法要在这里定是哪一边。
#[tokio::test]
async fn people_convert_by_going_on_and_extensions_never_do() {
    let (root, _dir) = temp_root("import-people");
    let (core, _) = probed(root);
    let mut client = Pipe::connect(Arc::clone(&core));
    client.hello().await;
    let session = made(&core, &mut client, "c1", true).await;
    for (method, params) in cases(&session) {
        assert_eq!(
            gate(&core, Some("bridge"), method, params.clone()).await,
            Some("archived"),
            "扩展：{method}"
        );
        assert!(is_archived(&core, &session), "扩展不转：{method}");

        let refused = REFUSED_TO_PEOPLE.contains(&method);
        assert_eq!(
            gate(&core, None, method, params.clone()).await,
            refused.then_some("archived"),
            "人：{method}"
        );
        assert_eq!(is_archived(&core, &session), refused, "人：{method}");
        // 转好了的是普通会话：谁调都不归这一道管。
        if !refused {
            assert_eq!(gate(&core, Some("bridge"), method, params).await, None);
            mark_archived(&core, &session);
        }
        assert!(core.sessions.loaded(&session).await.is_none(), "都没载入");
    }
}

/// 完整连接层走一遍：照旧拒的顺序、后台都没走到处理器；接着聊的命令顺序、后台都转了再走到处理器一次；普通会话照常。
#[tokio::test]
async fn the_connection_converts_before_dispatch_on_both_paths() {
    let (root, _dir) = temp_root("import-changing");
    let (core, hits) = probed(root);
    let mut client = Pipe::connect(Arc::clone(&core));
    client.hello().await;
    let archived = made(&core, &mut client, "c1", true).await;
    for (method, params) in cases(&archived) {
        if !REFUSED_TO_PEOPLE.contains(&method) {
            continue;
        }
        let reply = client.call(&format!("r-{method}"), method, params).await;
        let why = &reply["error"]["data"]["reason"];
        assert_eq!(why, &json!("archived"), "{method}：{reply}");
    }
    assert!(core.sessions.loaded(&archived).await.is_none(), "没被载入");
    assert!(is_archived(&core, &archived));

    for (name, hits) in ["probe-sync", "probe-later"].into_iter().zip(&hits) {
        let archived = made(&core, &mut client, &format!("a-{name}"), true).await;
        let live = made(&core, &mut client, &format!("l-{name}"), false).await;
        for (n, session) in [&archived, &live].into_iter().enumerate() {
            let params = json!({"session": session, "text": format!("/{name}")});
            let id = format!("{name}-{n}");
            let reply = client.call(&id, "command.run", params).await;
            assert!(reply.get("error").is_none(), "{reply}");
            assert_eq!(hits.load(Ordering::SeqCst), n + 1, "{name}");
            assert!(!is_archived(&core, session), "{name}");
        }
        let params = json!({"session": live, "job": "j1"});
        let stopped = client.call(&format!("s-{name}"), "job.stop", params).await;
        assert_eq!(
            stopped["error"]["data"]["reason"],
            json!("unknown_job"),
            "普通会话照常进 job.stop 处理器：{stopped}"
        );
    }
}
