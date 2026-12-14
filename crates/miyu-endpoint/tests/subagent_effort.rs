//! 子代理继承主会话的思考强度（施工 SM-2）：主会话没用模型池、派子代理也没选池时，子会话（含 `fork: true`）在开第一轮前
//! 继承主会话记着的思考强度，`subscribe` 报出的 `model.effort` 和重启载入后都跟着它，第一轮注入的模型事实也写那一档；
//! 派子代理选了池时跳过，不给池子会话记思考强度。

use std::sync::Arc;

use serde_json::{Value, json};

use miyu_endpoint::Core;
use miyu_endpoint::config::{Config, Environment};
use miyu_kernel::block::Block;
use miyu_kernel::event::{Body, EffortInUse, Purpose};
use miyu_kernel::id::Seq;
use miyu_kernel::origin::Model;
use miyu_kernel::request::{Message, Request};
use miyu_kernel::session::{Limits, Replaced};
use miyu_models::matching::Vendors;
use miyu_models::profile::Profiles;
use miyu_models::settings::{
    CatalogSettings, ModelSettings, PoolSettings, PriceSettings, ProviderSettings, UseSettings,
};
use miyu_session::testkit::{Play, Script};
use miyu_session::{
    Cancel, ForSession, ModelData, ModelPort, Models, Next, Observed, Reports, Routes, TurnConfig,
};
use miyu_store::resources::ResourceRoot;
use miyu_tool::Catalog as ToolCatalog;

use crate::support::deleting::started_child;
use crate::support::*;

/// `a/m` 有三档、默认 `low`；`b/n` 没写档位；主对话 `a/m`；`fast` 池开着给子代理选。
const CONFIG: &str = "[ui]\nlanguage = \"en\"\n\n\
[providers.a]\ndriver = \"openai-chat\"\nbase_url = \"https://a.invalid\"\n\n\
[providers.a.models.m]\nreasoning = [\"off\", \"low\", \"high\"]\neffort = \"low\"\n\n\
[providers.b]\ndriver = \"openai-chat\"\nbase_url = \"https://b.invalid\"\n\n\
[models]\nchat = \"a/m\"\n\n\
[pools.fast]\nmodels = [\"a/m\", \"b/n\"]\nstrategy = \"rotate\"\nsubagent = true\n";

/// 照请求里人这边的话是否包含关键字选剧本（fork 子代理的请求会带着父会话的话，子代理的关键字放前面先认）。
#[derive(Clone)]
struct Router(Arc<Vec<(&'static str, Script)>>);

impl Router {
    fn script(&self, request: &Request) -> &Script {
        let said = |key: &str| {
            request.messages.iter().any(|message| match message {
                Message::User { blocks, .. } => blocks.iter().any(|block| match block {
                    Block::Text(text) => text.text.contains(key),
                    _ => false,
                }),
                _ => false,
            })
        };
        self.0
            .iter()
            .find(|(key, _)| said(key))
            .map(|(_, script)| script)
            .unwrap_or_else(|| panic!("没有哪份剧本认这次请求"))
    }
}

/// 真路由管引用、思考强度和限额，真正发请求改走剧本，不走网络。
struct ScriptedRoutes {
    routes: Routes,
    router: Router,
}

impl Models for ScriptedRoutes {
    fn port(&self, for_session: ForSession) -> Arc<dyn ModelPort> {
        Arc::new(ScriptedPort {
            inner: self.routes.port(for_session),
            router: self.router.clone(),
        })
    }
}

struct ScriptedPort {
    inner: Arc<dyn ModelPort>,
    router: Router,
}

impl ModelPort for ScriptedPort {
    fn model(&self) -> Model {
        self.inner.model()
    }

    fn reference(&self) -> Option<String> {
        self.inner.reference()
    }

    fn turn(
        &self,
        config: &TurnConfig,
        reference: Option<&str>,
        effort: Option<&str>,
        vision: Option<&str>,
    ) -> Option<Replaced> {
        self.inner.turn(config, reference, effort, vision)
    }

    fn cap(&self, context: Option<u64>) {
        self.inner.cap(context);
    }

    fn upcoming(
        &self,
        config: &TurnConfig,
        reference: Option<&str>,
        effort: Option<&str>,
    ) -> Option<Next> {
        self.inner.upcoming(config, reference, effort)
    }

    fn effort(&self) -> Option<EffortInUse> {
        self.inner.effort()
    }

    fn limits(&self) -> Limits {
        self.inner.limits()
    }

    fn call(
        &self,
        seen: Seq,
        request: Request,
        config: &TurnConfig,
        reports: Reports,
        cancel: Cancel,
    ) {
        if reports.purpose() == Some(&Purpose::Title) {
            return;
        }
        let script = self.router.script(&request).clone();
        script.call(seen, request, config, reports, cancel);
    }
}

fn no_catalog() -> Arc<ModelData> {
    let data = ModelData::new(
        Profiles::parse(&json!({})).expect("档案写法对"),
        Vendors::default(),
        None,
    );
    data.loaded(None, Observed::default());
    Arc::new(data)
}

fn core(home: &Home, router: Router) -> Arc<Core> {
    let data = no_catalog();
    let routes = Routes {
        client: miyu_http::client(miyu_http::Proxy::Off).expect("造得出客户端"),
        direct: miyu_http::client(miyu_http::Proxy::Off).expect("造得出客户端"),
        data: Arc::clone(&data),
        idle: std::time::Duration::from_secs(60),
    };
    let models: Arc<dyn Models> = Arc::new(ScriptedRoutes { routes, router });
    let items = [
        miyu_endpoint::settings::UiSettings::ITEMS,
        UseSettings::ITEMS,
        PoolSettings::ITEMS,
        miyu_models::settings::FIXED_POOL_ITEMS,
        ProviderSettings::ITEMS,
        ModelSettings::ITEMS,
        PriceSettings::ITEMS,
        CatalogSettings::ITEMS,
    ]
    .concat();
    let config = Config::load(&home.root, None, items, Environment::of(&[]));
    let tools = ToolCatalog::new(miyu_basesystem::tools(&default_resources()).expect("出厂的工具"))
        .expect("合写法");
    let core = Core::new(
        home.root.clone(),
        ResourceRoot::at(default_resources()),
        models,
        tools,
        None,
        TOKEN.to_string(),
    );
    Arc::new(core.with_config(config).with_model_data(data))
}

fn efforts(home: &Home, session: &str) -> Vec<Value> {
    logged(home, session)
        .into_iter()
        .filter(|event| {
            event["kind"] == "session.policy_changed" && event["body"]["effort"].is_object()
        })
        .map(|event| event["body"].clone())
        .collect()
}

fn model_facts(home: &Home, session: &str) -> Vec<String> {
    home.log(session)
        .into_iter()
        .filter_map(|event| match event.body {
            Body::ContextInjected(fact) if fact.kind.as_str() == "model" => Some(fact.text),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn non_fork_subagent_inherits_parent_effort_and_persists_across_restart() {
    let home = Home::new();
    home.write("etc/config.toml", CONFIG);
    let call = json!({"description": "查 A", "prompt": "CHILD-TASK-A"}).to_string();
    let router = Router(Arc::new(vec![
        ("CHILD-TASK-A", Script::new([Play::Says("查完了。")])),
        (
            "PARENT-GO",
            Script::new([
                Play::calls(&[("subagent", &call)]),
                Play::Says("派出去了。"),
            ]),
        ),
    ]));
    let running = core(&home, router);
    let mut client = Client::connect(Arc::clone(&running));
    client.hello().await;
    let work = home.work.to_string_lossy().into_owned();
    let parent = client.create("c1", &work).await;
    let reply = client
        .call(
            "c2",
            "session.configure",
            json!({"session": parent, "effort": "high"}),
        )
        .await;
    assert_eq!(reply["result"], json!({}), "{reply}");

    client.say("c3", &parent, "PARENT-GO").await;
    home.until_turns(&parent, 1).await;
    let child = started_child(&home.log(&parent)).expect("派出去了子代理");
    home.until_turns(child.as_str(), 1).await;

    assert_eq!(
        efforts(&home, child.as_str()),
        [json!({"effort": {"level": "high"}})],
        "子代理在开第一轮前继承主会话的思考强度"
    );
    let sub = client.subscribe("s1", child.as_str()).await;
    assert_eq!(
        sub["result"]["model"]["effort"],
        json!({"level": "high", "from": "session"}),
        "subscribe 报出的 model.effort 跟着继承来的会话档位：{sub}"
    );
    let facts = model_facts(&home, child.as_str());
    assert!(
        facts.iter().any(|text| text.contains(r#"effort="high""#)),
        "第一轮模型事实应写继承来的 high：{facts:?}"
    );

    // 重启后重新载入子会话，依然保留继承来的思考强度。
    running.stop_sessions().await;
    drop(client);
    let mut client = Client::connect(core(&home, Router(Arc::new(vec![]))));
    client.hello().await;
    let after = client.subscribe("s2", child.as_str()).await;
    assert_eq!(
        after["result"]["model"]["effort"],
        json!({"level": "high", "from": "session"}),
        "重启后子代理的 model.effort 不应丢失：{after}"
    );
}

#[tokio::test]
async fn subagent_with_pool_skips_parent_effort() {
    let home = Home::new();
    home.write("etc/config.toml", CONFIG);
    let call = json!({"description": "查池", "prompt": "POOL-TASK", "pool": "fast"}).to_string();
    let router = Router(Arc::new(vec![
        ("POOL-TASK", Script::new([Play::Says("查完了。")])),
        (
            "PARENT-POOL",
            Script::new([
                Play::calls(&[("subagent", &call)]),
                Play::Says("派出去了。"),
            ]),
        ),
    ]));
    let mut client = Client::connect(core(&home, router));
    client.hello().await;
    let work = home.work.to_string_lossy().into_owned();
    let parent = client.create("c1", &work).await;
    let reply = client
        .call(
            "c2",
            "session.configure",
            json!({"session": parent, "effort": "high"}),
        )
        .await;
    assert_eq!(reply["result"], json!({}), "{reply}");

    client.say("c3", &parent, "PARENT-POOL").await;
    home.until_turns(&parent, 1).await;
    let child = started_child(&home.log(&parent)).expect("派出去了子代理");
    home.until_turns(child.as_str(), 1).await;

    assert!(
        efforts(&home, child.as_str()).is_empty(),
        "选了模型池的子代理不应写入会话思考强度"
    );
    let sub = client.subscribe("s1", child.as_str()).await;
    assert!(
        sub["result"]["model"].get("effort").is_none(),
        "轮换池子代理的 subscribe 不应报会话思考强度：{sub}"
    );
}

#[tokio::test]
async fn forked_subagent_inherits_parent_effort_without_pool() {
    let home = Home::new();
    home.write("etc/config.toml", CONFIG);
    let call = json!({"description": "分叉查", "prompt": "FORK-TASK", "fork": true}).to_string();
    let router = Router(Arc::new(vec![
        ("FORK-TASK", Script::new([Play::Says("分叉查完了。")])),
        (
            "PARENT-FORK",
            Script::new([
                Play::calls(&[("subagent", &call)]),
                Play::Says("分叉派出去了。"),
            ]),
        ),
    ]));
    let mut client = Client::connect(core(&home, router));
    client.hello().await;
    let work = home.work.to_string_lossy().into_owned();
    let parent = client.create("c1", &work).await;
    let reply = client
        .call(
            "c2",
            "session.configure",
            json!({"session": parent, "effort": "high"}),
        )
        .await;
    assert_eq!(reply["result"], json!({}), "{reply}");

    client.say("c3", &parent, "PARENT-FORK").await;
    home.until_turns(&parent, 1).await;
    let child = started_child(&home.log(&parent)).expect("派出去了 fork 子代理");
    home.until_turns(child.as_str(), 1).await;

    assert_eq!(
        efforts(&home, child.as_str()),
        [json!({"effort": {"level": "high"}})],
        "fork 子代理没选池时也应继承主会话的思考强度"
    );
    let sub = client.subscribe("s1", child.as_str()).await;
    assert_eq!(
        sub["result"]["model"]["effort"],
        json!({"level": "high", "from": "session"}),
        "fork 子代理的 subscribe 应报出继承来的会话思考强度：{sub}"
    );
}
