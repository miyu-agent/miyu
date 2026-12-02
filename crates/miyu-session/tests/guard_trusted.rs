//! 关起来的会话里这一轮谁叫的（施工 SEC-9，`internal/blueprint/kernel/session.md`「这一轮谁叫的」）：主人本人、桥报了可信的人
//! 直接叫她的，这一轮照会话的级别判（这里完全放开：工作区外读得到、命令放行）；群友、群里管理的人叫的，桥没担保直接叫她的
//! （判官、看一眼开的）照旧只碰得到工作区、不跑命令；主人叫的一轮中途并进群友的话，之后的调用照关着判，已经在跑的不追溯。
//! 工具是报路径的假工具，不碰真沙盒（真沙盒里跑的在 `sandbox_member.rs`）。

use std::sync::Arc;

use miyu_kernel::block::{Block, Text};
use miyu_kernel::event::{Body, Event, Level, Permission, ToolStatus, VenueMessage};
use miyu_kernel::id::{ExternalId, ModuleId, Seq, VenueId};
use miyu_kernel::origin::{By, External, Module, Role};
use miyu_kernel::session::{Command, Outcome};
use miyu_kernel::tool::Access;
use miyu_session::Handle;
use miyu_session::testkit::{Play, Script};
use miyu_tool::testkit::{Act, Fake};
use miyu_tool::{Catalog, Tool};
use tokio::sync::Barrier;

use crate::support::*;

/// 群里的 `n` 号人：`owner` 是对应表认出的主人，`trusted` 是桥报了可信的，`role` 是桥报的身份。
fn someone(n: u32, owner: bool, trusted: bool, role: Option<Role>) -> By {
    By::External(External {
        venue: VenueId::parse("qq:group:1").expect("合写法"),
        id: ExternalId::parse(&format!("qq:{n}")).expect("合写法"),
        owner,
        role,
        trusted,
    })
}

fn owner() -> By {
    someone(1, true, false, None)
}

fn vouched() -> By {
    someone(2, false, true, None)
}

fn member() -> By {
    someone(3, false, false, None)
}

/// 平台桥：照记下的几条开轮的是它。
fn bridge() -> By {
    By::Module(Module {
        id: ModuleId::parse("onebot").expect("合写法"),
    })
}

/// 读、跑命令的两件假工具，读报参数里的路径；`wait` 什么路径都不报，等凑齐两个才回。
struct Kit {
    read: Arc<Fake>,
    shell: Arc<Fake>,
    wait: Arc<Fake>,
    barrier: Arc<Barrier>,
}

impl Kit {
    fn new() -> Kit {
        let barrier = Arc::new(Barrier::new(2));
        Kit {
            read: Fake::new("read", Access::Read, Act::Echo),
            shell: Fake::commanding("shell", Access::Execute, None, Act::Echo),
            wait: Fake::new("wait", Access::Read, Act::Meets(Arc::clone(&barrier))),
            barrier,
        }
    }

    fn catalog(&self) -> Catalog {
        Catalog::new([
            Arc::clone(&self.read) as Arc<dyn Tool>,
            Arc::clone(&self.shell) as Arc<dyn Tool>,
            Arc::clone(&self.wait) as Arc<dyn Tool>,
        ])
        .expect("合写法")
    }
}

/// 场地里工作区外面的一个文件。
fn elsewhere(home: &Home) -> String {
    let dir = home.scratch.0.join("elsewhere");
    std::fs::create_dir_all(&dir).expect("建得了别处");
    let file = dir.join("possible");
    std::fs::write(&file, "0-11").expect("写得进");
    file.to_string_lossy().into_owned()
}

/// 读工作区外面的那个文件，再跑一条命令，说好。
fn reading_and_running(home: &Home) -> Script {
    let path = serde_json::json!({ "path": elsewhere(home) }).to_string();
    Script::new([
        Play::calls(&[("read", path.as_str())]),
        Play::calls(&[(
            "shell",
            "{\"command\": \"cat /sys/devices/system/cpu/possible\"}",
        )]),
        Play::Says("好。"),
    ])
}

/// 群会话，完全放开，工作区 `work/`，没人能确认，关起来。
async fn group(home: &Home, script: &Script, kit: &Kit) -> Handle {
    let work = home.scratch.0.join("work");
    std::fs::create_dir_all(&work).expect("建得了工作区");
    let opening = Opening {
        permission: Permission {
            level: Level::Full,
            read_only: false,
        },
        attended: false,
        cwd: work.to_string_lossy().into_owned(),
        dirs: Vec::new(),
        sandbox: None,
    };
    let lines = Lines {
        venue: VenueId::parse("qq:group:1").expect("合写法"),
        confined: true,
        ..Lines::default()
    };
    home.create_full(script, &kit.catalog(), opening, lines)
        .await
}

/// `by` 发命令 `command`，编号 `id`：交回记下的序号。
async fn command(handle: &Handle, id_text: &str, by: By, command: Command) -> Vec<Seq> {
    let outcome = within("回应", handle.command(id(id_text), by, command))
        .await
        .expect("会话在跑");
    match outcome {
        Outcome::Accepted { events } => events,
        other => panic!("{id_text} 没收下：{other:?}"),
    }
}

/// 一句旁听，交回它的序号。
async fn overheard(handle: &Handle, id_text: &str, by: By) -> Seq {
    let heard = Command::Send {
        blocks: vec![Block::Text(Text {
            text: "跑一下".to_string(),
        })],
        urgent: false,
        venue: Some(Box::new(VenueMessage {
            msg: id_text.to_string(),
            ambient: true,
            ..VenueMessage::default()
        })),
    };
    command(handle, id_text, by, heard).await[0]
}

/// 桥照 `to` 开一轮（跑着的并进去），`direct` 是担保这几条都是直接叫她的。
fn respond(to: &[Seq], direct: bool) -> Command {
    Command::Respond {
        to: to.to_vec(),
        facts: Vec::new(),
        tail: None,
        direct,
    }
}

/// 日志里工具结果的结局，照先后。
fn statuses(log: &[Event]) -> Vec<ToolStatus> {
    log.iter()
        .filter_map(|event| match &event.body {
            Body::ToolResult(result) => Some(result.status.clone()),
            _ => None,
        })
        .collect()
}

/// `by` 直接说一句开一轮，等这一轮说完：交回工具结果的结局。
async fn spoken_by(by: By) -> (Vec<ToolStatus>, (usize, usize)) {
    let home = Home::new();
    let kit = Kit::new();
    let handle = group(&home, &reading_and_running(&home), &kit).await;
    let mut pushes = watch(&handle).await;
    command(&handle, "cmd-1", by, say("跑一下")).await;
    until_turn_ends(&mut pushes).await;
    let ran = (kit.read.calls().len(), kit.shell.calls().len());
    (statuses(&home.log(handle.id())), ran)
}

#[tokio::test]
async fn the_owner_or_whom_the_bridge_vouches_for_goes_by_the_level() {
    for by in [owner(), vouched()] {
        assert_eq!(
            spoken_by(by.clone()).await,
            (vec![ToolStatus::Ok, ToolStatus::Ok], (1, 1)),
            "{by:?}"
        );
    }
}

#[tokio::test]
async fn a_member_or_a_manager_stays_confined() {
    let manager = someone(4, false, false, Some(Role::Manager));
    for by in [member(), manager] {
        assert_eq!(
            spoken_by(by.clone()).await,
            (vec![ToolStatus::Denied, ToolStatus::Denied], (0, 0)),
            "{by:?}"
        );
    }
}

/// 桥照记下的几条开一轮：全是可信的人、担保直接叫她的才照级别；没担保的（判官、看一眼）、有一句群友的照旧关着。
#[tokio::test]
async fn a_respond_goes_by_the_level_only_when_vouched_direct_and_trusted() {
    for (heard, direct, opened) in [
        (vec![owner(), vouched()], true, ToolStatus::Ok),
        (vec![owner()], false, ToolStatus::Denied),
        (vec![owner(), member()], true, ToolStatus::Denied),
    ] {
        let home = Home::new();
        let kit = Kit::new();
        let handle = group(&home, &reading_and_running(&home), &kit).await;
        let mut to = Vec::new();
        for (k, by) in heard.iter().enumerate() {
            to.push(overheard(&handle, &format!("h{k}"), by.clone()).await);
        }
        let mut pushes = watch(&handle).await;
        command(&handle, "r1", bridge(), respond(&to, direct)).await;
        until_turn_ends(&mut pushes).await;
        assert_eq!(
            statuses(&home.log(handle.id())),
            [opened.clone(), opened.clone()],
            "{heard:?} direct={direct}"
        );
    }
}

/// 主人叫的一轮跑着时并进群友的一句：在跑的那一件照跑完，之后读工作区外面的照关着拒。
#[tokio::test]
async fn a_member_joining_the_owner_s_turn_confines_what_comes_after() {
    let home = Home::new();
    let kit = Kit::new();
    let path = serde_json::json!({ "path": elsewhere(&home) }).to_string();
    let script = Script::new([
        Play::calls(&[("wait", "{}")]),
        Play::calls(&[("read", path.as_str())]),
        Play::Says("好。"),
    ]);
    let handle = group(&home, &script, &kit).await;
    let first = overheard(&handle, "h1", owner()).await;
    let second = overheard(&handle, "h2", member()).await;
    let mut pushes = watch(&handle).await;
    command(&handle, "r1", bridge(), respond(&[first], true)).await;
    within("wait 开跑", async {
        while kit.wait.calls().is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await;
    command(&handle, "r2", bridge(), respond(&[second], true)).await;
    kit.barrier.wait().await;
    until_turn_ends(&mut pushes).await;
    let log = home.log(handle.id());
    assert!(
        log.iter().any(|event| event.body.kind() == "turn.joined"),
        "并进了这一轮"
    );
    assert_eq!(statuses(&log), [ToolStatus::Ok, ToolStatus::Denied]);
    assert!(kit.read.calls().is_empty(), "工作区外面的没读");
}
