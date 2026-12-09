//! 供应商列表的两样（施工 V-26）：后台拉一家有间隔；换上的列表真变了才交「这一家变了」。

use std::time::Duration;

use miyu_kernel::time::Timestamp;
use miyu_models::matching::Vendors;
use miyu_models::observed::{ListedModel, ProviderList};
use miyu_models::profile::Profiles;

use super::ModelData;

fn data() -> ModelData {
    ModelData::new(Profiles::default(), Vendors::default(), None)
}

/// 列着 `ids` 的一份，拉的时刻是 `at` 毫秒。
fn list(ids: &[&str], at: i64) -> ProviderList {
    ProviderList {
        fetched: Timestamp::from_unix_millis(at).expect("合写法"),
        models: ids
            .iter()
            .map(|id| ListedModel {
                id: (*id).to_string(),
                window: None,
                ..ListedModel::default()
            })
            .collect(),
    }
}

/// 一家一段时间里只在后台拉一次；别的家照拉；过了间隔照拉。
#[test]
fn a_provider_is_claimed_once_per_interval() {
    let data = data();
    let minute = Duration::from_secs(60);
    assert!(data.claim_list("deepseek", minute));
    assert!(!data.claim_list("deepseek", minute), "一分钟里不再拉");
    assert!(data.claim_list("openai", minute), "别的家照拉");
    assert!(data.claim_list("deepseek", Duration::ZERO), "过了间隔照拉");
}

/// 头一次拉到、列的模型变了才交；只差拉的时刻的不交。
#[test]
fn only_a_changed_list_is_announced() {
    let data = data();
    let mut changes = data.list_changes();
    let deepseek = Some(vec!["deepseek".to_string()]);
    data.set_list("deepseek", list(&["a", "b"], 1));
    assert_eq!(changes.try_recv().ok(), deepseek, "头一次拉到");
    data.set_list("deepseek", list(&["a", "b"], 2));
    assert!(changes.try_recv().is_err(), "一样的不交");
    data.set_list("deepseek", list(&["a", "c"], 3));
    assert_eq!(changes.try_recv().ok(), deepseek, "变了");
    data.set_list("deepseek", list(&["c", "a"], 4));
    assert_eq!(changes.try_recv().ok(), deepseek, "先后变了也算");
}

/// 用出来的和拉到的分两处写（施工 FH-2，设计 55）：学到的窗口、池的指针在 `state`，供应商的列表在 `cache`；读回来照样两处读。
#[test]
fn what_is_learned_and_what_is_fetched_are_kept_apart() {
    let scratch = std::env::temp_dir().join(format!("miyu-model-dirs-{}", std::process::id()));
    let root = miyu_store::root::DataRoot::at(scratch.clone());
    std::fs::create_dir_all(&scratch).expect("建得了");
    std::fs::write(
        scratch.join(miyu_store::root::MARKER),
        miyu_store::root::MARKER_TEXT,
    )
    .expect("写得进");
    let dirs = super::ModelDirs {
        state: root.path().join("learned"),
        cache: root.path().join("fetched"),
    };
    let data = ModelData::new(Profiles::default(), Vendors::default(), Some(dirs.clone()));
    let at = Timestamp::from_unix_millis(1).expect("合写法");
    data.learn("dev", "m", 4096, at);
    data.set_list("dev", list(&["m"], 1));
    data.save_pointers();
    assert!(dirs.state.join("learned.json").is_file());
    assert!(dirs.state.join("pools.json").is_file());
    assert!(dirs.cache.join("providers/dev.json").is_file());
    assert!(
        !dirs.state.join("providers").exists(),
        "列表不在用出来的那一处"
    );
    assert!(
        !dirs.cache.join("learned.json").exists(),
        "学到的不在拉到的那一处"
    );
    let read = super::read_observed(&dirs);
    assert_eq!(read.lists.len(), 1);
    assert!(read.learned.window("dev", "m").is_some());
    drop(std::fs::remove_dir_all(&scratch));
}

/// 缓存里拉过的一份目录（只有一家 `p`、一个模型 `m`）。
fn fetched() -> miyu_models::catalog::Loaded {
    let text = r#"{"p": {"id": "p", "models": {"m": {"limit": {"context": 1000}}}}}"#;
    miyu_models::catalog::Loaded {
        catalog: miyu_models::catalog::Catalog::parse(text)
            .expect("读得进")
            .catalog,
        source: miyu_models::catalog::CatalogSource::Cache,
        fetched: "2026-12-09T00:00:00.000Z".to_string(),
    }
}

/// 没拉过目录、拉到了第一份（施工 LW-39）：照重启以后的样子改成不常驻，整份目录不留在内存里；以后要整份的照缓存里那一份
/// 临时读。
#[test]
fn the_first_catalog_fetched_is_not_kept_whole() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let data = data();
    let reads = Arc::new(AtomicUsize::new(0));
    let counting = Arc::clone(&reads);
    let reader: super::CatalogReader = Arc::new(move || {
        counting.fetch_add(1, Ordering::SeqCst);
        Some((fetched(), "v1".to_string()))
    });
    data.not_fetched(super::Observed::default(), reader);
    assert!(!data.has_catalog(), "没拉过");
    data.replace_catalog(fetched(), Some("v1".to_string()));
    let recalled = data.current_recalled().expect("改成不常驻了");
    assert_eq!(super::recall::lock(&recalled).of(), "v1");
    let kept = super::recall::lock(&data.recall.slot)
        .as_ref()
        .and_then(|(loaded, _)| loaded.upgrade());
    assert!(kept.is_none(), "整份目录放掉了");
    assert!(data.has_catalog());
    assert!(data.catalog().is_some(), "要整份的临时读");
    assert_eq!(reads.load(Ordering::SeqCst), 1, "照缓存里那一份读了一次");
}
