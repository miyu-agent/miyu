//! 给人看的字（施工 4-5 上）：内核给模型的每一句都有给人看的一句对着，要的字段不多于给模型的那一句；工具的
//! 显示名；找不到的语言照英文；换进去的字段去掉控制字符；读不懂的说是哪一份，没有的不算错。配置那一格照
//! 配置清单要的样子交出去（施工 8-1）。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use miyu_config::Words;
use miyu_kernel::event::Said;
use miyu_kernel::template::Template;
use miyu_store::human::{Block, Human, clean};
use miyu_store::resources::ResourceRoot;

/// 源码树里的资源目录。
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources")
}

fn load(language: &str) -> Human {
    Human::load(&ResourceRoot::at(resources()), language).expect("出厂的字读得出来")
}

/// 一个用完就删的临时资源目录。
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Scratch(std::env::temp_dir().join(format!("miyu-human-{}-{n}", std::process::id())))
    }

    fn file(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().expect("有上级目录")).expect("建得了目录");
        std::fs::write(path, text).expect("写得进");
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

#[test]
fn every_kernel_sentence_has_one_for_people_in_both_languages() {
    for language in ["zh", "en"] {
        let words = load(language);
        for dir in ["tool-results", "permissions"] {
            let mut count = 0;
            for entry in std::fs::read_dir(resources().join("core").join(dir)).expect("在") {
                let path = entry.expect("读得了").path();
                let name = path
                    .file_stem()
                    .expect("有名字")
                    .to_string_lossy()
                    .into_owned();
                let key = format!("core/{dir}/{name}");
                let model = Template::parse(&std::fs::read_to_string(&path).expect("读得了"))
                    .expect("给模型的那一句写法对");
                let Some(fields) = words.fields(&key) else {
                    panic!("{language} 没有 {key}");
                };
                // 给人看的只能用给模型的那一句有的字段：内核只交得出那几个。
                for field in fields {
                    assert!(
                        model.fields().contains(&field),
                        "{language} {key} 要了 {field}"
                    );
                }
                count += 1;
            }
            assert!(count > 0, "{dir} 下有字");
        }
    }
}

#[test]
fn a_said_turns_into_words_in_the_language_asked_for() {
    let said = Said::new("core/tool-results/unattended");
    assert_eq!(load("zh").say(&said).as_deref(), Some("需要确认，无人确认"));
    assert_eq!(
        load("en").say(&said).as_deref(),
        Some("Needs confirmation, no one to confirm")
    );
    let lines = Said::new("software/basesystem/read/lines").with("count", "37");
    assert_eq!(load("zh").say(&lines).as_deref(), Some("37 行"));
    // 没有这种语言的，照英文。
    assert_eq!(load("fr").say(&lines).as_deref(), Some("37 lines"));
    // 没有这一句、少了字段的：换不出来，头照状态写最泛的。
    assert_eq!(load("zh").say(&Said::new("core/nope")), None);
    assert_eq!(
        load("zh").say(&Said::new("software/basesystem/read/lines")),
        None
    );
}

/// 数是 1 的时候编号多接 `/one`（施工 4-5 再补「一个的时候说单数」）：英文自己写了需要单数的那几句；中文、日文
/// 不挑单复数，没写的，`Human::load` 读完拿没有 `/one` 的那一句原样补上。
#[test]
fn a_one_falls_back_to_the_plain_text_in_chinese_and_japanese() {
    let one = Said::new("software/basesystem/read/lines/one").with("count", "1");
    let plain = Said::new("software/basesystem/read/lines").with("count", "1");
    for language in ["zh", "ja"] {
        let words = load(language);
        assert_eq!(
            words.say(&one),
            words.say(&plain),
            "{language} 没写 read/lines/one，该跟 read/lines 的字一样"
        );
    }
    // 英文自己写了单数，跟复数的不一样。
    let en = load("en");
    assert_eq!(en.say(&one).as_deref(), Some("1 line"));
    assert_eq!(
        en.say(&Said::new("software/basesystem/read/lines").with("count", "2"))
            .as_deref(),
        Some("2 lines")
    );
}

/// 每种语言都交得出 `/one`（`human.get`，施工 W-1）：英文清单上的每一句，字段后面跟着可数名词的都有，含两句
/// 现在代码碰不到的（`edit/not-unique`：唯一能构造出来的不唯一都是两处以上；`glob/files-more`：到了这一句，一共
/// 找到的文件数本来就过了列出来的上限）——英文的字照写，照「找全」的规矩补齐。
#[test]
fn said_entries_carries_the_singular_in_every_language() {
    let keys = [
        "read/lines",
        "read/entries",
        "read/past-end",
        "read/past-end-entries",
        "glob/files",
        "glob/files-more",
        "grep/files",
        "grep/counts",
        "grep/matches",
        "grep/past-end",
        "write/created",
        "write/updated",
        "edit/edited",
        "edit/not-unique",
        "shell/done",
        "history/found",
        "jobs/listed",
        "sessions/listed",
        "sessions/past-end",
    ];
    for language in ["zh", "en", "ja"] {
        let words = load(language);
        let entries: std::collections::BTreeSet<&str> =
            words.said_entries().map(|(key, _)| key).collect();
        for key in keys {
            let one = format!("software/basesystem/{key}/one");
            assert!(entries.contains(one.as_str()), "{language} 没有 {one}");
        }
    }
}

/// 一个软件包自己写了 `X/one`、和 `X` 不一样：补的规矩不盖掉它。
#[test]
fn an_explicit_one_is_not_overwritten_by_the_fallback() {
    let scratch = Scratch::new();
    scratch.file(
        "software/pkg/human/en.json",
        r#"{"said":{"x/y":"{n} items","x/y/one":"one item"}}"#,
    );
    let words = Human::load(&ResourceRoot::at(&scratch.0), "en").expect("读得出来");
    assert_eq!(
        words
            .say(&Said::new("software/pkg/x/y/one").with("n", "1"))
            .as_deref(),
        Some("one item")
    );
}

#[test]
fn tools_have_a_name_and_the_argument_that_follows_it() {
    let zh = load("zh");
    let read = zh.tool("read").expect("有 read");
    assert_eq!(
        (read.name.as_str(), read.subject.as_ref().map(|s| s.names())),
        ("读取", Some(&["file_path".to_string()][..]))
    );
    assert_eq!(
        zh.tool("grep").map(|face| face.name.as_str()),
        Some("搜内容")
    );
    assert_eq!(
        load("en").tool("glob").map(|face| face.name.as_str()),
        Some("Find files")
    );
    assert!(zh.tool("nope").is_none());
    // 符号、下面那一块（施工 4-11）。
    assert_eq!(read.icon.as_deref(), Some("→"));
    assert_eq!(read.block, None);
    let shell = zh.tool("shell").expect("有 shell");
    assert_eq!(
        (shell.icon.as_deref(), shell.block),
        (Some("$"), Some(Block::Command))
    );
    assert_eq!(
        zh.tool("edit").and_then(|face| face.block),
        Some(Block::Edits)
    );
    // 跟语言无关的几格，两种语言写的一样；七件都有符号。
    let en = load("en");
    for tool in ["read", "glob", "grep", "write", "edit", "trash", "shell"] {
        let (zh, en) = (zh.tool(tool).expect(tool), en.tool(tool).expect(tool));
        assert_eq!(
            (&zh.subject, &zh.icon, zh.block),
            (&en.subject, &en.icon, en.block),
            "{tool}"
        );
        assert!(zh.icon.is_some(), "{tool}");
    }
}

#[test]
fn control_characters_in_fields_are_replaced() {
    assert_eq!(clean("a\u{1b}[31mb\nc"), "a\u{fffd}[31mb\u{fffd}c");
    assert_eq!(
        clean("路径 \"x\" <y>"),
        "路径 \"x\" <y>",
        "引号、尖括号照原样"
    );
    let said = Said::new("software/basesystem/common/missing-similar")
        .with("path", "x")
        .with("similar", "evil\u{1b}]52;c;AAAA\u{7}.txt");
    let words = load("en").say(&said).expect("换得出来");
    assert!(!words.chars().any(char::is_control), "{words:?}");
    // 引号、反斜杠照原样，不像给模型的那样转义。
    let quoted = Said::new("software/basesystem/common/missing-similar")
        .with("path", "x")
        .with("similar", r#"a"b\c.txt"#);
    assert_eq!(
        load("en").say(&quoted).as_deref(),
        Some(r#"no such file, did you mean a"b\c.txt"#)
    );
}

#[test]
fn a_broken_file_is_named_and_a_missing_one_is_fine() {
    let scratch = Scratch::new();
    // 什么都没有：没有字，不算错。
    let empty = Human::load(&ResourceRoot::at(&scratch.0), "zh").expect("没有的不算错");
    assert!(empty.tool("read").is_none());
    // 一个软件包只有英文：照英文。
    scratch.file(
        "software/pkg/human/en.json",
        r#"{"tools":{"t":{"name":"T"}},"said":{"x/y":"why {n}"}}"#,
    );
    let words = Human::load(&ResourceRoot::at(&scratch.0), "zh").expect("读得出来");
    assert_eq!(words.tool("t").map(|face| face.name.as_str()), Some("T"));
    assert_eq!(
        words
            .say(&Said::new("software/pkg/x/y").with("n", "1"))
            .as_deref(),
        Some("why 1")
    );
    // 读得到却读不懂：说是哪一份。
    scratch.file("core/human/zh.json", "{");
    let error = Human::load(&ResourceRoot::at(&scratch.0), "zh").expect_err("读不懂");
    assert!(error.file.ends_with("core/human/zh.json"), "{error}");
    scratch.file("core/human/zh.json", r#"{"said":{"a":"{nope"}}"#);
    let error = Human::load(&ResourceRoot::at(&scratch.0), "zh").expect_err("模板坏了");
    assert!(error.why.starts_with("a: "), "{error}");
    // 下面那一块只认两种；不认识的当没写（施工 FX-7：新核心加一种，钉旧核心的头照只印标题）。
    scratch.file(
        "core/human/zh.json",
        r#"{"tools":{"t":{"name":"T","block":"diff"},"u":{"name":"U","block":"edits"}}}"#,
    );
    let words = Human::load(&ResourceRoot::at(&scratch.0), "zh").expect("不认识的块当没写");
    assert_eq!(words.tool("t").map(|face| face.block), Some(None));
    assert_eq!(
        words.tool("u").and_then(|face| face.block),
        Some(Block::Edits)
    );
}

/// 从一个文件夹补读一份（施工 S-6 上）：编号前缀照给的，资源目录那一份照旧；没有这种语言的照英文，补读完也补单数；
/// 读不懂的说是哪一份，那个文件夹里没有的不算错。
#[test]
fn a_folder_adds_its_own_words_under_the_prefix_given() {
    let scratch = Scratch::new();
    scratch.file("core/human/en.json", r#"{"said":{"a":"core a"}}"#);
    scratch.file(
        "own/human/en.json",
        r#"{"tools":{"t":{"name":"T"}},"said":{"x/y":"{n} things"}}"#,
    );
    let words = Human::load(&ResourceRoot::at(&scratch.0), "zh")
        .and_then(|human| human.with_dir(&scratch.0.join("own"), "software/own", "zh"))
        .expect("读得出来");
    assert_eq!(words.say(&Said::new("core/a")).as_deref(), Some("core a"));
    assert_eq!(words.tool("t").map(|face| face.name.as_str()), Some("T"));
    for key in ["software/own/x/y", "software/own/x/y/one"] {
        assert_eq!(
            words.say(&Said::new(key).with("n", "1")).as_deref(),
            Some("1 things"),
            "{key}"
        );
    }
    let missing = Human::default()
        .with_dir(&scratch.0.join("nowhere"), "software/own", "en")
        .expect("没有的不算错");
    assert!(missing.say(&Said::new("software/own/x/y")).is_none());
    scratch.file("own/human/zh.json", "{");
    let error = Human::default()
        .with_dir(&scratch.0.join("own"), "software/own", "zh")
        .expect_err("读不懂");
    assert!(error.file.ends_with("own/human/zh.json"), "{error}");
}

#[test]
fn config_words_go_to_the_settings_list_with_the_core_prefix() {
    let zh = load("zh");
    let level = Words::item(&zh, "log.level").expect("有 log.level");
    assert_eq!(level.name, "运行日志的级别");
    assert_eq!(
        level.options.get("debug").map(String::as_str),
        Some("详细（用于排查）")
    );
    assert!(Words::item(&zh, "log.nope").is_none());
    // 运行日志的选项照多少排，一眼看出哪个更细（施工 8-28）。
    for (language, names) in [
        ("zh", ["常规", "详细（用于排查）", "最详细"]),
        ("en", ["Normal", "Detailed, for debugging", "Most detailed"]),
        ("ja", ["通常", "詳細（調査用）", "最も詳細"]),
    ] {
        let human = load(language);
        let level = Words::item(&human, "log.level").expect("有 log.level");
        let said: Vec<&str> = ["info", "debug", "trace"]
            .iter()
            .map(|option| level.options.get(*option).map_or("", String::as_str))
            .collect();
        assert_eq!(said, names, "{language}");
    }
    assert_eq!(
        Words::sentence(&zh, "config/applies/now", &[]).as_deref(),
        Some("立即生效")
    );
    assert_eq!(
        Words::sentence(
            &load("en"),
            "config/or-values",
            &[("rest", "a"), ("last", "b")]
        )
        .as_deref(),
        Some("a or b")
    );
    assert_eq!(Words::sentence(&zh, "config/nope", &[]), None);
    assert_eq!(
        Words::sentence(&zh, "config/or", &[("rest", "a")]),
        None,
        "少了字段"
    );
    // 配置那一格类型写错了：说是哪一份。
    let scratch = Scratch::new();
    scratch.file("core/human/zh.json", r#"{"config":{"items":[]}}"#);
    let error = Human::load(&ResourceRoot::at(&scratch.0), "zh").expect_err("类型不对");
    assert!(error.file.ends_with("core/human/zh.json"), "{error}");
}

/// 字表里这一版不认识的格不管（施工 FX-7）：扩展、头钉着旧核心，读的是新核心装好的字表，新核心加了格（例如施工 DSR-2 的
/// `option_notices`）也照样读得出认识的那些。四处都试：最外层、工具的样子、`config` 那一格、一项的字；资源目录读的、从包文件夹
/// 补读的（`with_dir`）一样。出厂的字表写错了格由 `miyu-store` 自己的单元测试拦（`human/tests.rs`）。
#[test]
fn fields_this_version_does_not_know_are_skipped() {
    let newer = r#"{
        "tools": {"t": {"name": "T", "badge": "new"}},
        "said": {"a": "A"},
        "config": {
            "items": {"log.level": {"name": "级别", "description": "说明", "options": {"info": "常规"},
                                    "option_hints": {"info": "新的一格"}}},
            "pages": {"advanced": "高级"},
            "page_icons": {"advanced": "gear"}
        },
        "layout": {"columns": 2}
    }"#;
    let scratch = Scratch::new();
    scratch.file("core/human/zh.json", newer);
    scratch.file("own/human/zh.json", newer);
    let human = Human::load(&ResourceRoot::at(&scratch.0), "zh").expect("不认识的格不管");
    assert_eq!(human.tool("t").map(|face| face.name.as_str()), Some("T"));
    assert_eq!(human.say(&Said::new("core/a")).as_deref(), Some("A"));
    let level = Words::item(&human, "log.level").expect("有 log.level");
    assert_eq!(
        (
            level.name.as_str(),
            level.options.get("info").map(String::as_str)
        ),
        ("级别", Some("常规"))
    );
    assert_eq!(human.page("advanced"), Some("高级"));
    let own = Human::default()
        .with_dir(&scratch.0.join("own"), "software/own", "zh")
        .expect("补读的也不管");
    assert_eq!(own.say(&Said::new("software/own/a")).as_deref(), Some("A"));
}

/// 碰到旧数据根说的话（施工 FX-4）：不带施工号；认不出的那一句（0.7 版的数据目录也在 `~/.miyu`、没有标记，落在这一种）照
/// 迁移程序的说明说怎么搬：先挪开，再装迁移程序、照挪开的目录迁。数据根自己的原话（命令行印的）和三种语言的 `start/` 那几句
/// （头照代码取的）都这样。
#[test]
fn old_data_roots_say_how_to_move_in_plain_words() {
    use miyu_store::root::PrepareError;
    let path = PathBuf::from("/home/a/.miyu");
    let moves = |said: &str| {
        said.contains("mv /home/a/.miyu /home/a/.miyu-0.7")
            && said.contains("miyu pkg install migrate")
            && said.contains("miyu migrate /home/a/.miyu-0.7")
    };
    let not_ours = PrepareError::NotOurs(path.clone()).to_string();
    assert!(moves(&not_ours), "{not_ours}");
    let old = PrepareError::OldLayout(path).to_string();
    assert!(old.contains("mv /home/a/.miyu /home/a/.miyu-old"), "{old}");
    for language in ["zh", "en", "ja"] {
        let human = load(language);
        let said = |code: &str| {
            Words::sentence(
                &human,
                &format!("start/{code}"),
                &[("path", "/home/a/.miyu")],
            )
            .expect("有这一句")
        };
        let not_ours = said("data_root_not_ours");
        assert!(moves(&not_ours), "{language}：{not_ours}");
        let old_layout = said("data_root_old_layout");
        assert!(
            old_layout.contains("mv /home/a/.miyu /home/a/.miyu-old"),
            "{language}：{old_layout}"
        );
        for said in [not_ours, old_layout, old.clone()] {
            assert!(!said.contains("FH-"), "{language}：不带施工号：{said}");
            // 施工 FH-9（主人 12-01）：照 LiteMiyu，叫人自己把旧的移走，不叫人设 MIYU_HOME。
            assert!(
                !said.contains("MIYU_HOME"),
                "{language}：不提 MIYU_HOME：{said}"
            );
        }
    }
}

/// 人格的每一种问题三种语言都有给人看的一句（施工 FX-4，照预设、软件包的同一条）：照 `Code::ALL` 查，它列全了才查得全
/// （列全了由 `miyu-policy` 的 `all_lists_every_code_in_order` 守）。
#[test]
fn every_persona_problem_is_said_in_three_languages() {
    for language in ["zh", "en", "ja"] {
        let human = load(language);
        for code in miyu_policy::persona::Code::ALL {
            let key = format!("persona-problems/{}", code.as_str());
            let said = Words::sentence(&human, &key, &[("detail", "X")]);
            assert!(said.is_some(), "{language} 少了 {key}");
        }
    }
}
