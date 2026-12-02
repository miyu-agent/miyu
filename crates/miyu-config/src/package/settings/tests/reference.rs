//! 引用依赖包的设置（施工 PK-11）：`from` 读成引用、不算这个包的项，记下写在哪一组、排在哪一项后面、第几行；写法不对、多写了
//! 格、同一项引用两次、没写 `[depends]` 的读不成；装的时候照依赖的清单找那一项，前缀不是依赖的、没有这一项、类型不一样的找不到。

use super::*;
use crate::package::Manifest;
use crate::package::settings::{Miss, target};

/// 一份依赖 `say` 的界面包的清单。
fn assistant(settings: &str) -> String {
    format!(
        "[package]\nprotocol = [1, 1]\nname = {{ en = \"Assistant\" }}\n\n[depends]\npackages = [\"say\"]\n\n{settings}\n\n[ui]\n"
    )
}

/// 被引用的那个包：一项音色、一组引擎下的模型。前缀写 `prefix`（没写的是编号）。
fn say(prefix: Option<&str>) -> Manifest {
    let prefix = prefix.map_or_else(String::new, |prefix| format!("prefix = \"{prefix}\"\n"));
    read(&format!(
        "[package]\nprotocol = [1, 1]\nname = {{ en = \"Say\" }}\n{prefix}\n[settings.voice]\ntype = \"text\"\nname = {{ en = \"Voice\" }}\n\n[settings.minimax.model]\ntype = \"text\"\nlines = true\nname = {{ en = \"Model\" }}\n\n[ui]\n"
    ))
    .unwrap()
}

const REFERRING: &str = r#"[settings.voice]
from = "say.voice"

[settings.wake]
type = "text"
name = { en = "Wake word" }

[settings.voice_type]
from = "say.minimax.model"
type = "text"

[settings.audio]
name = { en = "Audio" }

[settings.audio.mic]
type = "text"
name = { en = "Microphone" }
"#;

#[test]
fn a_reference_is_read_apart_from_the_packages_own_settings() {
    let manifest = read(&assistant(REFERRING)).unwrap();
    let own: Vec<&str> = manifest
        .settings
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(own, ["wake", "audio.mic"], "引用不是这个包的项");
    let voice = SettingRef {
        name: "voice".to_string(),
        from: "say.voice".to_string(),
        kind: None,
        after: None,
        line: Some(9),
    };
    let model = SettingRef {
        name: "voice_type".to_string(),
        from: "say.minimax.model".to_string(),
        kind: Some("text".to_string()),
        after: Some("wake".to_string()),
        line: Some(16),
    };
    assert_eq!(
        manifest.setting_refs,
        [voice, model],
        "写在最前面的没有前一项；行号是 from 那一行"
    );
    assert_eq!(manifest.setting_refs[0].section(), None);
}

#[test]
fn a_reference_inside_a_group_belongs_to_that_section() {
    let manifest = read(&assistant(
        "[settings.audio]\nname = { en = \"Audio\" }\n\n[settings.audio.mic]\ntype = \"text\"\nname = { en = \"Mic\" }\n\n[settings.audio.voice]\nfrom = \"say.voice\"\n",
    ))
    .unwrap();
    let reference = &manifest.setting_refs[0];
    assert_eq!(reference.name, "audio.voice");
    assert_eq!(reference.section(), Some("audio"));
    assert_eq!(reference.after.as_deref(), Some("audio.mic"));
    assert_eq!(manifest.sections.len(), 1, "只有引用的组也是一组");
}

#[test]
fn a_setting_named_from_in_a_group_is_still_a_setting() {
    let manifest = read(&web(
        "[settings.mail.from]\ntype = \"text\"\nname = { en = \"Sender\" }\n",
    ))
    .unwrap();
    assert_eq!(manifest.settings[0].name, "mail.from");
    assert!(manifest.setting_refs.is_empty());
}

#[test]
fn a_wrongly_written_reference_is_refused() {
    let wrong = |settings: &str| read(&assistant(settings)).expect_err("应该读不成").code;
    for from in [
        "1",
        "\"say\"",
        "\"say.\"",
        "\"Say.voice\"",
        "\"say.Voice\"",
        "\"say.a.b.c\"",
        "\"say..voice\"",
    ] {
        assert_eq!(
            wrong(&format!("[settings.voice]\nfrom = {from}\n")),
            Code::BadSettingRef,
            "{from}"
        );
    }
    assert_eq!(
        wrong("[settings.voice]\nfrom = \"say.voice\"\nname = { en = \"Voice\" }\n"),
        Code::UnknownKey,
        "名字、说明照被引用的那一项，不另写"
    );
    assert_eq!(
        wrong("[settings.voice]\nfrom = \"say.voice\"\ntype = \"string\"\n"),
        Code::BadType
    );
    let twice = read(&assistant(
        "[settings.voice]\nfrom = \"say.voice\"\n\n[settings.again]\nfrom = \"say.voice\"\n",
    ))
    .expect_err("同一项引用了两次");
    assert_eq!(twice.code, Code::BadSettingRef);
    assert_eq!(twice.detail, "settings.again.from", "报在后一个");
    assert_eq!(twice.line, Some(12));
}

#[test]
fn a_reference_needs_depends() {
    let problem = read(&web("[settings.voice]\nfrom = \"say.voice\"\n")).expect_err("没写依赖");
    assert_eq!(problem.code, Code::BadSettingRef);
    assert_eq!(problem.detail, "settings.voice.from");
    assert!(problem.line.is_some());
}

#[test]
fn shown_when_cannot_point_at_a_reference() {
    let problem = read(&assistant(
        "[settings.voice]\nfrom = \"say.voice\"\n\n[settings.extra]\nshown_when = { voice = \"x\" }\n\n[settings.extra.speed]\ntype = \"int\"\nname = { en = \"Speed\" }\n",
    ))
    .expect_err("引用不是这个包的项");
    assert_eq!(problem.code, Code::BadShownWhen);
}

#[test]
fn the_target_is_found_by_prefix_name_and_type() {
    let manifest = read(&assistant(REFERRING)).unwrap();
    let [voice, model] = [&manifest.setting_refs[0], &manifest.setting_refs[1]];
    let say_plain = say(None);
    let found = target(voice, [("say", &say_plain)]).expect("找得到");
    assert_eq!((found.0, found.1.name.as_str()), ("say", "voice"));
    let found = target(model, [("say", &say_plain)]).expect("组里的那一项，几行字也是 text");
    assert_eq!(found.1.name, "minimax.model");
    let renamed = say(Some("say"));
    assert_eq!(
        target(voice, [("speech", &renamed)]).map(|(id, _)| id),
        Ok("speech"),
        "照前缀认，编号不一样也行"
    );
    assert_eq!(
        target(voice, [("say", &say(Some("tts")))]).map(|(id, _)| id),
        Err(Miss::NotADependency),
        "前缀不是 say 的不算"
    );
    assert_eq!(
        target(voice, std::iter::empty()).map(|(id, _)| id),
        Err(Miss::NotADependency)
    );
    let mut gone = say_plain.clone();
    gone.settings.retain(|one| one.name != "voice");
    assert_eq!(
        target(voice, [("say", &gone)]).map(|(id, _)| id),
        Err(Miss::NoSuchSetting)
    );
    let mut retyped = say_plain.clone();
    retyped.settings[1].kind = SettingKind::Int { min: 0, max: 1 };
    assert_eq!(
        target(model, [("say", &retyped)]).map(|(id, _)| id),
        Err(Miss::WrongType),
        "写了 type 的要一样"
    );
}

#[test]
fn a_missed_target_is_reported_where_from_is_written() {
    let manifest = read(&assistant(REFERRING)).unwrap();
    let problem = manifest.setting_refs[1].problem(Miss::WrongType);
    assert_eq!(problem.code, Code::BadSettingRef);
    assert_eq!(problem.detail, "settings.voice_type.from");
    assert_eq!(problem.line, Some(16));
    assert!(
        problem.message.contains("say.minimax.model"),
        "{}",
        problem.message
    );
}
