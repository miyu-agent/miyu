//! 子代理继承父会话的思考强度（施工 SM-2，`internal/blueprint/session/tools.md`「1b. 派子代理」）：
//! 没有使用模型池时（未传 `pool` 且父会话没有使用 `@池`），造完子会话以后、送交代以前给子会话发
//! `ConfigureEffort` 记下父会话的思考强度；传了 `pool` 或父会话用着模型池时不继承。

use std::sync::Arc;

use miyu_kernel::id::CommandId;
use miyu_kernel::origin::{By, Person};
use miyu_kernel::session::{Command, Outcome};

use super::*;
use crate::support::routing::configs;

/// 一家 `a`，`models.chat` 是 `a/main`，另有一个开着的模型池 `fast`。
const CONFIG: &str = "[providers.a]\nlocal = false\n\n[models]\nchat = \"a/main\"\n\n\
[pools.fast]\nmodels = [\"a/x\"]\nsubagent = true\ndescription = \"Quick lookups.\"\n";

/// 调一次 `subagent`，带池 `pool`。
fn pooled(title: &str, pool: &str) -> (&'static str, String) {
    let args = serde_json::json!({"description": title, "prompt": title, "pool": pool});
    ("subagent", args.to_string())
}

/// 照配置 `CONFIG` 造主会话，模型引用为 `model`，并给会话记上思考强度 `effort`。
async fn parent_with_effort(
    home: &mut Home,
    script: &Script,
    table: &Arc<Table>,
    model: Option<&str>,
    effort: Option<&str>,
) -> Handle {
    home.configs = configs(CONFIG, &[]);
    let lines = Lines {
        sessions: Some(Arc::clone(table) as Arc<dyn SessionPort>),
        model: model.map(str::to_string),
        ..Lines::default()
    };
    let handle = home
        .create_full(script, &basesystem(home), Opening::default(), lines)
        .await;
    if let Some(level) = effort {
        let outcome = handle
            .command(
                CommandId::parse("set-effort").expect("合写法"),
                By::Person(Person::default()),
                Command::SetEffort {
                    level: Some(level.to_string()),
                },
            )
            .await
            .expect("会话还在");
        assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    }
    handle
}

/// 交给子会话 `child` 的命令列表，照发送先后。
fn commands_for(table: &Table, child: &SessionId) -> Vec<(String, Command)> {
    table
        .sent()
        .into_iter()
        .filter(|(session, _, _, _)| session == child)
        .map(|(_, id, _, command)| (id.as_str().to_string(), command))
        .collect()
}

/// 没有使用模型池时，子代理继承父会话的思考强度，且在交代之前记下；指定了模型池时不继承。
#[tokio::test]
async fn subagent_inherits_effort_without_pool_and_skips_with_pool() {
    let mut home = Home::new();
    let table = Arc::new(Table::default());
    let script = Script::new([
        calls(&[subagent("不选池", "不选池"), pooled("选池", "fast")]),
        Play::Says("派出去了。"),
    ]);
    let handle = parent_with_effort(&mut home, &script, &table, None, Some("high")).await;
    let log = one_turn(&home, &handle, 1).await;
    let started: Vec<_> = results(&log)
        .into_iter()
        .flat_map(|r| r.effects.iter())
        .filter_map(|e| match e {
            Effect::JobStarted(started) => Some((
                started.title.clone(),
                started.session.clone().expect("子代理带会话编号"),
            )),
            _ => None,
        })
        .collect();
    let plain = &started
        .iter()
        .find(|(title, _)| title == "不选池")
        .expect("派出不选池")
        .1;
    let pooled = &started
        .iter()
        .find(|(title, _)| title == "选池")
        .expect("派出选池")
        .1;

    let plain_cmds = commands_for(&table, plain);
    assert_eq!(
        plain_cmds.len(),
        2,
        "不选池应先发 SetEffort 再发 Send：{plain_cmds:?}"
    );
    assert!(
        plain_cmds[0].0.ends_with("/effort"),
        "第一条命令编号应以 /effort 结尾：{}",
        plain_cmds[0].0
    );
    assert_eq!(
        plain_cmds[0].1,
        Command::SetEffort {
            level: Some("high".to_string())
        }
    );
    assert!(
        plain_cmds[1].0.ends_with("/prompt"),
        "第二条命令编号应以 /prompt 结尾：{}",
        plain_cmds[1].0
    );
    assert!(matches!(plain_cmds[1].1, Command::Send { .. }));

    let pooled_cmds = commands_for(&table, pooled);
    assert_eq!(
        pooled_cmds.len(),
        1,
        "指定模型池时不继承思考强度，只发 Send：{pooled_cmds:?}"
    );
    assert!(matches!(pooled_cmds[0].1, Command::Send { .. }));
}

/// 父会话本身使用模型池（`@fast`）时，即使日志里曾记过思考强度，派出的子代理也不继承。
#[tokio::test]
async fn subagent_does_not_inherit_effort_when_parent_uses_pool() {
    let mut home = Home::new();
    let table = Arc::new(Table::default());
    let script = Script::new([
        calls(&[subagent("父用池", "父用池")]),
        Play::Says("派出去了。"),
    ]);
    let handle = parent_with_effort(&mut home, &script, &table, Some("@fast"), Some("high")).await;
    let _log = one_turn(&home, &handle, 1).await;
    let sent = table.sent();
    assert_eq!(
        sent.len(),
        1,
        "父会话使用模型池时子代理不继承思考强度：{sent:?}"
    );
    assert!(matches!(sent[0].3, Command::Send { .. }));
}
