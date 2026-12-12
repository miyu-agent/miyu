//! 技能（施工 X-10 上，`internal/blueprint/skills.md`「技能」第 2、3 条）：数据根里放的技能列进 system，一个一行带 `SKILL.md`
//! 的路径；技能的文件夹在数据根里，单独放开只读：读放行、写一律拒（完全放开也拒），旁边的数据根施工 RO-2 起也读得到、写不进；只碰得到自己
//! 工作区的群会话也读得到；载入以后照样放开。工具面上没有读文件的工具的不列（施工 XG-2 上起照职能认，不照名字）。

use std::path::PathBuf;
use std::sync::Arc;

use miyu_kernel::event::{Body, Event, Level, Permission, ToolStatus};
use miyu_kernel::id::VenueId;
use miyu_kernel::tool::Access;
use miyu_session::Handle;
use miyu_session::testkit::{Play, Script};
use miyu_tool::testkit::{Act, Fake};
use miyu_tool::{Catalog, Tool};

use crate::support::*;

/// 读、写两件假工具，报参数里的路径。
struct Kit {
    read: Arc<Fake>,
    write: Arc<Fake>,
}

impl Kit {
    fn new() -> Kit {
        Kit {
            read: Fake::new("read", Access::Read, Act::Echo),
            write: Fake::new("write", Access::Write, Act::Echo),
        }
    }

    fn catalog(&self) -> Catalog {
        Catalog::new([
            Arc::clone(&self.read) as Arc<dyn Tool>,
            Arc::clone(&self.write) as Arc<dyn Tool>,
        ])
        .expect("合写法")
    }
}

/// 数据根里的一处。
fn mine(home: &Home, path: &str) -> PathBuf {
    home.root.path().join(path)
}

/// 在数据根里放技能 `notes`、旁边放一份不给碰的；交回 `SKILL.md` 列出来的路径（Windows 上反斜杠换成了 `/`，她照抄
/// 这一条读）。
fn put(home: &Home) -> String {
    let file = home.root.skills().join("notes").join("SKILL.md");
    std::fs::create_dir_all(file.parent().expect("有上一级")).expect("建得了");
    std::fs::write(
        &file,
        "---\nname: notes\ndescription: Take notes.\n---\n\n照这样记。\n",
    )
    .expect("写得进");
    std::fs::write(mine(home, "secret.txt"), "不给看").expect("写得进");
    let file = file.to_string_lossy().into_owned();
    if cfg!(windows) {
        file.replace('\\', "/")
    } else {
        file
    }
}

fn one(tool: &str, path: &str) -> Play {
    Play::calls(&[(tool, &serde_json::json!({ "path": path }).to_string())])
}

/// 工作区在 `work/` 的会话，这一级是 `level`，场所 `venue`，`unconfined` 是假的关起来。
async fn session(
    home: &Home,
    script: &Script,
    kit: &Kit,
    level: Level,
    (venue, unconfined): (&str, bool),
) -> Handle {
    let work = home.scratch.0.join("work");
    std::fs::create_dir_all(&work).expect("建得了工作区");
    let opening = Opening {
        permission: Permission {
            level,
            read_only: false,
        },
        attended: false,
        cwd: work.to_string_lossy().into_owned(),
        dirs: Vec::new(),
        sandbox: None,
    };
    let lines = Lines {
        venue: VenueId::parse(venue).expect("场所合写法"),
        confined: !unconfined,
        ..Lines::default()
    };
    home.create_full(script, &kit.catalog(), opening, lines)
        .await
}

/// 说一句，等这一轮说完；交回日志。
async fn turn(home: &Home, handle: &Handle, command: &str) -> Vec<Event> {
    let mut pushes = watch(handle).await;
    ask(handle, command, say("hi")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    home.log(handle.id())
}

/// 日志里工具结果的状态，照先后。
fn statuses(log: &[Event]) -> Vec<ToolStatus> {
    log.iter()
        .filter_map(|event| match &event.body {
            Body::ToolResult(result) => Some(result.status.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn her_skills_are_listed_and_their_folder_is_readable() {
    for level in [Level::Full] {
        let home = Home::new();
        let kit = Kit::new();
        let skill = put(&home);
        let secret = mine(&home, "secret.txt").to_string_lossy().into_owned();
        let script = Script::new([
            one("read", &skill),
            one("write", &skill),
            one("read", &secret),
            Play::Says("好。"),
        ]);
        let handle = session(&home, &script, &kit, level.clone(), ("local", true)).await;
        let log = turn(&home, &handle, "cmd-1").await;
        assert_eq!(
            kit.read.calls().len(),
            2,
            "{level:?}：读技能、旁边的数据根都放行"
        );
        assert_eq!(
            kit.write.calls().len(),
            1,
            "{level:?}：完全放开下写技能同数据根别处（施工 RO-3）"
        );
        assert_eq!(
            statuses(&log),
            vec![ToolStatus::Ok; 3],
            "{level:?}：旁边的数据根施工 RO-2 起读得到"
        );
        // 施工 SF-1 起是第一轮开头的事实 `skills`，不在 system 里。
        let system = &crate::knowledge_tools::said(&script.requests()[0].1);
        assert!(
            system.contains(&format!(
                "Skills you can use, each with its instructions in the file:\n- notes: Take notes. ({skill})\n"
            )),
            "列在第一轮的事实里：{system}"
        );
    }
}

#[tokio::test]
async fn a_confined_group_session_reads_skills_too() {
    let home = Home::new();
    let kit = Kit::new();
    let skill = put(&home);
    let script = Script::new([
        one("read", &skill),
        one("write", &skill),
        Play::Says("好。"),
    ]);
    let handle = session(&home, &script, &kit, Level::Full, ("qq:group:1", false)).await;
    let log = turn(&home, &handle, "cmd-1").await;
    assert_eq!(kit.read.calls().len(), 1, "读放行：{log:#?}");
    assert_eq!(statuses(&log), [ToolStatus::Ok, ToolStatus::Denied]);
}

#[tokio::test]
async fn a_loaded_session_keeps_its_list_and_still_reads_skills() {
    let home = Home::new();
    let kit = Kit::new();
    let skill = put(&home);
    let script = Script::new([Play::Says("好。")]);
    let handle = session(&home, &script, &kit, Level::Full, ("local", true)).await;
    turn(&home, &handle, "cmd-1").await;
    stop(&handle).await;
    let again = Script::new([one("read", &skill), Play::Says("嗯。")]);
    let loaded = home.load_with(handle.id(), &again, &kit.catalog()).await;
    let log = turn(&home, &loaded, "cmd-2").await;
    assert_eq!(kit.read.calls().len(), 1, "载入以后照样放开");
    assert_eq!(statuses(&log), [ToolStatus::Ok]);
    assert_eq!(
        again.requests()[0].1.system,
        script.requests()[0].1.system,
        "列出来的那一块照快照"
    );
}

/// 她用真的 `read` 读技能（施工 X-10 下）：读 `SKILL.md` 的效果标上技能的名字（压后照它重建），读同一个文件夹里的参考资料
/// 不标。
#[tokio::test]
async fn reading_the_skill_file_marks_the_skill_in_the_effect() {
    let home = Home::new();
    let skill = put(&home);
    let reference = home.root.skills().join("notes").join("reference.md");
    std::fs::write(&reference, "参考\n").expect("写得进");
    let reference = reference.to_string_lossy().into_owned();
    let resources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    let tools = Catalog::new(miyu_basesystem::tools(&resources).expect("出厂的资源读得出来"))
        .expect("合写法");
    let read = |path: &str| serde_json::json!({ "file_path": path }).to_string();
    let script = Script::new([
        Play::calls(&[("read", read(&skill).as_str())]),
        Play::calls(&[("read", read(&reference).as_str())]),
        Play::Says("好。"),
    ]);
    let work = home.scratch.0.join("work");
    std::fs::create_dir_all(&work).expect("建得了工作区");
    let opening = Opening {
        cwd: work.to_string_lossy().into_owned(),
        ..Opening::default()
    };
    let handle = home
        .create_full(&script, &tools, opening, Lines::default())
        .await;
    let log = turn(&home, &handle, "cmd-1").await;
    let marks: Vec<Option<String>> = log
        .iter()
        .filter_map(|event| match &event.body {
            Body::ToolResult(result) => Some(result.effects.clone()),
            _ => None,
        })
        .flatten()
        .filter_map(|effect| match effect {
            miyu_kernel::event::Effect::FileRead(read) => Some(read.skill),
            _ => None,
        })
        .collect();
    assert_eq!(marks, [Some("notes".to_string()), None], "{log:#?}");
}

/// 读技能的工具照职能认、不照名字（施工 XG-2 上，`64-工具职能.md` 第四节）：工具面上没有叫 `read` 的，有一件第三方声明了
/// `read_file`、叫 `open_file` 的，技能照样列进 system；新会话的快照里记着它的职能。
#[tokio::test]
async fn a_third_party_file_reader_lists_skills_without_a_tool_named_read() {
    let home = Home::new();
    let skill = put(&home);
    let reader = Fake::from_spec(
        miyu_tool::Spec {
            role: Some(miyu_kernel::tool::Role::ReadFile),
            ..Fake::new("open_file", Access::Read, Act::Echo)
                .spec()
                .clone()
        },
        Act::Echo,
    );
    let tools = Catalog::new([reader as Arc<dyn Tool>]).expect("合写法");
    let script = Script::new([Play::Says("好。")]);
    let handle = home
        .create_full(&script, &tools, Opening::default(), Lines::default())
        .await;
    turn(&home, &handle, "cmd-1").await;
    // 施工 SF-1 起是第一轮开头的事实 `skills`，不在 system 里。
    let system = &crate::knowledge_tools::said(&script.requests()[0].1);
    assert!(
        system.contains(&format!(
            "Skills you can use, each with its instructions in the file:\n- notes: Take notes. ({skill})\n"
        )),
        "列在第一轮的事实里：{system}"
    );
}
