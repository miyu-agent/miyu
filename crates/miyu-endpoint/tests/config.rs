//! 读配置（施工 8-2，`internal/blueprint/config.md`「协议」「守着它的」）：真核心照磁盘上的几份配置起来。握手的 `language`
//! （`auto` 照头报的系统语言，`zh`、`ja`、别的）、`config_errors`；`config.schema`、`config.get`（`cwd`、`all`、`files`、
//! `problems`）、`config.check` 的样子和报错的话；不认识的键；造会话时开局只读照配置、照信任着的项目配置。

use serde_json::{Value, json};

use miyu_kernel::event::{Body, Level};
use miyu_session::testkit::Script;
use miyu_store::config_file::version;

use crate::support::*;

/// 用不着模型。
fn script() -> Script {
    Script::new([])
}

/// 握手，头报的系统语言是 `locale`（没有的不报），交回回应。
async fn hello(client: &mut Client, locale: Option<&str>) -> Value {
    let mut params = json!({
        "protocol": [1, 1],
        "head": {"kind": "test", "version": "0.0.0"},
        "token": TOKEN,
    });
    if let Some(locale) = locale {
        params["locale"] = json!(locale);
    }
    client.call("hello-1", "hello", params).await
}

#[tokio::test]
async fn hello_says_the_language_by_the_setting_or_the_system() {
    let home = Home::new();
    let core = home.core_configured(&script(), None, &[]);
    for (locale, language) in [
        (Some("zh-CN"), "zh"),
        (Some("ja_JP.UTF-8"), "ja"),
        (Some("fr-FR"), "en"),
        (None, "en"),
    ] {
        let mut client = Client::connect(core.clone());
        let reply = hello(&mut client, locale).await;
        assert_eq!(reply["result"]["language"], json!(language), "{locale:?}");
        assert!(
            reply["result"].get("config_errors").is_none(),
            "没有错误不写"
        );
    }
    home.write("etc/config.toml", "[ui]\nlanguage = \"en\"\n");
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    let reply = hello(&mut client, Some("zh-CN")).await;
    assert_eq!(reply["result"]["language"], "en", "定了的照定的");
    let refused = client.call("c1", "no.such", json!({})).await;
    assert_eq!(
        refused["error"]["message"], "Method not found.",
        "拒绝的话也照它"
    );
    home.write("etc/config.toml", "[ui]\nlanguage = \"ja\"\n");
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    assert_eq!(
        hello(&mut client, Some("zh-CN")).await["result"]["language"],
        "ja"
    );
    let refused = client.call("c1", "no.such", json!({})).await;
    assert_eq!(
        refused["error"]["message"], "Method not found.",
        "日文的拒绝照英文"
    );
}

#[tokio::test]
async fn hello_counts_errors_but_not_warnings() {
    let home = Home::new();
    home.write(
        "etc/config.toml",
        "[log]\nlevel = \"verbose\"\n\n[ui]\nlangauge = \"zh\"\nlanguage = 3\n",
    );
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    assert_eq!(hello(&mut client, None).await["result"]["config_errors"], 2);
}

/// 几个字之一或者一个模型（施工 R-5 补）：类型是 `model_or`，列出那几个字和它们的名字，控件是手写的。名字、说明、选项的名字照
/// 项目主人定的（施工 R-5 再补）；没接本机的那一路的核心（没装内置语义模型的包），「内置模型」后面没有暗字、选不了（施工
/// R-5 三补）。
#[tokio::test]
async fn a_model_or_item_lists_its_words() {
    let home = Home::new();
    let data = crate::support::providers::data(crate::support::providers::profiles(json!({})));
    let mut client = Client::connect(crate::support::providers::core(&home, &[], data));
    hello(&mut client, Some("zh-CN")).await;
    let reply = client
        .call("c1", "config.schema", json!({"keys": ["models.embedding"]}))
        .await;
    let item = &reply["result"]["items"][0];
    assert_eq!(item["type"], "model_or", "{reply}");
    assert_eq!(item["control"], "text");
    assert_eq!(
        (item["name"].as_str(), item["description"].as_str()),
        (
            Some("语义模型"),
            Some(
                "提高记忆、知识库等内容的检索质量。只有内置模型会自动联想记忆和知识库，换成其他模型后只在搜索时使用。"
            )
        )
    );
    assert_eq!(
        item["options"],
        json!([
            {"name": "内置模型", "value": "local", "available": false},
            {"name": "关", "value": "off"}
        ])
    );
}

#[tokio::test]
async fn the_schema_lists_the_items_in_the_language_of_the_connection() {
    let home = Home::new();
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    hello(&mut client, Some("zh-CN")).await;
    let reply = client
        .call("c1", "config.schema", json!({"keys": ["ui.language"]}))
        .await;
    assert_eq!(
        reply["result"],
        json!({"groups":[{"id":"display","name":"显示","name_en":"Display","page":"general"}],"items":[{"applies":"now","common":true,"control":"select","default":"auto","description":"终端界面、网页界面和命令行显示的文字使用哪种语言。「跟随系统」表示跟随终端或浏览器的语言。","group":"display","key":"ui.language","layers":["system"],"name":"界面语言","name_en":"Interface language","options":[{"name":"跟随系统","value":"auto"},{"name":"中文","value":"zh"},{"name":"English","value":"en"},{"name":"日本語","value":"ja"}],"page":"general","type":"option"}],"pages":[{"id":"general","name":"通用"}]}),
        "和图纸的例子一字不差"
    );
    let all = client.call("c2", "config.schema", json!({})).await;
    let keys: Vec<&str> = all["result"]["items"]
        .as_array()
        .expect("有项")
        .iter()
        .map(|item| item["key"].as_str().expect("有键"))
        // 出厂的包各一项「启用」（施工 UX-1），排在最后，`package_enabled.rs` 另测。
        .filter(|key| miyu_config::package::enabled::id_of(key).is_none())
        .collect();
    assert_eq!(
        keys,
        [
            "ui.language",
            "ui.startup",
            "ui.head",
            "ui.welcomed",
            "ui.status_words",
            "permission.start_read_only",
            "profile.preferred_reply_language",
            "profile.name",
            "profile.about",
            "log.level"
        ]
    );
    let welcomed = &all["result"]["items"][3];
    assert_eq!(welcomed["hidden"], true, "设置页不画（施工 8-11 四补）");
    // 运行状态行的自定义词（施工 RW-1）：通用页自己一组，文字的列表。
    let words = &all["result"]["items"][4];
    let shape = [&words["type"], &words["group"], &words["page"]];
    assert_eq!(
        shape,
        [&json!("list"), &json!("status_line"), &json!("general")]
    );
    let switch = &all["result"]["items"][5];
    assert_eq!(switch["type"], "bool");
    assert_eq!(switch["tighten"], "true_only");
    assert_eq!(switch["control"], "toggle");
    assert_eq!(switch["applies"], "new_session");
    assert!(switch.get("options").is_none());
    assert_eq!(
        all["result"]["items"][8]["control"], "textarea",
        "更多描述是几行的框（施工 P-9 三补）"
    );
    let language = &all["result"]["items"][6];
    assert_eq!(language["control"], "combo", "下拉加手写（施工 P-9 补）");
    assert_eq!(
        language["common"], true,
        "和称呼一样标常用：头把常用项排在组里前面，回复语言才排得到第一（2026-10-17）"
    );
    assert_eq!(language["type"], "text");
    assert_eq!(language["max"], 64);
    assert_eq!(
        language["suggestions"][0], "简体中文",
        "中文的连接，简体中文排第一"
    );
    assert_eq!(language["suggestions"].as_array().map(Vec::len), Some(15));
    assert!(
        all["result"]["items"][8].get("suggestions").is_none(),
        "别的控件不带建议值"
    );
    assert_eq!(all["result"]["items"][9]["env"], "MIYU_LOG");
    assert_eq!(
        all["result"]["pages"],
        json!([{"id":"general","name":"通用"},{"id":"user","name":"用户"},{"id":"advanced","name":"高级"},{"id":"packages","name":"软件包"}]),
        "端点自己那一份清单照它的先后（施工 AUD-4 去掉 `permission.level` 以后，端点自己没有「隐私与安全」那一页的项了）；出厂的包的「启用」在最后的「软件包」页（施工 UX-1）"
    );
}

#[tokio::test]
async fn unknown_keys_are_refused_with_the_nearest_ones() {
    let home = Home::new();
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    hello(&mut client, Some("zh-CN")).await;
    for method in ["config.schema", "config.get"] {
        let reply = client
            .call(
                "c1",
                method,
                json!({"keys": ["ui.langauge", "ui.language", "no.such"]}),
            )
            .await;
        assert_eq!(reason(&reply), Some("unknown_config_key"), "{method}");
        assert_eq!(reply["error"]["message"], "配置项不存在。");
        assert_eq!(
            reply["error"]["data"]["problems"],
            json!([
                {"code":"unknown_key","key":"ui.langauge","level":"error","message":"配置项 ui.langauge 不存在。是否应为 ui.language？","suggest":"ui.language"},
                {"code":"unknown_key","key":"no.such","level":"error","message":"配置项 no.such 不存在。"},
            ]),
            "{method}"
        );
    }
}

#[tokio::test]
async fn get_says_every_value_and_where_it_came_from() {
    let home = Home::new();
    let system = "#:schema ../state/config/config.schema.json\n\n[log]\nlevel = \"debug\"\n\n[ui]\nlanguage = \"zh\"\n";
    home.write("etc/config.toml", system);
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    hello(&mut client, Some("zh-CN")).await;
    let reply = client.call("c1", "config.get", json!({})).await;
    // 出厂的包各一项「启用」（施工 UX-1），来源是 `package`，`package_enabled.rs` 另测。
    let mut items = reply["result"]["items"].clone();
    if let Some(items) = items.as_object_mut() {
        items.retain(|key, _| miyu_config::package::enabled::id_of(key).is_none());
    }
    assert_eq!(
        items,
        json!({
            "log.level": {"origin": {"file": "etc/config.toml", "layer": "system", "line": 4}, "value": "debug"},
            "permission.start_read_only": {"origin": {"layer": "default"}, "value": false},
            "ui.language": {"origin": {"file": "etc/config.toml", "layer": "system", "line": 7}, "value": "zh"},
            "ui.startup": {"origin": {"layer": "default"}, "value": "new"},
            "ui.head": {"origin": {"layer": "default"}, "value": "tui"},
            "ui.welcomed": {"origin": {"layer": "default"}, "value": false},
        })
    );
    assert_eq!(
        reply["result"]["files"],
        json!({
            "secrets": {"file": "etc/private/secrets.toml"},
            "system": {"file": "etc/config.toml", "version": version(system.as_bytes())},
        })
    );
    assert_eq!(reply["result"]["problems"], json!([]));
    let one = client
        .call(
            "c2",
            "config.get",
            json!({"keys": ["ui.language"], "all": true}),
        )
        .await;
    assert_eq!(
        one["result"]["items"],
        json!({"ui.language": {
            "layers": [
                {"origin": {"file": "etc/config.toml", "layer": "system", "line": 7}, "used": true, "value": "zh"},
                {"origin": {"layer": "default"}, "used": false, "value": "auto"},
            ],
            "origin": {"file": "etc/config.toml", "layer": "system", "line": 7},
            "value": "zh",
        }})
    );
}

#[tokio::test]
async fn missing_files_have_no_version_and_the_environment_wins() {
    let home = Home::new();
    home.write("etc/config.toml", "log.level = \"info\"\n");
    let core = home.core_configured(&script(), None, &[("MIYU_LOG", "trace")]);
    let mut client = Client::connect(core);
    hello(&mut client, None).await;
    let reply = client
        .call(
            "c1",
            "config.get",
            json!({"keys": ["log.level"], "all": true}),
        )
        .await;
    assert_eq!(reply["result"]["files"]["secrets"]["version"], Value::Null);
    let level = &reply["result"]["items"]["log.level"];
    assert_eq!(level["origin"], json!({"layer": "env", "name": "MIYU_LOG"}));
    assert_eq!(level["value"], "trace");
    assert_eq!(level["layers"][0]["used"], true);
    assert_eq!(level["layers"][1]["origin"]["layer"], "system");
}

#[tokio::test]
async fn a_broken_item_is_dropped_and_reported_with_what_is_used() {
    let home = Home::new();
    home.write(
        "etc/config.toml",
        "[log]\nlevel = \"verbose\"\n[ui]\nlanguage = \"zh\"\n\n\nlangauge = \"zh\"\n[permission]\nstart_read_only = \"yes\"\n",
    );
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    hello(&mut client, Some("zh-CN")).await;
    let reply = client.call("c1", "config.get", json!({})).await;
    assert_eq!(
        reply["result"]["items"]["ui.language"]["value"], "zh",
        "别的照用"
    );
    assert_eq!(
        reply["result"]["items"]["log.level"]["origin"],
        json!({"layer": "default"})
    );
    assert_eq!(
        reply["result"]["problems"],
        json!([
            {"code":"not_an_option","column":9,"expected":"error、warn、info、debug、trace 或 off","file":"etc/config.toml","got":"\"verbose\"","key":"log.level","level":"error","line":2,
             "message":"log.level 只能是 error、warn、info、debug、trace 或 off，当前为 \"verbose\"。可以改为其中一个，例如 log.level = \"info\"。暂用 \"info\"（默认值）。",
             "using":{"from":"default","value":"info"}},
            {"code":"unknown_key","column":1,"file":"etc/config.toml","got":"2 个字符的字符串","key":"ui.langauge","level":"warning","line":7,
             "message":"配置项 ui.langauge 不存在。是否应为 ui.language？已忽略这一行。","suggest":"ui.language"},
            {"code":"wrong_type","column":19,"expected":"true 或 false","file":"etc/config.toml","got":"\"yes\"","key":"permission.start_read_only","level":"error","line":9,
             "message":"permission.start_read_only 必须是 true 或 false，当前为 \"yes\"。可以改为 permission.start_read_only = true。暂用 false（默认值）。",
             "using":{"from":"default","value":false}},
        ])
    );
}

#[tokio::test]
async fn a_file_that_cannot_be_read_is_used_as_nothing() {
    let home = Home::new();
    home.write("etc/config.toml", "[ui]\nlanguage = \"zh\n");
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    hello(&mut client, None).await;
    let reply = client.call("c1", "config.get", json!({})).await;
    assert_eq!(reply["result"]["items"]["ui.language"]["value"], "auto");
    let problem = &reply["result"]["problems"][0];
    assert_eq!(problem["code"], "syntax");
    assert_eq!(problem["using"], json!({"from": "nothing"}));
    assert_eq!(
        (problem["line"].clone(), problem["key"].clone()),
        (json!(2), Value::Null)
    );
    let message = problem["message"].as_str().expect("有话");
    assert!(
        message.starts_with("Not valid TOML: ") && message.ends_with(". File ignored."),
        "{message}"
    );
}

#[tokio::test]
async fn check_looks_at_a_text_without_using_it() {
    let home = Home::new();
    home.write("etc/config.toml", "permission.start_read_only = true\n");
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    hello(&mut client, Some("en")).await;
    let check = |id: &'static str, layer: &'static str, text: &'static str| json!({"id": id, "layer": layer, "text": text});
    let mut asked = Vec::new();
    for params in [
        check("c1", "system", "[log]\nlevel = \"verbose\"\n"),
        check("c2", "project", "[log]\nlevel = \"debug\"\n"),
        check("c3", "project", "[permission]\nstart_read_only = false\n"),
        check("c4", "system", "ui.language = \"zh\"\n"),
    ] {
        let id = params["id"].as_str().expect("有编号").to_string();
        let reply = client
            .call(
                &id,
                "config.check",
                json!({"layer": params["layer"], "text": params["text"]}),
            )
            .await;
        asked.push(reply["result"]["problems"].clone());
    }
    let messages: Vec<Value> = asked
        .iter()
        .map(|problems| {
            json!(
                problems
                    .as_array()
                    .expect("是数组")
                    .iter()
                    .map(|p| p["message"].clone())
                    .collect::<Vec<_>>()
            )
        })
        .collect();
    assert_eq!(
        messages,
        [
            json!([
                "log.level must be error, warn, info, debug, trace or off, not \"verbose\". Write one of them, e.g. log.level = \"info\". Using \"info\" (the default) for now."
            ]),
            json!([
                "log.level can only be set in the system config; it has no effect in a project config. Move it to the system config."
            ]),
            json!([
                "A project config can only make limits stricter. permission.start_read_only is true, and false here is looser, so it has no effect."
            ]),
            json!([]),
        ]
    );
    assert!(asked[0][0].get("file").is_none(), "查的是一段字，不是文件");
    assert_eq!(
        (asked[2][0]["line"].clone(), asked[2][0]["column"].clone()),
        (json!(2), json!(19))
    );
    let bad = client
        .call(
            "c5",
            "config.check",
            json!({"layer": "nowhere", "text": ""}),
        )
        .await;
    assert_eq!(reason(&bad), Some("bad_params"));
    let syntax = client
        .call(
            "c6",
            "config.check",
            json!({"layer": "system", "text": "a = "}),
        )
        .await;
    assert_eq!(syntax["result"]["problems"][0]["code"], "syntax");
    assert!(syntax["result"]["problems"][0].get("using").is_none());
}

#[tokio::test]
async fn a_session_starts_read_only_when_the_setting_says_so() {
    let home = Home::new();
    let cwd = home.work.to_string_lossy().into_owned();
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    hello(&mut client, None).await;
    let plain = client.create("c1", &cwd).await;
    home.write("etc/config.toml", "[permission]\nstart_read_only = true\n");
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    hello(&mut client, None).await;
    let strict = client.create("c2", &cwd).await;
    let read_only = |session: &str| match &home.log(session)[0].body {
        Body::SessionCreated(created) => created.permission.read_only,
        other => panic!("第一条是 session.created：{other:?}"),
    };
    assert!(!read_only(&plain), "默认不是");
    assert!(read_only(&strict), "系统配置打开了");
}

/// 新会话都从完全放开开局（A16，施工 LV-1）：系统配置里还写着去掉了的 `permission.level`（施工 AUD-4）的也一样，那一行只是
/// 不认识的键。
#[tokio::test]
async fn new_sessions_open_at_full() {
    let home = Home::new();
    let cwd = home.work.to_string_lossy().into_owned();
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    hello(&mut client, None).await;
    let plain = client.create("c1", &cwd).await;
    home.write("etc/config.toml", "[permission]\nlevel = \"workspace\"\n");
    let mut client = Client::connect(home.core_configured(&script(), None, &[]));
    hello(&mut client, None).await;
    let open = client.create("c2", &cwd).await;
    let level = |session: &str| match &home.log(session)[0].body {
        Body::SessionCreated(created) => created.permission.level.clone(),
        other => panic!("第一条是 session.created：{other:?}"),
    };
    assert_eq!(level(&plain), Level::Full, "默认");
    assert_eq!(level(&open), Level::Full, "写着去掉了的键也一样");
}

/// 「新会话」组（终端转来，主人验收时提的）：默认人格、默认预设、开局只读三项放在通用页的 `new_session` 组里，组名照连接的语言。
#[tokio::test]
async fn new_session_settings_share_one_group() {
    let home = Home::new();
    let keys = [
        "persona.default",
        "preset.default",
        "permission.start_read_only",
    ];
    for (language, name) in [("zh-CN", "新会话"), ("en", "New sessions")] {
        // 装着端点那几份设置清单的核心（人格、预设、权限都在）。
        let mut client = Client::connect(crate::scripts::core(&home, &script()));
        hello(&mut client, Some(language)).await;
        let reply = client
            .call("c1", "config.schema", json!({"keys": keys}))
            .await;
        // 不是英文的连接多一个英文名（施工 NS-1）。
        let mut group = json!({"id": "new_session", "name": name, "page": "general"});
        if language != "en" {
            group["name_en"] = json!("New sessions");
        }
        assert_eq!(reply["result"]["groups"], json!([group]), "{reply}");
        for item in reply["result"]["items"].as_array().expect("是一项项") {
            assert_eq!(item["group"], "new_session", "{item}");
        }
    }
}
