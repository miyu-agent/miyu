//! 人用 `!` 打的命令跑着时的输出（施工 BG-1，`internal/blueprint/protocol.md` 的 `shell.output`）：真核心、真的基础系统。命令
//! 停在等一个文件上，测试建了文件才往下走，不靠睡多久。跑着的读到这时为止的、`running` 是真；排着没跑的是空的、在跑；带
//! `after`、`wait` 的等到长了才答；`shell.ran` 记下以后答 `unknown_shell`，那一份删掉了。不是命令的那一句、参数不对的各一种
//! 拒绝。不登记成任务：`job.output` 不认识它，跑完不回报，她的 `jobs` 里没有它。

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use miyu_kernel::event::Body;
use miyu_kernel::id::SessionId;
use miyu_session::testkit::{Play, Script};
use miyu_tool::Catalog;

use crate::support::venues::configured_core;
use crate::support::*;

/// 工具目录是出厂的基础系统的核心。
fn base(home: &Home, script: &Script) -> Client {
    let tools =
        Catalog::in_packages(miyu_basesystem::packages(&default_resources()).expect("出厂的工具"))
            .expect("合写法");
    Client::connect(configured_core(home, script, tools))
}

/// 这台机器上的写法：印 `say`，等到 `gate` 这个文件有了再往下走。命令在会话的工作目录（`home.work`）里跑，只写文件名：Windows
/// 上 `home.work` 是 `canonicalize` 过的 `\\?\C:\…`，PowerShell 的 `Test-Path` 认不出这种写法，一直等不到。
fn print_then_wait(say: &str, gate: &Path) -> String {
    let gate = gate
        .file_name()
        .expect("是文件")
        .to_string_lossy()
        .into_owned();
    match cfg!(windows) {
        true => format!(
            "Write-Output {say}; while (-not (Test-Path '{gate}')) {{ Start-Sleep -Milliseconds 50 }}"
        ),
        false => format!("echo {say}; while [ ! -e '{gate}' ]; do sleep 0.05; done"),
    }
}

/// 人用 `!` 打 `text`，等它记进日志，交回那句话的序号。
async fn shell(client: &mut Client, home: &Home, (id, session): (&str, &str), text: &str) -> u64 {
    let reply = client
        .call(
            id,
            "session.send",
            json!({"session": session, "text": text, "shell": true}),
        )
        .await;
    assert!(reply["result"]["events"].is_array(), "{reply}");
    let said = || {
        home.log(session)
            .into_iter()
            .filter(|event| matches!(&event.body, Body::MessageUser(said) if said.shell && said.text() == text))
            .map(|event| event.seq.get())
            .next()
    };
    until("那句话记进了日志", || said().is_some()).await;
    said().expect("记下了")
}

/// 读第 `message` 句的输出，`extra` 里的几格加进参数。交回整个回应。
async fn output(client: &mut Client, id: &str, session: &str, message: u64, extra: Value) -> Value {
    let mut params = json!({"session": session, "message": message});
    for (key, value) in extra.as_object().expect("是对象") {
        params[key] = value.clone();
    }
    client.call(id, "shell.output", params).await
}

/// 不出错的回应的 `result`。
fn result(reply: Value) -> Value {
    assert!(reply.get("error").is_none(), "{reply}");
    reply["result"].clone()
}

/// 一直读第 `message` 句的最后几行，直到 `done` 成立，最多六十秒。
async fn read_until(
    client: &mut Client,
    session: &str,
    message: u64,
    done: impl Fn(&Value) -> bool,
) -> Value {
    let waited = tokio::time::timeout(Duration::from_secs(60), async {
        let mut n = 0;
        loop {
            n += 1;
            let got = result(output(client, &format!("r{n}"), session, message, json!({})).await);
            if done(&got) {
                return got;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    waited.expect("六十秒内读到了")
}

/// 过一会儿建 `gate`：命令接着往下走。
fn open_later(gate: PathBuf) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(200)).await;
        std::fs::write(gate, b"").expect("建得了");
    })
}

/// 日志里有几条 `shell.ran`。
fn rans(home: &Home, session: &str) -> usize {
    home.log(session)
        .iter()
        .filter(|event| matches!(event.body, Body::ShellRan(_)))
        .count()
}

/// Windows 上 PowerShell 可能另往标准错误写 CLIXML：只看那一行在。
fn has(got: &Value, line: &str) -> bool {
    got["output"]
        .as_str()
        .is_some_and(|text| text.contains(line))
}

#[tokio::test]
async fn a_running_command_reads_live_and_a_recorded_one_is_gone() {
    let home = Home::new();
    let script = Script::new([Play::Says("看到了。"), Play::Says("都看到了。")]);
    let mut client = base(&home, &script);
    client.hello().await;
    let session = client.create("c1", &home.work.to_string_lossy()).await;
    let gates: Vec<PathBuf> = (1..=3)
        .map(|n| home.work.join(format!("gate{n}")))
        .collect();
    let first = format!(
        "{}; {}",
        print_then_wait("first", &gates[0]),
        print_then_wait("second", &gates[1])
    );
    let a = shell(&mut client, &home, ("s1", &session), &first).await;

    // 跑着的：读到这时为止的，在跑。
    let running = read_until(&mut client, &session, a, |got| has(got, "first\n")).await;
    assert_eq!(running["running"], json!(true), "{running}");
    if !cfg!(windows) {
        assert_eq!(
            running,
            json!({"lines": 1, "output": "first\n", "running": true, "size": 6, "truncated": false})
        );
    }
    let size = running["size"].as_u64().expect("有 size");

    // 排着没跑的：空的，在跑。
    let b = shell(
        &mut client,
        &home,
        ("s2", &session),
        &print_then_wait("third", &gates[2]),
    )
    .await;
    let queued = result(output(&mut client, "q1", &session, b, json!({})).await);
    assert_eq!(
        queued,
        json!({"lines": 0, "output": "", "running": true, "size": 0, "truncated": false})
    );

    // 带 `after`、`wait`：等到长了才答，只交新的。
    let opened = open_later(gates[0].clone());
    let grown = result(
        output(
            &mut client,
            "w1",
            &session,
            a,
            json!({"after": size, "wait": true}),
        )
        .await,
    );
    opened.await.expect("没有 panic");
    assert!(has(&grown, "second\n"), "{grown}");
    assert_eq!(grown["running"], json!(true), "还停在第二个文件上");
    assert!(!has(&grown, "first"), "只交新的：{grown}");

    // 排着的那一条带 `wait`：前一条跑完、它开始跑、印了字才答。
    let opened = open_later(gates[1].clone());
    let started = result(
        output(
            &mut client,
            "w2",
            &session,
            b,
            json!({"after": 0, "wait": true}),
        )
        .await,
    );
    opened.await.expect("没有 panic");
    assert!(has(&started, "third\n"), "{started}");
    assert_eq!(started["running"], json!(true));

    // 记下 `shell.ran` 以后：答 `unknown_shell`，那一份删掉了。
    std::fs::write(&gates[2], b"").expect("建得了");
    until("两条都记下了", || rans(&home, &session) == 2).await;
    for (n, message) in [a, b].into_iter().enumerate() {
        let gone = output(&mut client, &format!("g{n}"), &session, message, json!({})).await;
        assert_eq!(reason(&gone), Some("unknown_shell"), "{gone}");
    }
    let dir = home.root.session_dir(&SessionId::parse(&session).unwrap());
    let left: Vec<_> = std::fs::read_dir(miyu_store::shell::dir(&dir))
        .map(|entries| entries.flatten().map(|entry| entry.file_name()).collect())
        .unwrap_or_default();
    assert!(left.is_empty(), "跑完的都删了：{left:?}");
}

#[tokio::test]
async fn only_a_persons_command_is_read_and_params_are_checked() {
    let home = Home::new();
    let script = Script::new([]);
    let mut client = base(&home, &script);
    client.hello().await;
    let session = client.create("c1", &home.work.to_string_lossy()).await;
    // 第 1 条是 `session.created`，不是人打的命令；没有的那一句也是。
    for (n, message) in [1, 999].into_iter().enumerate() {
        let reply = output(&mut client, &format!("u{n}"), &session, message, json!({})).await;
        assert_eq!(reason(&reply), Some("unknown_shell"), "{reply}");
        assert_eq!(reply["error"]["message"], json!("命令不存在或已运行完。"));
    }
    for (n, extra) in [
        json!({"after": 0, "tail": 5}),
        json!({"wait": true}),
        json!({"tail": 0}),
        json!({"after": -1}),
        json!({"message": 0}),
        json!({"message": "1"}),
    ]
    .into_iter()
    .enumerate()
    {
        let reply = output(&mut client, &format!("b{n}"), &session, 1, extra.clone()).await;
        assert_eq!(reason(&reply), Some("bad_params"), "{extra} {reply}");
    }
}

/// 不登记成任务（施工 BG-1）：跑着时 `job.output` 不认识它，日志里没有它的回报，她跑完后用 `jobs` 列出来的也没有它。
#[tokio::test]
async fn a_persons_command_is_not_a_job() {
    let home = Home::new();
    let list = json!({"action": "list"}).to_string();
    let script = Script::new([
        Play::calls(&[("jobs", list.as_str())]),
        Play::Says("没有在跑的。"),
    ]);
    let mut client = base(&home, &script);
    client.hello().await;
    let session = client.create("c1", &home.work.to_string_lossy()).await;
    let gate = home.work.join("gate");
    let a = shell(
        &mut client,
        &home,
        ("s1", &session),
        &print_then_wait("first", &gate),
    )
    .await;
    read_until(&mut client, &session, a, |got| has(got, "first\n")).await;
    let job = client
        .call("j1", "job.output", json!({"session": session, "job": "j1"}))
        .await;
    assert_eq!(reason(&job), Some("unknown_job"), "{job}");

    std::fs::write(&gate, b"").expect("建得了");
    home.until_turns(&session, 1).await;
    let log = home.log(&session);
    assert!(
        !log.iter()
            .any(|event| matches!(event.body, Body::JobReported(_))),
        "跑完不回报"
    );
    let listed: Vec<_> = crate::support::mcp::results(&home, &session)
        .into_iter()
        .filter(|(name, ..)| name == "jobs")
        .collect();
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0].1.trim(), "No jobs yet.", "她的 `jobs` 里没有它");
}
