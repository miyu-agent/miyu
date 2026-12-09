//! 目录只在用得到的时候取（施工 LW-39，`internal/blueprint/models.md`「怎么走」第二条第 3 条）：打开模型列表、走供应商设置、
//! 第一次接入都说一声「要新的」；配置里写的模型认出了目录里那一家、模型却查不到的交出来补取，本机的服务、认不出的中转不算。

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

/// 认出了目录里那一家的、查得到的、查不到的，认不出的中转，本机的服务。
const CONFIG: &str = "[providers.deepseek]\nlocal = false\n\n\
[providers.deepseek.models.\"deepseek-flash\"]\neffort = \"high\"\n\n\
[providers.deepseek.models.\"deepseek-v9-new\"]\neffort = \"high\"\n\n\
[providers.custom]\ndriver = \"openai-chat\"\nbase_url = \"https://relay.example.invalid/v1\"\nlocal = false\n\n\
[providers.custom.models.\"custom-7b\"]\neffort = \"high\"\n\n\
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
    let hearing = Arc::clone(heard);
    data.on_catalog_wanted(Arc::new(move |want| {
        hearing.lock().expect("锁得上").push(want);
    }));
    Arc::new(data)
}

#[test]
fn a_configured_model_the_catalog_lacks_is_handed_out() {
    let home = Home::new();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let data = data(&home, &heard);
    assert_eq!(
        data.remember_configured(config(&home, CONFIG).resolved()),
        ["deepseek/deepseek-v9-new"],
        "认出了那一家、查不到的才算；认不出的中转不算"
    );
    let all_there =
        "[providers.deepseek]\nlocal = false\n\n[models]\nchat = \"deepseek/deepseek-flash\"\n";
    assert!(
        data.remember_configured(config(&home, all_there).resolved())
            .is_empty()
    );
    assert!(heard.lock().expect("锁得上").is_empty(), "查一遍不说话");
}

#[tokio::test]
async fn opening_the_model_list_or_provider_setup_wants_a_fresh_catalog() {
    let home = Home::new();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let data = data(&home, &heard);
    let models: Arc<dyn Models> = Arc::new(Routes {
        client: miyu_http::client(miyu_http::Proxy::Off).expect("造得出客户端"),
        direct: miyu_http::client(miyu_http::Proxy::Off).expect("造得出客户端"),
        data: Arc::clone(&data),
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
        core.with_config(config(&home, CONFIG))
            .with_model_data(Arc::clone(&data)),
    );
    let mut client = Client::connect(core);
    client.hello().await;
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
