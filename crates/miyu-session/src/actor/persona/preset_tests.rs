//! 改了预设，下一个回合换上（施工 P-2 下）：工具面照新的预设重新筛，以前就有的照旧快照里的原样；记忆开会话时开了的照预设开关
//! （施工 FX-8），开会话时没开的照旧不开；装了没开
//! 的那一行跟着变；写错了的照旧；P-2（中）造的没有指纹的不换。

use super::test_support::{look_now, names, prompted, setup, setup_in, write_preset};
use super::*;
use miyu_kernel::tool::Access;
use miyu_policy::features::{Feature, Features};
use miyu_tool::testkit::{Act, Fake};
use miyu_tool::{Catalog, Tool};
use std::sync::Arc;

const OFF: &str = "Installed but off in this session's preset:";

#[test]
fn a_changed_preset_refilters_the_face_and_keeps_old_entries() {
    let (_scratch, root, mut refresh) = setup("preset-face", "");
    assert!(matches!(look_now(&refresh), Seen::Same), "没改的不换");
    // 快照里那一件是以前的样子（程序升级过、描述改了）：换预设时照旧留着它。
    refresh.snapshot.tools[0].description = "Read, the old way.".to_string();
    let read = refresh.snapshot.tools[0].clone();
    write_preset(&root, "[tools]\nshell = false\n");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("改了要换");
    };
    assert_eq!(names(&snapshot), ["read", "remember"]);
    assert_eq!(snapshot.tools[0], read, "留着的那一件原样");
    assert!(!snapshot.system.contains(OFF), "包都开着");
    refresh.snapshot = snapshot;
    assert!(matches!(look_now(&refresh), Seen::Same), "换过以后不再换");
    write_preset(&root, "[software]\nbasesystem = false\n");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("改了要换");
    };
    assert_eq!(names(&snapshot), ["remember"]);
    assert!(!snapshot.system.contains(OFF), "{}", snapshot.system);
    refresh.snapshot = snapshot;
    write_preset(&root, "");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("改回来也换");
    };
    assert_eq!(
        names(&snapshot),
        ["read", "remember", "shell"],
        "重新打开的照现在的目录拿"
    );
    assert!(!snapshot.system.contains(OFF));
}

/// 记忆（施工 FX-8 改）：开会话时开了的，预设改成关了就关，范围照旧；开会话时没开的，预设改成开了也照旧关着。
#[test]
fn memory_follows_the_preset_only_if_the_session_was_made_with_it() {
    let (_scratch, root, refresh) = setup("preset-memory", "");
    write_preset(
        &root,
        "[software]\nmemory = false\n\n[tools]\nshell = false\n",
    );
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("改了要换");
    };
    assert_eq!(names(&snapshot), ["read"], "预设关了记忆，工具跟着拿掉");
    assert!(!snapshot.system.contains(OFF), "记忆也不进那一行");
    assert_eq!(snapshot.memory.as_deref(), Some("persona"), "范围照旧");
    assert!(
        snapshot
            .preset
            .as_ref()
            .is_some_and(|pin| pin.off.iter().any(|id| id == "memory")),
        "快照记着记忆没开，回合开始照它不问记忆"
    );
    let (_scratch, root, refresh) = setup("preset-memory-off", "[software]\nmemory = false\n");
    assert_eq!(names(&refresh.snapshot), ["read", "shell"]);
    write_preset(&root, "");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("改了要换");
    };
    assert_eq!(names(&snapshot), ["read", "shell"], "关着的也照旧关着");
    assert!(!snapshot.system.contains(OFF));
}

#[test]
fn roleplay_turned_on_brings_the_reminder_back() {
    let (_scratch, root, refresh) = setup("preset-roleplay", "[software]\nroleplay = false\n");
    let prompts = root.personas().join("miyu/prompts");
    std::fs::write(prompts.join("reminders.md"), "Stay soft.\n").expect("写得进");
    write_preset(&root, "");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("人格、预设都改了，换一次");
    };
    assert!(snapshot.reminder.is_some(), "角色扮演打开了");
}

#[test]
fn a_broken_preset_and_an_older_pin_are_kept() {
    let (_scratch, root, mut refresh) = setup("preset-broken", "");
    write_preset(&root, "[tools]\nshell = true\n");
    assert!(matches!(look_now(&refresh), Seen::Unreadable(_)));
    write_preset(&root, "[tools]\nshell = false\n");
    if let Some(pin) = refresh.snapshot.preset.as_mut() {
        pin.digest = None;
    }
    assert!(
        matches!(look_now(&refresh), Seen::Same),
        "P-2（中）造的快照没有指纹，不换"
    );
}

/// 无人格的会话（施工 P-4 上）：快照里没有人格的指纹，回合开始照样看预设，改了照样换；换出来的照旧无人格。
#[test]
fn without_a_persona_a_changed_preset_still_swaps() {
    let (_scratch, root, mut refresh) = setup("preset-nobody", "");
    let parts = Parts {
        name: None,
        texts: miyu_policy::PersonaTexts::default(),
        attended: true,
        face: refresh.snapshot.tools.clone(),
        memory: Some("off".to_string()),
        child: false,
        preset: refresh.snapshot.preset.clone(),
        roleplay: true,
        group: None,
        foreground: false,
        show_hint: true,

        knowledge: None,
        skills: Default::default(),
        profile: None,
        project: None,
        appended: Default::default(),
        bare: false,
        plugin_tools: Vec::new(),
        local: true,
        steps: miyu_policy::steps::StepLimits::of(miyu_policy::steps::Watched::Attended, None),
        search: None,
        layout: miyu_policy::LAYOUT,
    };
    *refresh.snapshot = build(&refresh.resources, parts).expect("拼得成");
    assert_eq!(
        (&refresh.snapshot.persona, &refresh.snapshot.persona_digest),
        (&None, &None)
    );
    assert!(matches!(look_now(&refresh), Seen::Same), "没改的不换");
    write_preset(&root, "[tools]\nshell = false\n");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("无人格的照样换预设");
    };
    assert_eq!(snapshot.persona, None);
    assert!(
        !snapshot.system.contains("You are Miyu."),
        "{}",
        snapshot.system
    );
}

/// 升级以前造的会话改了预设（施工 P-1 三补）：工具面没变也照样换，换出来是新的核心的字。
#[test]
fn an_upgraded_session_still_follows_its_preset() {
    let (_scratch, root, mut refresh) = setup("preset-upgraded", "");
    refresh.snapshot.core.facts.env = "<env/>\n".to_string();
    assert!(matches!(look_now(&refresh), Seen::Same), "光是升级不换");
    write_preset(&root, "[software]\nroleplay = false\n");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("改了预设要换");
    };
    assert_eq!(
        names(&snapshot),
        ["read", "remember", "shell"],
        "工具面没变"
    );
    assert_ne!(snapshot.core.facts.env, "<env/>\n", "新的核心的字一起换上");
}

/// 以前的快照记的没开的是包的编号（施工 F-3 上）：升级以后照现在的功能读一样的算没改，不换快照、不断缓存；真改了的照换。
#[test]
fn an_old_pin_written_with_package_ids_is_not_a_change() {
    let (_scratch, root, mut refresh) = setup("preset-legacy", "[software]\nonebot = false\n");
    let feature = |id: &str, package: &str| Feature {
        id: id.to_string(),
        package: package.to_string(),
        tools: Vec::new(),
        service: None,
        script: None,
    };
    // 出厂默认装着的 `env` 包的几个环境功能（施工 ENV-1）照旧装着。
    let features = Features::new(
        [
            feature("basesystem", "basesystem"),
            feature("memory", "memory"),
            feature("roleplay", "roleplay"),
            feature("qq", "onebot"),
        ]
        .into_iter()
        .chain(
            miyu_policy::shown::ALL
                .into_iter()
                .map(|id| feature(id, miyu_policy::shown::PACKAGE)),
        )
        .collect(),
    );
    refresh.presets.as_mut().expect("有预设的几层").features = features;
    let pin = refresh.snapshot.preset.as_mut().expect("有预设");
    pin.off = vec!["onebot".to_string()];
    assert!(
        matches!(look_now(&refresh), Seen::Same),
        "以前记的 onebot 就是现在的 qq"
    );
    write_preset(&root, "[software]\nonebot = false\nmemory = false\n");
    assert!(
        matches!(look_now(&refresh), Seen::Swapped(..)),
        "真改了的照换"
    );
}

/// 预设照功能开关（施工 F-3 上）：`[features]` 关掉一个功能，它下面的工具都不给，装了没开的那一行写功能的编号。
#[test]
fn a_feature_switched_off_takes_its_tools_away() {
    let (_scratch, root, mut refresh) = setup("preset-feature", "");
    let feature = |id: &str, package: &str, tools: &[&str]| Feature {
        id: id.to_string(),
        package: package.to_string(),
        tools: tools.iter().map(ToString::to_string).collect(),
        service: None,
        script: None,
    };
    refresh.presets.as_mut().expect("有预设的几层").features = Features::new(vec![
        feature("files", "basesystem", &["read"]),
        feature("commands", "basesystem", &["shell"]),
        feature("memory", "memory", &[]),
        feature("roleplay", "roleplay", &[]),
    ]);
    write_preset(&root, "[features]\ncommands = false\n");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("改了要换");
    };
    assert_eq!(names(&snapshot), ["read", "remember"]);
    assert!(!snapshot.system.contains(OFF), "{}", snapshot.system);
}

/// 换快照时也照装没装（施工 F-3 上）：人格多了提醒短语，可人设遵循提醒没装，换上的快照里没有提醒。
#[test]
fn a_swap_leaves_reminders_out_when_they_are_not_installed() {
    let (_scratch, root, mut refresh) = setup("preset-noreminder", "");
    let feature = |id: &str| Feature {
        id: id.to_string(),
        package: id.to_string(),
        tools: Vec::new(),
        service: None,
        script: None,
    };
    refresh.presets.as_mut().expect("有预设的几层").features =
        Features::new(vec![feature("basesystem"), feature("memory")]);
    super::test_support::write(&root, "reminders.md", "Stay soft.\n");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("人格改了要换");
    };
    assert_eq!(snapshot.reminder, None, "没装人设遵循提醒");
}

/// 换成关了后台运行的预设（施工 T-1 上）：快照记下 `foreground`，以前就有的 `shell` 照旧快照里的原样；改回来又不记。
#[test]
fn a_preset_turning_background_off_marks_the_snapshot() {
    let (_scratch, root, mut refresh) = setup("preset-background", "");
    assert!(!refresh.snapshot.foreground);
    let shell = refresh
        .snapshot
        .tools
        .iter()
        .find(|entry| entry.name == "shell")
        .cloned()
        .expect("有 shell");
    write_preset(&root, "[software]\njobs = false\n");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("改了要换");
    };
    assert!(snapshot.foreground, "记下关着");
    assert!(
        snapshot.tools.contains(&shell),
        "以前就有的照原样：{:?}",
        snapshot.tools
    );
    refresh.snapshot = snapshot;
    write_preset(&root, "");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("改回来也换");
    };
    assert!(!snapshot.foreground, "开着的不记");
}

/// 换成关了「脚本调工具」的预设（施工 M-6）：以前就有的照旧原样，只有脚本里能不能调照新的预设，内核就不开通道；改回来又能调。
#[test]
fn a_preset_turning_tools_from_scripts_off_takes_them_back() {
    let fetch = Fake::new("web_fetch", Access::Network, Act::Echo);
    let fetch = Fake::from_spec(
        miyu_tool::Spec {
            clicall: true,
            ..fetch.spec().clone()
        },
        Act::Echo,
    );
    let shell: Arc<dyn Tool> = Fake::commanding(
        "shell",
        Access::Execute,
        Some(miyu_tool::RUN_IN_BACKGROUND),
        Act::Echo,
    );
    let tools = Catalog::in_packages([("basesystem", vec![shell, fetch])]).expect("合写法");
    let (_scratch, root, mut refresh) = setup_in("preset-clicall", "", tools);
    let before = refresh.snapshot.tools.clone();
    let scriptable = |snapshot: &miyu_policy::Snapshot| -> Vec<String> {
        snapshot
            .tools
            .iter()
            .filter(|entry| entry.clicall)
            .map(|entry| entry.name.clone())
            .collect()
    };
    assert_eq!(scriptable(&refresh.snapshot), ["web_fetch"]);
    write_preset(&root, "[features]\nclicall = false\n");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("改了要换");
    };
    assert!(scriptable(&snapshot).is_empty(), "关了的一件都不能调");
    for (now, was) in snapshot.tools.iter().zip(&before) {
        assert_eq!(
            (&now.name, &now.description),
            (&was.name, &was.description),
            "说明原样"
        );
    }
    refresh.snapshot = snapshot;
    write_preset(&root, "");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("改回来也换");
    };
    assert_eq!(scriptable(&snapshot), ["web_fetch"], "改回来又能调");
}

/// 明着无工具的（施工 P-16 下）：目录换了代、新装上一个内置包也照旧一件不给，不当成以前没记预设的（那种会把新装的包的工具
/// 加进来）。
#[test]
fn a_no_tools_session_stays_empty_when_a_package_is_installed() {
    let (_scratch, _root, mut refresh) = setup("preset-no-tools", "");
    refresh.snapshot.tools.clear();
    refresh.snapshot.preset = None;
    refresh.snapshot.no_tools = true;
    // 上一次对过的那一代里还没有人格记忆：这一轮看到它新装上了。
    let before = Catalog::in_packages([(
        "basesystem",
        vec![Fake::new("read", Access::Read, Act::Echo) as Arc<dyn Tool>],
    )])
    .expect("合写法");
    let mut seen = miyu_tool::Shelf::new(before).edition();
    seen.generation = refresh.tools.edition().generation + 1;
    refresh.seen = Some(seen);
    match look_now(&refresh) {
        Seen::Same => {}
        Seen::Swapped(snapshot, ..) => {
            assert!(names(&snapshot).is_empty(), "{:?}", names(&snapshot));
            assert!(snapshot.no_tools, "照旧记着无工具");
        }
        _ => panic!("看得成"),
    }
}

/// show 的那一句照造会话时钉下的（施工 D-5 补二）：关着造的会话换了预设重拼，配置这时开着（默认）也不带；开着造的照带。
#[test]
fn a_rebuilt_snapshot_keeps_the_show_line_as_pinned() {
    let line =
        include_str!("../../../../../resources/software/basesystem/show/system.txt").trim_end();
    let fake = |name: &str| -> Arc<dyn Tool> { Fake::new(name, Access::Read, Act::Echo) };
    let tools = Catalog::in_packages([(
        "basesystem",
        vec![fake("read"), fake("shell"), fake("show")],
    )])
    .expect("合写法");
    for pinned_off in [true, false] {
        let (_scratch, root, mut refresh) = setup_in("preset-show", "", tools.clone());
        assert!(prompted(&refresh.snapshot).contains(line), "开着造的带");
        if pinned_off {
            refresh.snapshot.no_show_hint = true;
            refresh.snapshot.core.facts.show = None;
        }
        write_preset(&root, "[tools]\nshell = false\n");
        let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
            panic!("改了要换");
        };
        assert_eq!(snapshot.no_show_hint, pinned_off);
        assert_eq!(
            prompted(&snapshot).contains(line),
            !pinned_off,
            "{}",
            prompted(&snapshot)
        );
    }
}

/// 单件按需设置写入或撤去后，下个回合按新预设重新组装声明（施工 LL-3）。
#[test]
fn changed_lazy_tools_rebuild_the_face_at_the_next_turn() {
    let catalog = super::test_support::catalog()
        .replacing("stats", vec![Fake::new("lookup", Access::Read, Act::Echo)])
        .unwrap();
    let (_scratch, root, mut refresh) = setup_in("preset-lazy-tools", "", catalog);
    assert!(
        refresh
            .snapshot
            .sent_names()
            .iter()
            .any(|name| name == "lookup")
    );
    write_preset(&root, "[lazy_tools]\nlookup = true\n");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("单件设置参与预设指纹");
    };
    let sent = snapshot.sent_names();
    assert!(!sent.iter().any(|name| name == "lookup"));
    assert!(sent.iter().any(|name| name == "plugin_describe"));
    refresh.snapshot = snapshot;
    assert!(
        matches!(look_now(&refresh), Seen::Same),
        "没有再改文件就不换"
    );
    write_preset(&root, "[lazy_tools]\nlookup = false\n");
    let Seen::Swapped(snapshot, ..) = look_now(&refresh) else {
        panic!("关掉按需设置也要换");
    };
    let sent = snapshot.sent_names();
    assert!(sent.iter().any(|name| name == "lookup"));
    assert!(!sent.iter().any(|name| name == "plugin_describe"));
}

/// 重连后即便使用频率已变，也不能把已有会话的调用入口换掉。
#[test]
fn automatic_selection_survives_reloading_a_session() {
    let tool = || Fake::new("lookup", Access::Read, Act::Echo);
    let catalog = super::test_support::catalog()
        .replacing("stats", vec![tool()])
        .unwrap();
    let (_scratch, _root, mut refresh) =
        setup_in("preset-lazy-pinned", "[preset]\nauto_lazy = true", catalog);
    let before = refresh
        .snapshot
        .tools
        .iter()
        .find(|t| t.name == "lookup")
        .unwrap();
    assert!(before.lazy_group.is_some());
    for _ in 0..2 {
        assert!(
            refresh
                .tools
                .dispatch("lookup", Some(&Access::Read), |_| true)
                .is_some()
        );
    }
    assert!(refresh.tools.current().frequent("lookup"));
    refresh.seen = None;
    assert!(matches!(look_now(&refresh), Seen::Same));
}
