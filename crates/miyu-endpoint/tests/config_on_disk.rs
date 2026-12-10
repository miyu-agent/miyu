//! 取配置之前先对一下盘（施工 CR-1，`internal/blueprint/config.md`「怎么走」第八条第 3 条）：手改了配置文件、密钥文件、信任的记录，
//! 不等监视交出去（一份 200 毫秒没有新的变动了才交），紧接着开的回合、造的会话、一次性调用就照新的。
//!
//! 这几个测试都不开监视：只有对盘这一条路能让手改生效，不赌监视来没来得及。

use std::sync::Arc;

use serde_json::json;

use miyu_config::secret::Reference;
use miyu_kernel::event::Body;
use miyu_session::testkit::{Play, Script};
use miyu_store::config_file::version;

use crate::support::providers::{data, profiles, routed, said};
use crate::support::*;
use miyu_http::testkit::Server;

/// 系统配置在数据根里的位置。
const CONFIG: &str = "etc/config.toml";

/// 说一句，等第 `n` 轮在磁盘上说完。
async fn turn(home: &Home, client: &mut Client, session: &str, n: usize) {
    let reply = client.say(&format!("s{n}"), session, "hi").await;
    assert!(reply["result"].is_object(), "{reply}");
    home.until_turns(session, n).await;
}

/// 起核心（不监视）、握手、在工作区里造一个会话、说完第一轮：交回连接和会话编号。
async fn first_turn(home: &Home, script: &Script) -> (Client, String) {
    home.root.prepare_workspace().expect("建得了家目录");
    let mut client = Client::connect(home.core_configured(script, None, &[]));
    client.hello().await;
    let cwd = home.work.to_string_lossy().into_owned();
    let session = client.create("c1", &cwd).await;
    turn(home, &mut client, &session, 1).await;
    (client, session)
}

/// 回合之间手改系统配置：下一轮开始时对盘，用的是改过的。
#[tokio::test]
async fn a_hand_edit_reaches_the_turn_that_starts_right_after() {
    let home = Home::new();
    let script = Script::new([Play::Says("好。"), Play::Says("好。")]);
    let (mut client, session) = first_turn(&home, &script).await;
    home.write(CONFIG, "[permission]\nstart_read_only = true\n");
    turn(&home, &mut client, &session, 2).await;
    let read_only: Vec<(serde_json::Value, serde_json::Value)> = script
        .configs()
        .iter()
        .map(|config| {
            let (value, origin) = config
                .resolved
                .get("permission.start_read_only")
                .expect("有这一项");
            (value.json(), json!(origin.layer_name()))
        })
        .collect();
    assert_eq!(
        read_only,
        [
            (json!(false), json!("default")),
            (json!(true), json!("system")),
        ],
        "第二轮照手改的"
    );
}

/// 回合之间手改密钥文件：下一轮取得到新的 key。
#[tokio::test]
async fn a_hand_edited_secret_reaches_the_turn_that_starts_right_after() {
    let home = Home::new();
    let script = Script::new([Play::Says("好。"), Play::Says("好。")]);
    let (mut client, session) = first_turn(&home, &script).await;
    let key = Reference::Secret("hand".to_string());
    assert!(script.configs()[0].secret(&key).is_none(), "还没写");
    home.write("etc/private/secrets.toml", "hand = \"sk-FAKE-HAND\"\n");
    turn(&home, &mut client, &session, 2).await;
    assert!(
        script.configs()[1].secret(&key).is_some(),
        "下一轮取得到手改的 key"
    );
}

/// 回合之间手改信任的记录：下一轮照新的信任合项目配置。
#[tokio::test]
async fn a_hand_edited_trust_reaches_the_turn_that_starts_right_after() {
    let home = Home::new();
    home.root.prepare_workspace().expect("建得了家目录");
    let repo = home.work.join("app");
    std::fs::create_dir_all(repo.join(".git")).expect("建得了");
    std::fs::create_dir_all(repo.join(".miyu")).expect("建得了");
    let project = "[permission]\nstart_read_only = true\n";
    std::fs::write(repo.join(".miyu").join("config.toml"), project).expect("写得进");
    let script = Script::new([Play::Says("好。"), Play::Says("好。")]);
    let mut client = Client::connect(home.core_configured(&script, None, &[]));
    client.hello().await;
    let cwd = repo.to_string_lossy().into_owned();
    let session = client.create("c1", &cwd).await;
    turn(&home, &mut client, &session, 1).await;
    let record = format!(
        "[[project]]\npath = {}\nversion = \"{}\"\ntrusted = true\n",
        serde_json::to_string(&cwd).expect("写得成"),
        version(project.as_bytes())
    );
    std::fs::write(home.root.trust_file(), record).expect("写得进");
    turn(&home, &mut client, &session, 2).await;
    let layers: Vec<String> = script
        .configs()
        .iter()
        .map(|config| {
            let (_, origin) = config
                .resolved
                .get("permission.start_read_only")
                .expect("有这一项");
            origin.layer_name().to_string()
        })
        .collect();
    assert_eq!(layers, ["default", "project"], "第二轮照手改的信任");
}

/// 手改系统配置以后紧接着造会话：开局的级别照改过的。
#[tokio::test]
async fn a_session_made_right_after_a_hand_edit_starts_from_it() {
    let home = Home::new();
    home.root.prepare_workspace().expect("建得了家目录");
    let script = Script::new([Play::Says("好。")]);
    let mut client = Client::connect(home.core_configured(&script, None, &[]));
    client.hello().await;
    home.write(CONFIG, "[permission]\nstart_read_only = true\n");
    let cwd = home.work.to_string_lossy().into_owned();
    let session = client.create("c1", &cwd).await;
    let read_only = match &home.log(&session)[0].body {
        Body::SessionCreated(created) => created.permission.read_only,
        other => panic!("第一条是 session.created：{other:?}"),
    };
    assert!(read_only, "开局照手改的只读");
    turn(&home, &mut client, &session, 1).await;
    let configs = script.configs();
    let (value, _) = configs[0]
        .resolved
        .get("permission.start_read_only")
        .expect("有这一项");
    assert_eq!(value.json(), json!(true));
}

/// 手改系统配置、换了供应商的地址，紧接着的一次性调用发到新的地址。
#[tokio::test]
async fn a_one_shot_call_right_after_a_hand_edit_goes_where_it_says() {
    let (old, new) = (
        Server::start(vec![said("Old.")]).await,
        Server::start(vec![said("Hi there.")]).await,
    );
    let config = |server: &Server| {
        format!(
            "[providers.a]\ndriver = \"openai-chat\"\nbase_url = \"{}\"\n\n[models]\nchat = \"a/m\"\n",
            server.base_url
        )
    };
    let home = Home::new();
    home.root.prepare_workspace().expect("建得了家目录");
    home.write(CONFIG, &config(&old));
    let core = routed(&home, &[], data(profiles(json!({}))));
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    home.write(CONFIG, &config(&new));
    let asked = json!({"purpose": "platform", "messages": [{"role": "user", "text": "hi"}]});
    let reply = client.call("c1", "model.call", asked).await;
    assert_eq!(reply["result"]["text"], "Hi there.", "{reply}");
    assert!(old.received().is_empty(), "旧的地址一次都没发");
    assert_eq!(new.received().len(), 1);
}
