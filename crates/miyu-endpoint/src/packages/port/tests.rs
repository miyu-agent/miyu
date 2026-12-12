//! 在会话的预设里打开装上的包（施工 Y-5 下下）；关在沙盒里的会话装不了包（施工 SU-2 上；施工 SU-4 下起照关不关）。

use std::sync::Arc;

use miyu_session::testkit::Script;
use miyu_store::resources::ResourceRoot;
use miyu_tool::Catalog;

use super::*;
use crate::test_support::{resources, temp_root};

/// 写进数据根里的同名覆盖（施工 SU-3 下：预设只有一份）。
#[tokio::test]
async fn opening_in_a_preset_writes_the_owner_s_override() {
    let (root, dir) = temp_root("open-in");
    let core = Arc::new(Core::new(
        root.clone(),
        ResourceRoot::at(resources()),
        Arc::new(Script::new([])),
        Catalog::default(),
        None,
        "token".to_string(),
    ));
    let port = Port {
        core: Arc::downgrade(&core),
        confined: false,
    };
    // 出厂的 `dev` 不开没列出来的软件：打开要写进同名覆盖。
    open_in(&core, port.peer(), "dev", "kit").await;
    let preset =
        std::fs::read_to_string(root.path().join("root/presets/dev.toml")).unwrap_or_default();
    assert!(preset.contains("kit = true"), "写进主人那一份：{preset}");
    drop(core);
    if let Err(error) = std::fs::remove_dir_all(&dir) {
        eprintln!("临时目录没删掉：{error}");
    }
}

/// 定死的无功能（施工 FP-1）：不开没列出来的软件，可也不许改，装上的包不往你那一层写，记一行就算了；装照样算成。
#[tokio::test]
async fn opening_in_a_fixed_preset_writes_nothing() {
    let (root, dir) = temp_root("open-in-fixed");
    let core = Arc::new(Core::new(
        root.clone(),
        ResourceRoot::at(resources()),
        Arc::new(Script::new([])),
        Catalog::default(),
        None,
        "token".to_string(),
    ));
    let port = Port {
        core: Arc::downgrade(&core),
        confined: false,
    };
    open_in(&core, port.peer(), "none", "kit").await;
    assert!(
        !root.path().join("root/presets/none.toml").exists(),
        "无功能定死了，不写同名覆盖"
    );
    drop(core);
    if let Err(error) = std::fs::remove_dir_all(&dir) {
        eprintln!("临时目录没删掉：{error}");
    }
}

/// 会话端口上装、卸、升级、开扩展（施工 Y-5 下下）：关在沙盒里的会话（群、陌生人的私聊）一件一件拒
/// `not_permitted`（工具先看一眼再做，只挡看一眼的话直接调做的那一件就漏了），什么都不动；只读的照旧给。
#[tokio::test]
async fn a_confined_session_cannot_change_packages() {
    let (root, dir) = temp_root("port-member");
    let core = Arc::new(Core::new(
        root.clone(),
        ResourceRoot::at(resources()),
        Arc::new(Script::new([])),
        Catalog::default(),
        None,
        "token".to_string(),
    ));
    let outsider = Port {
        core: Arc::downgrade(&core),
        confined: true,
    };
    let kit = dir.join("kit");
    std::fs::create_dir_all(&kit).expect("建得了");
    std::fs::write(
        kit.join("package.toml"),
        "[package]\nname = { en = \"Kit\" }\n",
    )
    .expect("写得了");
    let reason =
        |got: Result<serde_json::Value, PackageRefusal>| got.err().map(|refusal| refusal.reason);
    let refused = [
        ("inspect", reason(outsider.inspect(kit.clone()).await)),
        (
            "install",
            reason(outsider.install(kit.clone(), None, Value::Null).await),
        ),
        (
            "enabling",
            reason(outsider.enabling("ext".to_string()).await),
        ),
        ("enable", reason(outsider.enable("ext".to_string()).await)),
        (
            "removing",
            reason(outsider.removing("kit".to_string()).await),
        ),
        ("remove", reason(outsider.remove("kit".to_string()).await)),
        (
            "fetching",
            reason(outsider.fetching("kit".to_string()).await),
        ),
        (
            "fetch",
            reason(outsider.fetch("kit".to_string(), None, Value::Null).await),
        ),
        ("upgrading", reason(outsider.upgrading(None).await)),
        ("upgrade", reason(outsider.upgrade(None, Value::Null).await)),
    ];
    for (what, got) in refused {
        assert_eq!(got.as_deref(), Some("not_permitted"), "{what}");
    }
    assert!(!root.packages().join("kit").exists(), "什么都没装");
    assert!(outsider.list().await.is_ok(), "列得出");
    let owner = Port {
        core: Arc::downgrade(&core),
        confined: false,
    };
    assert!(owner.inspect(kit.clone()).await.is_ok(), "主人的会话看得了");
    owner
        .install(kit.clone(), None, Value::Null)
        .await
        .expect("主人的会话装得上");
    // 这台机器上的路径只给主人：不是主人的会话列表里没有 `state`、`package.info` 里没有从哪装的。
    let state = |listed: serde_json::Value| {
        listed
            .as_array()
            .expect("是一串")
            .iter()
            .find(|one| one["package"] == "kit")
            .map(|one| one.get("state").is_some())
    };
    assert_eq!(state(owner.list().await.expect("列得出")), Some(true));
    assert_eq!(state(outsider.list().await.expect("列得出")), Some(false));
    let mine = owner.info("kit".to_string()).await.expect("看得了");
    assert!(mine.get("path").is_some(), "{mine}");
    let theirs = outsider.info("kit".to_string()).await.expect("看得了");
    assert!(theirs.get("path").is_none(), "{theirs}");
    assert_eq!(
        theirs["source"], "file",
        "是怎么来的不是路径，照给（施工 PK-6）：{theirs}"
    );
    drop(core);
    if let Err(error) = std::fs::remove_dir_all(&dir) {
        eprintln!("临时目录没删掉：{error}");
    }
}

/// 她只写编号装出厂那一层装着、没卸过的包（施工 PK-13）：同 `package.install {"package"}`，不去软件源另装一份，看一眼、真装都拒
/// `already_installed`。软件源指到连不上的地方：走了软件源的拒的就不是它。
#[tokio::test]
async fn she_does_not_fetch_a_shipped_package_that_is_there() {
    let (root, dir) = temp_root("port-there");
    std::fs::create_dir_all(root.config_file().parent().expect("有上一级")).expect("建得了");
    std::fs::write(
        root.config_file(),
        "[packages]\nsource = \"https://source.invalid/\"\nmirrors = []\n",
    )
    .expect("写得了");
    let core = Arc::new(Core::new(
        root.clone(),
        ResourceRoot::at(resources()),
        Arc::new(Script::new([])),
        Catalog::default(),
        None,
        "token".to_string(),
    ));
    let owner = Port {
        core: Arc::downgrade(&core),
        confined: false,
    };
    let reason =
        |got: Result<serde_json::Value, PackageRefusal>| got.err().map(|refusal| refusal.reason);
    let id = "base-roleplay".to_string();
    assert_eq!(
        reason(owner.fetching(id.clone()).await).as_deref(),
        Some("already_installed")
    );
    assert_eq!(
        reason(owner.fetch(id, None, Value::Null).await).as_deref(),
        Some("already_installed")
    );
    assert!(
        !root.packages().join("base-roleplay").exists(),
        "什么都没装"
    );
    drop(core);
    if let Err(error) = std::fs::remove_dir_all(&dir) {
        eprintln!("临时目录没删掉：{error}");
    }
}
