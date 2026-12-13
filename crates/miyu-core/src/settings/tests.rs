//! 起来时生成的三份：字照系统的语言挑；资源里没有配置的字的、目录建不了的，每一份记一条 `WARN`，不出错。运行中换了配置
//! 当场换级别、重写（施工 8-4）。照样本逐字节
//! 比、真核心走一遍见 `tests/settings.rs`、`crates/miyu/tests/settings.rs`。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::watch;

use miyu_log::{LevelFilter, Memory};
use miyu_store::env::{Env, Platform};

use super::*;

/// 一个用完就删的临时目录：数据根在 `root/`，资源目录在 `resources/`。
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Scratch(std::env::temp_dir().join(format!("miyu-core-settings-{}-{n}", std::process::id())))
    }

    fn root(&self) -> DataRoot {
        let root = DataRoot::locate(&Env {
            platform: Platform::current(),
            miyu_home: Some(self.0.join("root").into_os_string()),
            home: None,
            xdg_cache_home: None,
            local_app_data: None,
            miyu_resources: None,
            exe: None,
        })
        .expect("MIYU_HOME 是绝对路径");
        root.prepare().expect("建得了骨架");
        root
    }
}

impl Drop for Scratch {
    #[expect(
        clippy::let_underscore_must_use,
        reason = "删不掉就留在临时目录里，不影响测试"
    )]
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 源码树的资源目录。
fn resources() -> ResourceRoot {
    ResourceRoot::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources"))
}

/// 生成一次，交回记下的行。
fn generated(root: &DataRoot, resources: &ResourceRoot, locale: Option<&str>) -> Vec<String> {
    let memory = Memory::new();
    tracing::subscriber::with_default(
        miyu_log::subscriber(memory.clone(), LevelFilter::INFO, None),
        || {
            generate(
                root,
                resources,
                locale,
                &Values::defaults(&items()),
                &items(),
                &[],
            )
        },
    );
    memory.lines()
}

#[test]
fn the_files_follow_the_system_language() {
    let scratch = Scratch::new();
    let root = scratch.root();
    let dir = root.config_reference();
    assert_eq!(
        generated(&root, &resources(), Some("ja_JP.UTF-8")),
        Vec::<String>::new()
    );
    let reference = std::fs::read_to_string(dir.join("reference.toml")).expect("写了");
    assert!(reference.contains("実行ログのレベル"), "{reference}");
    assert_eq!(generated(&root, &resources(), None), Vec::<String>::new());
    let reference = std::fs::read_to_string(dir.join("reference.toml")).expect("写了");
    assert!(
        reference.contains("Runtime log level"),
        "没有系统语言的照英文：{reference}"
    );
    for name in FILES {
        assert!(dir.join(name).is_file(), "{name}");
    }
}

#[test]
fn missing_words_are_logged_for_each_file_and_nothing_is_written() {
    let scratch = Scratch::new();
    let root = scratch.root();
    let bare = scratch.0.join("resources");
    std::fs::create_dir_all(bare.join("core/human")).expect("建得了目录");
    std::fs::write(bare.join("core/human/en.json"), r#"{"said":{}}"#).expect("写得进");
    let lines = generated(&root, &ResourceRoot::at(&bare), None);
    assert_eq!(lines.len(), FILES.len(), "{lines:?}");
    for (line, name) in lines.iter().zip(FILES) {
        assert!(
            line.contains(" WARN  config   config schema not written "),
            "{line}"
        );
        assert!(
            line.contains(&format!("file=var/cache/config/{name}")),
            "{line}"
        );
        assert!(line.contains("error=\"no words for "), "{line}");
    }
    assert!(!root.config_reference().exists(), "什么都没写");
    // 读不懂的字：也是每一份一条，原因是哪一份读不懂。
    std::fs::write(bare.join("core/human/en.json"), "{").expect("写得进");
    let lines = generated(&root, &ResourceRoot::at(&bare), None);
    assert_eq!(lines.len(), FILES.len(), "{lines:?}");
    assert!(
        lines.iter().all(|line| line.contains("en.json")),
        "{lines:?}"
    );
}

/// 照 `system` 这份系统配置、`env` 的环境变量读一份配置（施工 8-4）。
fn config(root: &DataRoot, system: &str, env: &[(&str, &str)]) -> Config {
    std::fs::write(root.path().join("etc/config.toml"), system).expect("写得进");
    let environment = miyu_endpoint::config::Environment::of(env);
    Config::load(root, None, items(), environment)
}

/// 等到 `done` 成立，最多十秒。
async fn until(what: &str, done: impl Fn() -> bool) {
    for _ in 0..1000 {
        if done() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("十秒内没等到{what}");
}

/// 运行中换了配置（施工 8-4，第八条第 1 条）：`log.level` 当场换级别、记一条 `INFO log level`；`ui.language` 变了照新的语言
/// 重写生成的文件。`MIYU_LOG` 设了的，配置怎么改都不换级别。
#[tokio::test]
async fn a_changed_level_and_language_take_effect_right_away() {
    let scratch = Scratch::new();
    let root = scratch.root();
    let reference = root.config_reference().join("reference.toml");
    let read = || std::fs::read_to_string(&reference).unwrap_or_default();
    let memory = Memory::new();
    let (subscriber, levels) =
        miyu_log::reloadable(memory.clone(), LevelFilter::INFO, String::new, None);
    let _default = tracing::subscriber::set_default(subscriber);
    let has = |what: &str| memory.lines().iter().any(|line| line.contains(what));

    let first = config(&root, "[ui]\nlanguage = \"en\"\n", &[]);
    generate(
        &root,
        &resources(),
        None,
        &first.resolved().values(),
        first.items(),
        &[],
    );
    let (sender, now) = watch::channel(Arc::new(first));
    tokio::spawn(follow(
        now,
        levels.clone(),
        root.clone(),
        resources(),
        None,
        Box::new(Vec::new),
    ));
    tracing::debug!(target: "miyu::core", "hidden before");
    let second = "[log]\nlevel = \"debug\"\n[ui]\nlanguage = \"zh\"\n";
    sender.send_replace(Arc::new(config(&root, second, &[])));
    until("重写成中文", || read().contains("运行日志的级别")).await;
    until("换级别", || has("log level level=debug from=config")).await;
    until("重写成中文", || read().contains("运行日志的级别")).await;
    tracing::debug!(target: "miyu::core", "shown after");
    assert!(
        !has("hidden before") && has("shown after"),
        "{:?}",
        memory.lines()
    );

    // `MIYU_LOG` 设了：最终值一直是它，配置改了不换。
    let env = [("MIYU_LOG", "warn")];
    let pinned = config(
        &root,
        "[log]\nlevel = \"info\"\n[ui]\nlanguage = \"zh\"\n",
        &env,
    );
    levels.set(LevelFilter::WARN);
    let (sender, now) = watch::channel(Arc::new(pinned));
    tokio::spawn(follow(
        now,
        levels,
        root.clone(),
        resources(),
        None,
        Box::new(Vec::new),
    ));
    let loud = "[log]\nlevel = \"trace\"\n[ui]\nlanguage = \"en\"\n";
    sender.send_replace(Arc::new(config(&root, loud, &env)));
    // 语言那一样换了：这一份办完了。
    until("重写成英文", || read().contains("Runtime log level")).await;
    tracing::info!(target: "miyu::core", "hidden at warn");
    assert!(!has("hidden at warn"), "{:?}", memory.lines());
    assert!(!has("level=trace"), "{:?}", memory.lines());
}

/// 一份声明了一项配置的扩展包的清单。
const XCFG: &str = "[package]\nprotocol = [1, 1]\nname = { en = \"X\" }\n\n[command]\nname = \"xcfg\"\nprogram = \"miyu-nothing\"\nabout = { en = \"X\" }\n\n[settings.port]\ntype = \"int\"\ndefault = 8400\nlayers = [\"system\"]\nname = { en = \"Port\" }\n\n[ui]\n";

/// 配置清单变了（施工 F-5 补：装卸软件包以后）：语言没变也照新的清单重写，包的配置项的字照这时交回的清单。
#[tokio::test]
async fn a_changed_item_list_rewrites_the_files() {
    let scratch = Scratch::new();
    let root = scratch.root();
    let reference = root.config_reference().join("reference.toml");
    let read = || std::fs::read_to_string(&reference).unwrap_or_default();
    let (_subscriber, levels) =
        miyu_log::reloadable(Memory::new(), LevelFilter::INFO, String::new, None);
    let first = config(&root, "[ui]\nlanguage = \"en\"\n", &[]);
    let manifest = miyu_config::package::read(XCFG).expect("合写法");
    let mut found = vec![Found {
        id: "xcfg".to_string(),
        layer: miyu_store::packages::Layer::Home,
        path: root.path().join("xcfg").join("package.toml"),
        read: Ok(manifest),
        overlay_fallback: None,
    }];
    let packaged = Packaged::of(&mut found);
    let manifests = packaged.manifests.clone();
    let (sender, now) = watch::channel(Arc::new(first));
    tokio::spawn(follow(
        now,
        levels,
        root.clone(),
        resources(),
        None,
        Box::new(move || manifests.clone()),
    ));
    let second = Config::load(
        &root,
        None,
        packaged.all(),
        miyu_endpoint::config::Environment::of(&[]),
    );
    sender.send_replace(Arc::new(second));
    until("照新的清单重写", || read().contains("[xcfg]")).await;
    assert!(read().contains("port = 8400"), "{}", read());
}

/// 一个声明了搜索来源的扩展包（施工 N-5）。
const FINDER: &str = "[package]\nprotocol = [1, 1]\nname = { en = \"Finder\" }\n\n[command]\nname = \"finder\"\nprogram = \"miyu-nothing\"\nabout = { en = \"F\" }\n\n[process]\ncapabilities = [\"search\"]\n\n[[search]]\nid = \"web\"\nname = { en = \"Finder\", zh = \"查找\" }\n";

/// 扩展声明的搜索来源进「搜索服务供应商」的下拉（施工 N-5）：值是 `<包>/<编号>`，配置里写它读得进；名字照清单。
#[test]
fn an_extension_search_source_joins_the_dropdown() {
    let scratch = Scratch::new();
    let root = scratch.root();
    let mut found = vec![Found {
        id: "finder".to_string(),
        layer: miyu_store::packages::Layer::Home,
        path: root.path().join("finder").join("package.toml"),
        read: Ok(miyu_config::package::read(FINDER).expect("合写法")),
        overlay_fallback: None,
    }];
    let packaged = Packaged::as_released(&mut found);
    let all = packaged.all();
    let source = all
        .iter()
        .find(|item| item.key == miyu_config::package::SEARCH_SOURCE)
        .expect("有这一项");
    let miyu_config::Kind::Option(options) = source.kind else {
        panic!("是选项：{:?}", source.kind);
    };
    assert_eq!(options.first(), Some(&"auto"), "出厂的几家照旧在前");
    assert_eq!(options.last(), Some(&"finder/web"));
    std::fs::write(
        root.path().join("etc/config.toml"),
        "[net.search]\nsource = \"finder/web\"\n",
    )
    .expect("写得进");
    let config = Config::load(
        &root,
        None,
        all,
        miyu_endpoint::config::Environment::of(&[]),
    );
    assert_eq!(
        miyu_net::SearchSettings::from(&config.resolved().values()).source,
        "finder/web"
    );
    let words = miyu_store::human::Human::load(&resources(), "zh")
        .expect("读得出")
        .with_packages(
            packaged
                .manifests
                .iter()
                .map(|(id, manifest)| (id.as_str(), manifest)),
            "zh",
        );
    let item = words
        .item(miyu_config::package::SEARCH_SOURCE)
        .expect("有字");
    assert_eq!(
        item.options.get("finder/web").map(String::as_str),
        Some("查找")
    );
}

/// 一个提供模型驱动的扩展包（施工 MD-1）。
const GRAVITY: &str = "[package]\nprotocol = [1, 1]\nname = { en = \"Gravity\" }\n\n[command]\nname = \"gravity\"\nprogram = \"miyu-nothing\"\nabout = { en = \"G\" }\n\n[process]\ncapabilities = [\"model.driver\"]\n\n[[driver]]\nname = \"ag\"\n";

/// 扩展提供的模型驱动进「一家供应商的驱动」的下拉（施工 MD-1）：值是 `<包>/<驱动名>`，接在内置的几种后面，配置里写它读得进、没有
/// 警告；名字是「包的名字：驱动名」。
#[test]
fn an_extension_driver_joins_the_provider_dropdown() {
    let scratch = Scratch::new();
    let root = scratch.root();
    let mut found = vec![Found {
        id: "gravity".to_string(),
        layer: miyu_store::packages::Layer::Home,
        path: root.path().join("gravity").join("package.toml"),
        read: Ok(miyu_config::package::read(GRAVITY).expect("合写法")),
        overlay_fallback: None,
    }];
    let packaged = Packaged::as_released(&mut found);
    let all = packaged.all();
    let driver = all
        .iter()
        .find(|item| item.key == miyu_config::driver_ref::PROVIDER_DRIVER)
        .expect("有这一项");
    let miyu_config::Kind::Option(options) = driver.kind else {
        panic!("是选项：{:?}", driver.kind);
    };
    assert_eq!(
        options,
        ["openai-chat", "anthropic", "openai-responses", "gravity/ag"],
        "内置的照旧在前"
    );
    std::fs::write(
        root.path().join("etc/config.toml"),
        "[providers.g]\ndriver = \"gravity/ag\"\n",
    )
    .expect("写得进");
    let config = Config::load(
        &root,
        None,
        all,
        miyu_endpoint::config::Environment::of(&[]),
    );
    assert_eq!(
        miyu_models::settings::ProviderSettings::at(&config.resolved().values(), &["g"]).driver,
        Some("gravity/ag".to_string())
    );
    let words = miyu_store::human::Human::load(&resources(), "zh")
        .expect("读得出")
        .with_packages(
            packaged
                .manifests
                .iter()
                .map(|(id, manifest)| (id.as_str(), manifest)),
            "zh",
        );
    let item = words
        .item(miyu_config::driver_ref::PROVIDER_DRIVER)
        .expect("有字");
    assert_eq!(
        item.options.get("gravity/ag").map(String::as_str),
        Some("Gravity: ag")
    );
}
