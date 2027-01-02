//! 看一遍人格改了没有（施工 P-1 再补）：没改的不换；改了的换，新快照存进 blob；以前造的快照没有指纹的不换；程序升级过、
//! 核心的字和旧快照不一样的不换；人格写错了的照旧。人格放在临时数据根里。

use std::path::Path;
use std::sync::Arc;

use miyu_config::Values;
use miyu_kernel::id::VenueId;
use miyu_kernel::tool::Access;
use miyu_store::root::DataRoot;
use miyu_tool::Tool;
use miyu_tool::testkit::{Act, Fake};

use super::test_support::{Scratch, prompted, scratch_root, write};
use super::*;
use miyu_tool::Catalog;

/// 照全是默认值的配置看一遍。
fn seen(refresh: &Refresh) -> Seen {
    look(
        refresh,
        &Values::default(),
        &refresh.tools.edition(),
        Default::default(),
        None,
    )
}

/// 一个临时数据根，Miyu 住在里面，人设是 `persona`；和照这一刻的文件拼好快照的 `Refresh`。
fn setup(name: &str, persona: &str) -> (Scratch, DataRoot, Refresh) {
    setup_with(name, persona, None, None)
}

/// 同 [`setup`]，快照记着预设 `preset`（施工 P-2 中）；`group` 有的是群会话，时区是它（施工 O-13 中）。
fn setup_with(
    name: &str,
    persona: &str,
    preset: Option<miyu_policy::PresetPin>,
    group: Option<i32>,
) -> (Scratch, DataRoot, Refresh) {
    let (scratch, root) = scratch_root(name, persona);
    let resources = ResourceRoot::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources"));
    let personas = Personas::new(&resources, &root);
    // 记忆有一件工具（装了没开的那一行只列有工具的包，施工 O-18）；工具面是空的。
    let remember: Arc<dyn Tool> = Fake::new("remember", Access::Read, Act::Echo);
    let tools = Catalog::in_packages([("memory", vec![remember])]).expect("合写法");
    let parts = Parts {
        name: Some("miyu".to_string()),
        texts: personas.find("miyu").expect("找得到 Miyu").texts,
        attended: true,
        face: Vec::new(),
        memory: None,
        child: false,
        preset,
        roleplay: true,
        group: group.map(|offset| (offset, None)),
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
    let snapshot = build(&resources, parts).expect("拼得成");
    let refresh = Refresh {
        personas,
        resources,
        blobs: Blobs::new(root.blobs()),
        snapshot: Box::new(snapshot),
        child: false,
        presets: None,
        seen: Some(Shelf::new(tools.clone()).edition()),
        tools: Shelf::new(tools),
        prefix: std::sync::Arc::default(),
        venue: VenueId::parse("local").expect("场所合写法"),
        lineage: None,
        unsandboxed: false,
        knowledge: None,
        skills: None,
        images: true,
        projects: std::path::PathBuf::from("no-such-projects.json"),
        room: Default::default(),
        plugins: Default::default(),
        frozen: false,
        unsaved: false,
        baseline: None,
    };
    (scratch, root, refresh)
}

#[test]
fn an_unchanged_persona_is_the_same_and_a_changed_one_swaps() {
    let (_scratch, root, refresh) = setup("swap", "You are Miyu.\n");
    assert!(matches!(seen(&refresh), Seen::Same));
    write(&root, "persona.md", "You are Miyu, softly.\n");
    let Seen::Swapped(snapshot, _, hash, ..) = seen(&refresh) else {
        panic!("改了要换");
    };
    assert!(snapshot.system.starts_with("You are Miyu, softly."));
    assert_eq!(hash, snapshot.hash());
    assert_eq!(
        refresh.blobs.get(&hash).expect("新快照存进了 blob"),
        snapshot.to_bytes()
    );
}

/// 换人格（施工 X-10 上）：技能那一块照旧快照钉下的，不重新找。
#[test]
fn a_swap_keeps_the_skills_it_was_made_with() {
    let (_scratch, root, mut refresh) = setup("skills-swap", "You are Miyu.\n");
    let block = "Skills you can use, each with its instructions in the file:\n- notes: Take notes. (/s/notes/SKILL.md)";
    *refresh.snapshot = refresh
        .snapshot
        .clone()
        .with_skills(Some(block.to_string()));
    write(&root, "persona.md", "You are Miyu, softly.\n");
    let Seen::Swapped(snapshot, ..) = seen(&refresh) else {
        panic!("改了要换");
    };
    assert_eq!(snapshot.skills.as_deref(), Some(block));
    assert!(
        prompted(&snapshot).contains(block),
        "{}",
        prompted(&snapshot)
    );
}

/// 换人格（施工 P-9）：「关于你」那一块照旧快照钉下的，不重读配置。施工 SF-2 起（`layout` 2）它不进 system、照旧钉在快照里
/// 走事实；1 的快照照旧接在新的人设后面。
#[test]
fn a_swap_keeps_the_profile_it_was_made_with() {
    let block = "<user>\nname: 小林\n</user>";
    for layout in [1, miyu_policy::LAYOUT] {
        let (_scratch, root, mut refresh) = setup("profile-swap", "You are Miyu.\n");
        refresh.snapshot.layout = layout;
        *refresh.snapshot = refresh
            .snapshot
            .clone()
            .with_profile(Some(block.to_string()));
        write(&root, "persona.md", "You are Miyu, softly.\n");
        let Seen::Swapped(snapshot, ..) = seen(&refresh) else {
            panic!("改了要换");
        };
        assert_eq!(snapshot.profile.as_deref(), Some(block));
        let expected = match layout {
            1 => format!("You are Miyu, softly.\n\n{block}"),
            _ => "You are Miyu, softly.".to_string(),
        };
        assert!(
            snapshot.system.starts_with(&expected)
                && snapshot.system.contains(block) == (layout == 1),
            "{layout}：{}",
            snapshot.system
        );
    }
}

/// 群会话换人格（施工 O-13 中）：时区照旧快照钉下的。格式说明 1 的快照照样接在人设后面；施工 SF-2 起（`layout` 2）记在
/// `core.facts.venue`，不进 system。
#[test]
fn a_group_keeps_its_note_and_time_zone_across_a_swap() {
    let (_scratch, root, refresh) = setup_with("group-swap", "You are Miyu.\n", None, Some(-300));
    let note = refresh.resources.group_note().expect("读得到格式说明");
    assert_eq!(refresh.snapshot.system, "You are Miyu.");
    assert_eq!(
        refresh.snapshot.core.facts.venue.as_deref(),
        Some(note.trim_end())
    );
    write(&root, "persona.md", "You are Miyu, softly.\n");
    let Seen::Swapped(snapshot, ..) = seen(&refresh) else {
        panic!("改了要换");
    };
    assert_eq!(snapshot.system, "You are Miyu, softly.");
    assert_eq!(snapshot.core.facts.venue.as_deref(), Some(note.trim_end()));
    assert_eq!(snapshot.group.as_ref().map(|chat| chat.offset), Some(-300));
}

#[test]
fn an_older_snapshot_without_a_digest_is_never_swapped() {
    let (_scratch, root, mut refresh) = setup("older", "You are Miyu.\n");
    refresh.snapshot.persona_digest = None;
    write(&root, "persona.md", "You are Miyu, softly.\n");
    assert!(matches!(seen(&refresh), Seen::Same));
}

/// 升级以前造的会话（施工 P-1 三补）：核心的字变了，改了人格照样换，换出来是新的核心的字；执行器手里的字跟着换。
#[test]
fn a_session_made_before_an_upgrade_still_swaps_with_the_new_core_texts() {
    let (_scratch, root, mut refresh) = setup("upgraded", "You are Miyu.\n");
    let shipped = refresh.snapshot.core.facts.env.clone();
    refresh.snapshot.core.facts.env = "<env/>\n".to_string();
    refresh.snapshot.core.drivers.no_output = "old nothing\n".to_string();
    assert!(
        matches!(seen(&refresh), Seen::Same),
        "光是升级不换：不为它断一次缓存"
    );
    write(&root, "persona.md", "You are Miyu, softly.\n");
    let Seen::Swapped(snapshot, _, _, texts, _) = seen(&refresh) else {
        panic!("改了人格要换");
    };
    assert_eq!(snapshot.core.facts.env, shipped, "换上新的核心的字");
    assert_eq!(
        texts.driver.no_output(),
        snapshot.core.drivers.no_output,
        "执行器的字照新的快照"
    );
}

#[test]
fn a_broken_persona_is_unreadable_and_kept() {
    let (_scratch, root, refresh) = setup("broken", "You are Miyu.\n");
    write(&root, "examples.md", "user: a\n");
    assert!(matches!(seen(&refresh), Seen::Unreadable(_)));
}

/// 预设没开角色扮演的（施工 P-2 中）：换人格时照旧没有角色扮演提示和风格锁；指纹照人格原来的字算，换过以后不会每轮都当成
/// 改过。
#[test]
fn roleplay_stays_off_across_a_swap() {
    let pin = miyu_policy::PresetPin {
        id: "dev".to_string(),
        off: vec!["memory".to_string(), "roleplay".to_string()],
        digest: None,
        absent: Vec::new(),
    };
    let (_scratch, root, mut refresh) =
        setup_with("roleplay", "You are Miyu.\n", Some(pin.clone()), None);
    write(&root, "reminders.md", "Stay soft.\n");
    let Seen::Swapped(snapshot, ..) = seen(&refresh) else {
        panic!("多了角色扮演提示也算改了");
    };
    assert_eq!(snapshot.reminder, None, "预设没开角色扮演");
    assert!(
        !snapshot.system.contains("Installed but off"),
        "没开的那一行不写（施工 P-OFF），没有风格锁：{}",
        snapshot.system
    );
    assert_eq!(snapshot.preset, Some(pin));
    refresh.snapshot = snapshot;
    assert!(matches!(seen(&refresh), Seen::Same), "换过以后不再换");
}

/// 人格的文件没了（施工 P-4 上：以前钉着出厂人格、后来撤掉了的会话）：照快照里的接着用，不换也不报。
#[test]
fn a_persona_whose_files_are_gone_is_kept_quietly() {
    let (_scratch, root, refresh) = setup("gone", "You are Miyu.\n");
    std::fs::remove_dir_all(root.path().join("root/personas/miyu")).expect("删得掉");
    assert!(matches!(seen(&refresh), Seen::Same));
}

/// 回合开始不换快照的（fork 子代理的、整理会话的）前缀不跟着文件变，发送前不问（施工 OV-1 下）。
#[test]
fn only_sessions_that_follow_files_are_asked() {
    let (_scratch, _root, mut refresh) = setup("prefix-follows", "You are Miyu.\n");
    assert!(follows_files(&refresh));
    refresh.frozen = true;
    assert!(!follows_files(&refresh));
    refresh.frozen = false;
    refresh.snapshot.bare = true;
    assert!(!follows_files(&refresh));
    let prefix = crate::prefix::Prefix::new(3);
    prefix.hold();
    prefix.see(5);
    assert_eq!(prefix.seen(), u64::MAX, "不问的一直不问");
}
