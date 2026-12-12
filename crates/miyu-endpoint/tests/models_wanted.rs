//! 目录只在用得到的时候取（施工 LW-39，`internal/blueprint/models.md`「怎么走」第二条第 3 条）：打开模型列表、走供应商设置、
//! 第一次接入都说一声「要新的」；配置里写的模型在目录里查不到的交出来补取：认出了目录里那一家、模型对不上的，认不出的中转
//! 照名字也对不上的（施工 LW-39 补）；本机的服务不算。

use std::sync::{Arc, Mutex};

use serde_json::json;

use miyu_endpoint::Core;
use miyu_endpoint::config::{Config, Environment};
use miyu_models::catalog::{Catalog, CatalogSource, Loaded, Recalled};
use miyu_models::matching::Vendors;
use miyu_models::profile::Profiles;
use miyu_models::settings::{CatalogSettings, ModelSettings, ProviderSettings, UseSettings};
use miyu_session::{CatalogReader, CatalogWant, ModelData, ModelDirs, Models, Observed, Routes};
use miyu_store::resources::ResourceRoot;
use miyu_tool::Catalog as ToolCatalog;

use crate::support::*;

const TRIMMED: &str = include_str!("../../miyu-models/testdata/models-dev-trimmed.json");

/// 认出了目录里那一家的、查得到的、查不到的；认不出的中转照名字查得到的、查不到的；本机的服务（照地址认的、手写
/// `local = true` 的）。
const CONFIG: &str = "[providers.deepseek]\nlocal = false\n\n\
[providers.deepseek.models.\"deepseek-flash\"]\neffort = \"high\"\n\n\
[providers.deepseek.models.\"deepseek-v9-new\"]\neffort = \"high\"\n\n\
[providers.custom]\ndriver = \"openai-chat\"\nbase_url = \"https://relay.example.invalid/v1\"\nlocal = false\n\n\
[providers.custom.models.\"custom-7b\"]\neffort = \"high\"\n\n\
[providers.custom.models.\"gpt-5\"]\neffort = \"high\"\n\n\
[providers.custom.models.\"gpt-6.3-astra\"]\neffort = \"high\"\n\n\
[providers.ollama]\ndriver = \"openai-chat\"\nbase_url = \"http://127.0.0.1:11434/v1\"\n\n\
[providers.ollama.models.\"qwen-local-9b\"]\neffort = \"high\"\n\n\
[providers.lan]\ndriver = \"openai-chat\"\nbase_url = \"https://box.example.invalid/v1\"\nlocal = true\n\n\
[providers.lan.models.\"my-tune\"]\neffort = \"high\"\n\n\
[models]\nchat = \"deepseek/deepseek-v9-new\"\n";

fn loaded() -> Loaded {
    Loaded {
        catalog: Catalog::parse(TRIMMED).expect("读得进").catalog,
        source: CatalogSource::Snapshot,
        fetched: "2026-10-01T00:00:00.000Z".to_string(),
    }
}

fn config(home: &Home, text: &str) -> Config {
    home.write("etc/config.toml", text);
    let items = [
        UseSettings::ITEMS,
        ProviderSettings::ITEMS,
        ModelSettings::ITEMS,
        CatalogSettings::ITEMS,
    ]
    .concat();
    Config::load(&home.root, None, items, Environment::of(&[]))
}

/// 不常驻、记好了配置里写的；说过的「要目录」攒在 `heard` 里。
fn data(home: &Home, heard: &Arc<Mutex<Vec<CatalogWant>>>) -> Arc<ModelData> {
    answering(home, heard, None)
}

/// 同 [`data`]；给了 `after` 的，每次说过以后过这么久说处理完了（后台更新的替身，目录不换：取不到）。
fn answering(
    home: &Home,
    heard: &Arc<Mutex<Vec<CatalogWant>>>,
    after: Option<std::time::Duration>,
) -> Arc<ModelData> {
    let profiles = Profiles::parse(&json!({
        "npm": {"@ai-sdk/openai-compatible": "openai-chat"},
        "providers": {"deepseek": {"driver": "openai-chat", "base_url": "https://api.deepseek.com"}}
    }))
    .expect("档案写法对");
    let vendors = Vendors::parse(&json!({"deepseek": ["deepseek"]})).expect("读得进");
    let data = ModelData::new(
        profiles,
        vendors,
        Some(ModelDirs::in_one(home.root.path().join("state"))),
    );
    let reader: CatalogReader = Arc::new(|| Some((loaded(), "v1".to_string())));
    let loaded = loaded();
    let filled = data.fill(
        Recalled::new("v1", loaded.source, &loaded.fetched),
        &loaded,
        config(home, CONFIG).resolved(),
    );
    data.recalled(filled, Observed::default(), reader);
    let data = Arc::new(data);
    let hearing = Arc::clone(heard);
    let handling = Arc::downgrade(&data);
    data.on_catalog_wanted(Arc::new(move |want| {
        hearing.lock().expect("锁得上").push(want);
        if let Some(after) = after {
            let handling = handling.clone();
            std::thread::spawn(move || {
                std::thread::sleep(after);
                if let Some(data) = handling.upgrade() {
                    data.catalog_want_handled();
                }
            });
        }
    }));
    data
}

#[test]
fn a_configured_model_the_catalog_lacks_is_handed_out() {
    let home = Home::new();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let data = data(&home, &heard);
    assert_eq!(
        data.remember_configured(config(&home, CONFIG).resolved()),
        [
            "custom/custom-7b",
            "custom/gpt-6.3-astra",
            "deepseek/deepseek-v9-new"
        ],
        "认出了那一家、查不到的算；认不出的中转照名字也查不到的也算（施工 LW-39 补）；本机的服务不算"
    );
    let all_there =
        "[providers.deepseek]\nlocal = false\n\n[models]\nchat = \"deepseek/deepseek-flash\"\n";
    assert!(
        data.remember_configured(config(&home, all_there).resolved())
            .is_empty()
    );
    assert!(heard.lock().expect("锁得上").is_empty(), "查一遍不说话");
}

/// 照 `data` 起一个核心、连上、打过招呼。
async fn connected(home: &Home, data: &Arc<ModelData>) -> Client {
    let models: Arc<dyn Models> = Arc::new(Routes {
        client: miyu_http::client(miyu_http::Proxy::Off).expect("造得出客户端"),
        direct: miyu_http::client(miyu_http::Proxy::Off).expect("造得出客户端"),
        data: Arc::clone(data),
        idle: std::time::Duration::from_secs(60),
    });
    let core = Core::new(
        home.root.clone(),
        ResourceRoot::at(default_resources()),
        models,
        ToolCatalog::default(),
        None,
        TOKEN.to_string(),
    );
    let core = Arc::new(
        core.with_config(config(home, CONFIG))
            .with_model_data(Arc::clone(data)),
    );
    let mut client = Client::connect(core);
    client.hello().await;
    client
}

#[tokio::test]
async fn opening_the_model_list_or_provider_setup_wants_a_fresh_catalog() {
    let home = Home::new();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let data = data(&home, &heard);
    let mut client = connected(&home, &data).await;
    client.call("l", "model.list", json!({})).await;
    assert_eq!(*heard.lock().expect("锁得上"), [CatalogWant::Fresh]);
    client
        .call("c", "provider.catalog", json!({"featured": true}))
        .await;
    client.call("d", "provider.detect", json!({})).await;
    assert_eq!(
        heard.lock().expect("锁得上").len(),
        3,
        "供应商设置、第一次接入"
    );
}

/// 一份目录都没有（施工 LW-39：安装包不带目录，全新安装、一直离线）：配置里写的全算查不到。
#[test]
fn with_no_catalog_every_configured_model_is_lacking() {
    let home = Home::new();
    let data = ModelData::new(Profiles::default(), Vendors::default(), None);
    data.loaded(None, Observed::default());
    assert_eq!(
        data.remember_configured(config(&home, CONFIG).resolved()),
        [
            "custom/custom-7b",
            "custom/gpt-5",
            "custom/gpt-6.3-astra",
            "deepseek/deepseek-flash",
            "deepseek/deepseek-v9-new",
            "lan/my-tune",
            "ollama/qwen-local-9b"
        ]
    );
}

/// 一份目录都没有的，打开模型列表要等后台这一次处理完再答（最多 `FIRST_CATALOG_WAIT`）；有目录的不等。
#[tokio::test]
async fn with_no_catalog_the_first_look_waits_for_the_fetch() {
    let data = Arc::new(ModelData::new(
        Profiles::default(),
        Vendors::default(),
        None,
    ));
    data.loaded(None, Observed::default());
    let answering = Arc::downgrade(&data);
    data.on_catalog_wanted(Arc::new(move |_| {
        let answering = answering.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            if let Some(data) = answering.upgrade() {
                data.catalog_want_handled();
            }
        });
    }));
    let started = std::time::Instant::now();
    data.want_catalog_now(CatalogWant::Fresh, miyu_session::FIRST_CATALOG_WAIT)
        .await;
    let waited = started.elapsed();
    assert!(
        waited >= std::time::Duration::from_millis(350)
            && waited < std::time::Duration::from_secs(10),
        "等到处理完：{waited:?}"
    );
    data.loaded(Some(loaded()), Observed::default());
    let started = std::time::Instant::now();
    data.want_catalog_now(CatalogWant::Fresh, miyu_session::FIRST_CATALOG_WAIT)
        .await;
    assert!(
        started.elapsed() < std::time::Duration::from_millis(200),
        "有目录不等"
    );
}

/// 带 `refresh` 的 `model.list`（刷新按钮，施工 LW-39 补）：目录也要一次（`Now`），手里有目录也等这一次处理完再答；取不到
/// （处理完了、目录没换）照手里的答，不报错。
#[tokio::test]
async fn refreshing_the_model_list_waits_for_the_catalog() {
    let home = Home::new();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let data = answering(&home, &heard, Some(std::time::Duration::from_millis(400)));
    let mut client = connected(&home, &data).await;
    let started = std::time::Instant::now();
    let refreshed = client
        .call(
            "r",
            "model.list",
            json!({"provider": "deepseek", "refresh": true}),
        )
        .await;
    let waited = started.elapsed();
    assert_eq!(*heard.lock().expect("锁得上"), [CatalogWant::Now]);
    assert!(
        waited >= std::time::Duration::from_millis(350),
        "等到处理完：{waited:?}"
    );
    assert!(refreshed["error"].is_null(), "取不到照旧答：{refreshed}");
    assert_eq!(refreshed["result"]["providers"][0]["id"], "deepseek");
    // 不带 `refresh` 的照旧：要新的，有目录不等。
    let started = std::time::Instant::now();
    client
        .call("l", "model.list", json!({"provider": "deepseek"}))
        .await;
    assert!(started.elapsed() < std::time::Duration::from_millis(350));
    assert_eq!(
        *heard.lock().expect("锁得上"),
        [CatalogWant::Now, CatalogWant::Fresh]
    );
}
