//! 登记的全部配置清单（`internal/blueprint/config.md`「守着它的」，施工 8-1）：清单写得对（键不重复、不互为前缀、合写法，
//! 默认值过自己的校验）；中文、英文、日文里每一项都有名字、说明，选项、用到的页和组都有名字，资源里没有多出来的；
//! 照源码树的资源生成的两份 Schema、参考文件和样本 `internal/designs/samples/config/` 逐字节一样（中文、英文），日文也
//! 生成得出来。

use std::path::{Path, PathBuf};

use miyu_config::ConfigWords;
use miyu_core::settings::{FILES, Packaged, items, render};
use miyu_store::human::Human;
use miyu_store::packages::Packages;
use miyu_store::resources::ResourceRoot;

/// 出厂带的语言。
const LANGUAGES: [&str; 3] = ["zh", "en", "ja"];

/// 仓库的根。
fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// 出厂带的软件包拼好的配置项（施工 9-1 下）：真核心起来时也带着它们。照发行包的样子，程序都在 `miyu` 旁边（施工 F-6 上：
/// 不照跑测试的这台机器上程序在不在算）。
fn shipped() -> Packaged {
    let mut found = Packages::shipped(&ResourceRoot::at(repository().join("resources"))).read();
    Packaged::as_released(&mut found)
}

/// 这种语言的字，照源码树的资源目录读，并进出厂的包的字。
fn words(language: &str) -> Human {
    let packaged = shipped();
    Human::load(&ResourceRoot::at(repository().join("resources")), language)
        .unwrap_or_else(|error| panic!("{language} 的字读得出来：{error}"))
        .with_packages(
            packaged
                .manifests
                .iter()
                .map(|(id, manifest)| (id.as_str(), manifest)),
            language,
        )
}

/// 生成的文件 `name` 在这种语言下的样本：`config.schema.json` 的中文是 `config.schema.zh.json`。
fn sample(name: &str, language: &str) -> PathBuf {
    let (stem, extension) = name.rsplit_once('.').expect("有扩展名");
    repository()
        .join("internal/designs/samples/config")
        .join(format!("{stem}.{language}.{extension}"))
}

#[test]
fn the_registered_list_is_well_formed() {
    let items = items();
    assert_eq!(miyu_config::list::check(&items), Vec::<String>::new());
    let affinity = items
        .iter()
        .find(|item| item.key == "providers.<id>.session_affinity")
        .expect("会话亲和性");
    assert!(!affinity.ui.hidden);
    assert_eq!(affinity.ui.control.as_str(), "toggle");
    let keys: Vec<&str> = items.iter().map(|item| item.key).collect();
    assert_eq!(
        keys,
        [
            "ui.language",
            "ui.startup",
            "ui.head",
            "ui.welcomed",
            "ui.status_words",
            "persona.default",
            "preset.default",
            "usage.currency",
            "terminal.persona",
            "terminal.preset",
            "terminal.idle_new_after",
            "clicall.tools.<name>",
            "clicall.mcp.<id>",
            "features.<name>",
            "commands.<id>.access",
            "profile.preferred_reply_language",
            "profile.name",
            "profile.about",
            "permission.start_read_only",
            "external.bindings.<external>",
            "models.chat",
            "models.vision",
            "models.embedding",
            "pools.<id>.models",
            "pools.<id>.strategy",
            "pools.<id>.subagent",
            "pools.<id>.description",
            "pools.lite.subagent",
            "pools.normal.subagent",
            "pools.flagship.subagent",
            "providers.<id>.name",
            "providers.<id>.driver",
            "providers.<id>.base_url",
            "providers.<id>.key",
            "providers.<id>.headers",
            "providers.<id>.session_affinity",
            "providers.<id>.catalog",
            "providers.<id>.price_multiplier",
            "providers.<id>.local",
            "providers.<id>.cache",
            "providers.<id>.package",
            "providers.<id>.models.<model>.window",
            "providers.<id>.models.<model>.catalog",
            "providers.<id>.models.<model>.max_output",
            "providers.<id>.models.<model>.inputs",
            "providers.<id>.models.<model>.tools",
            "providers.<id>.models.<model>.reasoning",
            "providers.<id>.models.<model>.effort",
            "providers.<id>.models.<model>.temperature",
            "providers.<id>.models.<model>.price_multiplier",
            "providers.<id>.models.<model>.price.input",
            "providers.<id>.models.<model>.price.output",
            "providers.<id>.models.<model>.price.cache_read",
            "providers.<id>.models.<model>.price.cache_write",
            "providers.<id>.models.<model>.price.currency",
            "providers.<id>.quota.url",
            "models.catalog.update",
            "models.catalog.url",
            "models.catalog.every",
            "models.cooldown.rate_limited.base",
            "models.cooldown.rate_limited.max",
            "models.cooldown.retryable.base",
            "models.cooldown.retryable.max",
            "models.cooldown.auth.base",
            "models.cooldown.auth.max",
            "models.cooldown.quota.base",
            "models.cooldown.quota.max",
            "compaction.auto",
            "compaction.line",
            "compaction.prepare",
            "jobs.max_running",
            "memory.extract_idle",
            "memory.extract_turns",
            "memory.extract_max_turns",
            "memory.extract_max_wait",
            "memory.merge_every",
            "memory.dream_keep",
            "show.system_hint",
            "net.search.source",
            "net.search.exa.key",
            "net.search.anysearch.key",
            "net.search.deepseek.key",
            "net.search.tavily.key",
            "net.search.brave.key",
            "net.search.searxng.url",
            "net.internal_domains",
            "packages.source",
            "packages.mirrors",
            "packages.hold",
            "packages.other_systems",
            "packages.sources.<id>.url",
            "packages.sources.<id>.key",
            "core.idle_exit",
            "core.workers",
            "log.level",
            "permission.confirm.timeout",
            "skills.external.enabled",
            "skills.external.dirs"
        ],
        "照登记的先后"
    );
}

/// 一个组只在一页上（施工 5-16 下补）：头照 `config.schema` 的 `groups` 挂项，组照先出现的那一项定页；同一个组名挂在两页上，
/// 后一页的那几项就没地方挂（X-36 的放行表挂在「通用」的 `sandbox` 组上，当时「隐私与安全」那一页的沙盒强度画不出来）。
/// 没有「隐私与安全」这一页了（施工 UX-2，2026-12-05 项目主人定）：剩下的「确认的倒计时」挪到「高级」页，「权限」一组排在「运行
/// 日志」后面、「读别的目录里的技能」前面；页照先出现的项排，别的页的先后不变。
#[test]
fn the_privacy_page_is_gone_and_confirmations_live_under_advanced() {
    let items = items();
    assert!(items.iter().all(|item| item.ui.page != "privacy"));
    let mut pages: Vec<&str> = Vec::new();
    let mut advanced: Vec<&str> = Vec::new();
    for item in &items {
        if !pages.contains(&item.ui.page) {
            pages.push(item.ui.page);
        }
        if item.ui.page == "advanced" && !advanced.contains(&item.ui.group) {
            advanced.push(item.ui.group);
        }
    }
    // 原来是 通用、用户、隐私与安全、高级、模型、软件包：只少了那一页，别的先后不变。
    assert_eq!(pages, ["general", "user", "advanced", "models", "packages"]);
    let at = |group: &str| advanced.iter().position(|seen| *seen == group);
    assert!(at("log") < at("permission"), "{advanced:?}");
    assert!(
        at("permission") < advanced.len().checked_sub(1),
        "{advanced:?}"
    );
}

#[test]
fn a_group_belongs_to_one_page() {
    let mut pages = std::collections::BTreeMap::new();
    for item in items() {
        let page = *pages.entry(item.ui.group).or_insert(item.ui.page);
        assert_eq!(
            page, item.ui.page,
            "{} 的组 {} 已经在 {page} 页上",
            item.key, item.ui.group
        );
    }
}

#[test]
fn every_language_names_every_item_and_nothing_more() {
    for language in LANGUAGES {
        // 直接读文件：找不到的语言会退回英文，经 `Human::load` 查不出日文缺了。
        let file = repository().join(format!("resources/core/human/{language}.json"));
        let text = std::fs::read_to_string(&file).expect("读得到");
        let json: serde_json::Value = serde_json::from_str(&text).expect("是 JSON");
        let config: ConfigWords =
            serde_json::from_value(json["config"].clone()).expect("配置那一格写法对");
        // 出厂的包的项一起查：它们用到的页（「软件包」）资源里要有名字；它们自己的名字、说明和组名在清单里，资源里没有不算。
        let packaged = shipped();
        let mut own: Vec<String> = packaged
            .items
            .iter()
            .map(|item| item.key.to_string())
            .collect();
        own.extend(
            packaged
                .manifests
                .iter()
                .map(|(id, _)| format!("组 {id}：")),
        );
        // 包的「启用」（施工 UX-1）不在清单里（不写在配置文件里），字照带占位的那一项对。
        let listed: Vec<_> = items()
            .into_iter()
            .chain(packaged.items.iter().cloned())
            .chain(miyu_config::package::enabled::ITEMS.iter().cloned())
            .collect();
        let mut problems = miyu_config::words::check(&listed, &config);
        problems.retain(|problem| !own.iter().any(|own| problem.contains(own.as_str())));
        assert_eq!(problems, Vec::<String>::new(), "{language}");
    }
}

#[test]
fn generated_files_match_the_samples_byte_for_byte() {
    for language in ["zh", "en"] {
        let rendered = render(&shipped().all(), &words(language));
        for (name, text) in FILES.into_iter().zip(rendered) {
            let text = text.unwrap_or_else(|error| panic!("{language} {name}：{error}"));
            let path = sample(name, language);
            // 样本照真核心起来时那样生成（施工 9-1 下起带出厂的包）；有意改了的，设 `MIYU_SAMPLE_WRITE=1` 跑一遍重写。
            if std::env::var_os("MIYU_SAMPLE_WRITE").is_some() {
                std::fs::write(&path, &text).expect("写得进样本");
                continue;
            }
            let expected = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} 读不到：{error}", path.display()));
            assert_eq!(text, expected, "{language} {name} 和样本不一样");
        }
    }
}

#[test]
fn japanese_has_every_sentence_the_files_need() {
    for text in render(&shipped().all(), &words("ja")) {
        let text = text.expect("日文的字齐全");
        assert!(text.contains("表示言語"), "{text}");
    }
}

/// 施工 8-8 补：四个挡位从清单里拿掉了，写了的照不认识的键警告（原样留在文件里，`config.md` 第四条）；池的两项读得进，说明
/// 不是一行英文的 `bad_format`。
#[test]
fn tiers_are_unknown_now_and_pools_take_the_two_new_items() {
    use miyu_config::Layer;
    use miyu_config::problem::Code;
    let parse =
        |source: &str| miyu_config::parse::parse(&items(), Layer::System, source).expect("写法对");
    let parsed = parse(
        "[models.tiers]\nlite = \"a/m\"\ncheap = \"@p\"\n\n[pools.p]\nmodels = []\nsubagent = true\ndescription = \"Quick lookups.\"\n",
    );
    let problems: Vec<(Code, Option<&str>)> = parsed
        .problems
        .iter()
        .map(|problem| (problem.code, problem.key.as_deref()))
        .collect();
    assert_eq!(
        problems,
        [
            (Code::UnknownKey, Some("models.tiers.lite")),
            (Code::UnknownKey, Some("models.tiers.cheap")),
        ]
    );
    assert_eq!(
        parsed.entries["pools.p.subagent"].value,
        miyu_config::Value::Bool(true)
    );
    let parsed = parse("[pools.p]\nmodels = []\ndescription = \"快速查东西的池\"\n");
    let codes: Vec<Code> = parsed.problems.iter().map(|problem| problem.code).collect();
    assert_eq!(codes, [Code::BadFormat], "说明要写英文");
}

/// 施工 O-17：一个包在清单 `[settings]` 里声明的列表项，照接入QQ 的白名单成员（`onebot.whitelist`，O-20 起在它自己的清单里）
/// 写的夹具（施工 S-6 下：接入QQ 搬出了核心仓库，改成测试自己放的包 `relay`）：读得出，不写是没有；只能写在系统配置、当场
/// 生效、界面是列表，在「软件包」那一页、这个包那一组；不是列表的、元素不是字的、空的、超过 128 个字的报问题，128 个字的照收；
/// 没声明的键不认。核心自己不声明包的项（声明了，清单的 `[settings]` 整份报 `settings_taken`）。
fn relay() -> Packaged {
    let dir = std::env::temp_dir().join(format!("miyu-core-relay-{}", std::process::id()));
    let package = dir.join("packages/relay");
    std::fs::create_dir_all(&package).expect("建得了");
    std::fs::write(
        package.join("package.toml"),
        "[package]\nprotocol = [1, 1]\nname = { en = \"Relay\" }\n\n[command]\nname = \"relay\"\nprogram = \"miyu-no-such-program-anywhere\"\nabout = { en = \"R\" }\n\n[process]\n\n[settings.whitelist]\ntype = \"list\"\nelement = \"text\"\nmax = 128\nlayers = [\"system\"]\napplies = \"now\"\nname = { en = \"Whitelist\" }\n",
    )
    .expect("写得进");
    let mut found = Packages::shipped(&ResourceRoot::at(&dir)).read();
    if let Err(error) = std::fs::remove_dir_all(&dir) {
        eprintln!("临时目录没删掉：{error}");
    }
    Packaged::as_released(&mut found)
}

#[test]
fn a_package_list_setting_is_a_system_list_of_identities() {
    use miyu_config::problem::Code;
    use miyu_config::{Applies, Control, Kind, Layer, Value, Values};
    assert!(
        items().iter().all(|item| !item.key.starts_with("relay.")),
        "核心不替包声明"
    );
    let listed = relay().all();
    let item = listed
        .iter()
        .find(|item| item.key == "relay.whitelist")
        .expect("包声明了");
    assert_eq!(item.kind, Kind::List(&Kind::Text { max: 128 }));
    assert_eq!(item.default, None);
    assert_eq!(item.layers, [Layer::System]);
    assert_eq!(item.applies, Applies::Now);
    assert_eq!(
        (item.ui.page, item.ui.group, item.ui.control),
        ("packages", "relay", Control::List),
        "包的配置项在「软件包」那一页、这个包那一组（施工 F-6 上：「接入」页去掉了）"
    );
    let parse = |layer: Layer, source: &str| {
        miyu_config::parse::parse(&listed, layer, source).expect("写法对")
    };
    let codes = |layer: Layer, source: &str| -> Vec<Code> {
        parse(layer, source)
            .problems
            .iter()
            .map(|problem| problem.code)
            .collect()
    };
    let values = Values::defaults(&listed);
    assert_eq!(values.get("relay.whitelist"), None, "不写是没有");
    let parsed = parse(
        Layer::System,
        "[relay]\nwhitelist = [\"qq:20017\", \"qq:10002\"]\n",
    );
    assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
    assert_eq!(
        parsed.entries["relay.whitelist"].value,
        Value::List(
            vec![
                Value::Text("qq:20017".into()),
                Value::Text("qq:10002".into())
            ]
            .into()
        )
    );
    assert_eq!(
        codes(Layer::System, "[relay]\nwhitelist = []\n"),
        Vec::<Code>::new(),
        "空表照收"
    );
    assert_eq!(
        codes(Layer::Project, "[relay]\nwhitelist = [\"qq:20017\"]\n"),
        [Code::WrongLayer],
        "只能写在系统配置"
    );
    assert_eq!(
        codes(Layer::System, "[relay]\nwhitelist = \"qq:20017\"\n"),
        [Code::WrongType]
    );
    assert_eq!(
        codes(Layer::System, "[relay]\nwhitelist = [20017]\n"),
        [Code::WrongType]
    );
    assert_eq!(
        codes(Layer::System, "[relay]\nwhitelist = [\"\"]\n"),
        [Code::BadFormat]
    );
    let longest = format!("qq:{}", "1".repeat(125));
    assert_eq!(
        codes(
            Layer::System,
            &format!("[relay]\nwhitelist = [\"{longest}\"]\n")
        ),
        Vec::<Code>::new()
    );
    assert_eq!(
        codes(
            Layer::System,
            &format!("[relay]\nwhitelist = [\"{longest}1\"]\n")
        ),
        [Code::BadFormat],
        "超过 128 个字"
    );
    assert_eq!(
        codes(Layer::System, "[relay]\ntrusted = [\"qq:20017\"]\n"),
        [Code::UnknownKey],
        "没声明的键不认（施工 O-27 改名以后接入QQ 的旧键 trusted 照这一条）"
    );
}

/// 核心替内置包声明的配置项（施工 F-4，设计 30 第七节）：挂在「软件包」那一页、这个包那一组；包没装的照样认（写了不报不认识），
/// 只是设置页不画。
#[test]
fn builtin_package_settings_follow_their_package() {
    let installed = shipped().all();
    let owned: Vec<_> = installed
        .iter()
        .filter(|item| item.key.starts_with("memory."))
        .collect();
    assert_eq!(
        owned.len(),
        6,
        "抽取的两项（整理用的模型施工 Q-2 去掉了）、一直不闲的会话抽取的两项（施工 E-5）、合并的间隔（施工 R-7 上；会话数施工 E-9 拆了）、整理会话留几趟（施工 D-1 下）"
    );
    for item in owned {
        assert_eq!(
            (item.ui.page, item.ui.group, item.ui.package),
            ("packages", "base-memory", Some("base-memory")),
            "{}",
            item.key
        );
        assert!(!item.ui.hidden, "{}", item.key);
    }
    let mut found = Packages::shipped(&ResourceRoot::at(repository().join("resources"))).read();
    found.retain(|one| one.id != "base-memory");
    let absent = Packaged::as_released(&mut found).all();
    let memory: Vec<_> = absent
        .iter()
        .filter(|item| item.key.starts_with("memory."))
        .collect();
    assert!(!memory.is_empty(), "没装的照样认");
    assert!(memory.iter().all(|item| item.ui.hidden), "没装的设置页不画");
    assert!(
        absent
            .iter()
            .filter(|item| !item.key.starts_with("memory."))
            .zip(
                installed
                    .iter()
                    .filter(|item| !item.key.starts_with("memory."))
            )
            .all(|(one, other)| one.ui.hidden == other.ui.hidden),
        "别的包的照旧"
    );
}

/// 「软件包」那一页上核心替包登记的配置项写明归哪个包（施工 F-14）：联网搜索的几项归 `net`（组是 `net`、`net_keys`），展示的
/// 那一句归 `basesystem`（施工 D-5 补二），软件源那一组不归哪个包；头照它把配置挪进包的信息页，不再拿组名当包名。
#[test]
fn core_items_on_the_packages_page_say_which_package() {
    for item in shipped().all() {
        if item.ui.page != "packages" {
            continue;
        }
        // 键照前缀、包照编号（施工 PN-3、PN-5）：出厂包改名成 `base-*`，键不跟着变。
        let wanted = if item.key.starts_with("net.") {
            Some("base-net")
        } else if item.key.starts_with("memory.") {
            Some("base-memory")
        } else if item.key.starts_with("show.") {
            Some("base-show")
        } else if item.key.starts_with("basesystem.") {
            Some("basesystem")
        } else if item.key.starts_with("packages.") {
            None
        } else {
            continue;
        };
        assert_eq!(item.ui.package, wanted, "{}", item.key);
    }
}

/// 核心空闲退不退（施工 Z-1 上，`12-进程形态与分发.md` 第二节）：`core.idle_exit`，分钟，默认 0 是不退，只在系统那一层。
#[test]
fn the_core_stays_up_unless_an_idle_limit_is_set() {
    let item = items()
        .into_iter()
        .find(|item| item.key == "core.idle_exit")
        .expect("登记了 core.idle_exit");
    assert_eq!(item.default, Some(miyu_config::Value::Int(0)), "默认不退");
    assert_eq!(item.layers, [miyu_config::Layer::System], "只在系统那一层");
}
