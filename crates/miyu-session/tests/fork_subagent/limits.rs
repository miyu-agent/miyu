//! fork 子代理的记忆照子代理、派普通子代理照深度上限（施工 A-F 中），步数上限照 fork 的出厂数（施工 AE-1）。

use super::*;

/// 记忆照子代理（施工 A-F 中）：工具面上照父会话有记忆的几件（快照是同一份），可 fork 子代理不召回、不记，调了也记不下。
#[tokio::test]
async fn a_fork_does_not_remember_like_a_subagent() {
    let home = Home::new();
    let forks = Forks::new(&home);
    let script = Script::new([
        subagent(serde_json::json!({"fork": true})),
        Play::Says("派出去了。"),
        Play::calls(&[("remember", r#"{"class":"user","text":"团子爱吃鸡胸肉"}"#)]),
        Play::Says("好。"),
    ]);
    let resources = home.resources.path();
    let tools = Catalog::in_packages(vec![
        (
            miyu_tool::BASESYSTEM,
            miyu_basesystem::tools(resources).expect("读得出"),
        ),
        (
            miyu_memory::PACKAGE,
            miyu_memory::tools(resources).expect("读得出"),
        ),
    ])
    .expect("合写法");
    let lines = Lines {
        sessions: Some(Arc::clone(&forks) as Arc<dyn SessionPort>),
        ..Lines::default()
    };
    let parent = home
        .create_full(&script, &tools, Opening::default(), lines)
        .await;
    turn(&home, &parent, 1).await;
    let (_, child) = forks.forked().remove(0);
    let (_, id, by, command) = forks.sent().remove(0);
    let branch = home
        .load_full(
            &child,
            &script,
            &tools,
            &environment().cwd,
            Some(Arc::clone(&forks) as Arc<dyn SessionPort>),
        )
        .await;
    within("交代的回应", branch.command(id, by, command))
        .await
        .expect("子会话在跑");
    let child_log = until_logged(&home, &child, |log| {
        log.iter()
            .filter(|event| matches!(event.body, Body::TurnEnded(_)))
            .count()
            >= 2
    })
    .await;
    let said = text(results(&child_log).last().expect("有结果"));
    assert!(!said.contains("Saved as"), "fork 子代理记不下：{said}");
    let requests = script.requests();
    let names = |n: usize| -> Vec<String> {
        requests[n]
            .1
            .tools
            .iter()
            .map(|tool| tool.name.clone())
            .collect()
    };
    assert!(
        names(2).contains(&"remember".to_string()),
        "工具面照父会话的"
    );
    stop(&branch).await;
    stop(&parent).await;
}

/// fork 子代理派普通子代理照深度上限（施工 A-F 中）：父会话是上限下一层的子代理，fork 出来的就在上限，工具面照父会话的还有
/// `subagent`，派的时候挡，会话表一个都没造。会话层的分叉也不许从 fork 子代理再分。
#[tokio::test]
async fn a_fork_at_the_depth_limit_starts_no_subagent() {
    let home = Home::new();
    let forks = Forks::new(&home);
    let script = Script::new([
        subagent(serde_json::json!({"fork": true})),
        Play::Says("派出去了。"),
        subagent(serde_json::json!({})),
        Play::Says("自己做。"),
    ]);
    let tools = basesystem(&home);
    let lines = Lines {
        sessions: Some(Arc::clone(&forks) as Arc<dyn SessionPort>),
        lineage: Some(Lineage {
            parent: SessionId::parse(crate::support::table::OTHER).expect("合写法"),
            depth: miyu_policy::JOB_DEPTH - 1,
            workspace_from: None,
        }),
        ..Lines::default()
    };
    let parent = home
        .create_full(&script, &tools, Opening::default(), lines)
        .await;
    turn(&home, &parent, 1).await;
    let (asked, child) = forks.forked().remove(0);
    assert_eq!(asked.lineage.depth, miyu_policy::JOB_DEPTH);
    let (_, id, by, command) = forks.sent().remove(0);
    let branch = home
        .load_full(
            &child,
            &script,
            &tools,
            &environment().cwd,
            Some(Arc::clone(&forks) as Arc<dyn SessionPort>),
        )
        .await;
    within("交代的回应", branch.command(id, by, command))
        .await
        .expect("子会话在跑");
    let child_log = until_logged(&home, &child, |log| {
        log.iter()
            .filter(|event| matches!(event.body, Body::TurnEnded(_)))
            .count()
            >= 2
    })
    .await;
    assert_eq!(
        text(results(&child_log).last().expect("有结果")),
        "The subagent could not be started.\n"
    );
    assert!(
        forks
            .made
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty(),
        "到了上限，一个都没造"
    );
    let again = miyu_session::fork(Fork {
        root: &home.root,
        parent: &child,
        id: new_id(now()),
        cause: CommandId::parse("f1").expect("合写法"),
        by: alice(),
        at: now(),
        index: None,
        seal_after: None,
        within: Some(Within {
            call: subagent_call(&child_log),
            depth: miyu_policy::JOB_DEPTH + 1,
            placeholder: PLACEHOLDER.to_string(),
            read_only: false,
        }),
    })
    .await;
    assert!(
        matches!(again, Err(miyu_session::ForkError::NotMain)),
        "fork 子代理不能再分：{again:?}"
    );
    stop(&branch).await;
    stop(&parent).await;
}

/// 走满出厂步数的那一轮最多等多久（施工 FL-11）。
const FULL_RUN: std::time::Duration = std::time::Duration::from_secs(300);

/// 步数上限（施工 AE-1）：fork 子代理的快照是父会话那一份（有人看着、人开的回合不限），载入以后照 fork 的出厂数
/// [`miyu_policy::steps::FORK_STEPS`] 停：父会话交代开的那一轮请求到第 500 次结束，`step_limit`。
#[tokio::test]
async fn a_fork_stops_at_the_fork_step_limit() {
    let home = Home::new();
    let forks = Forks::new(&home);
    let limit = miyu_policy::steps::FORK_STEPS as usize;
    let reads = (0..=limit).map(|_| Play::calls(&[("read", r#"{"path":"nope.txt"}"#)]));
    let plays = [
        subagent(serde_json::json!({"fork": true})),
        Play::Says("派出去了。"),
    ];
    let script = Script::new(plays.into_iter().chain(reads));
    let tools = basesystem(&home);
    let lines = Lines {
        sessions: Some(Arc::clone(&forks) as Arc<dyn SessionPort>),
        ..Lines::default()
    };
    let parent = home
        .create_full(&script, &tools, Opening::default(), lines)
        .await;
    turn(&home, &parent, 1).await;
    let (_, child) = forks.forked().remove(0);
    let (_, id, by, command) = forks.sent().remove(0);
    let branch = home
        .load_full(
            &child,
            &script,
            &tools,
            &environment().cwd,
            Some(Arc::clone(&forks) as Arc<dyn SessionPort>),
        )
        .await;
    within("交代的回应", branch.command(id, by, command))
        .await
        .expect("子会话在跑");
    // 一轮走满 500 步：单跑约 5 秒，机器忙的时候（CI 并着跑、两个核挤 6 个死循环）一步步排着轮到 CPU 就过了一分钟，多等一会儿
    // （施工 FL-11）。
    let child_log = until_logged_within(&home, &child, FULL_RUN, |log| {
        log.iter()
            .filter(|event| matches!(event.body, Body::TurnEnded(_)))
            .count()
            >= 2
    })
    .await;
    let started = child_log
        .iter()
        .rposition(|event| matches!(event.body, Body::TurnStarted(_)))
        .expect("交代开了一轮");
    let called = child_log[started..]
        .iter()
        .filter(|event| matches!(event.body, Body::ModelCalled(_)))
        .count();
    let ended = child_log.iter().rev().find_map(|event| match &event.body {
        Body::TurnEnded(ended) => Some(ended.reason.clone()),
        _ => None,
    });
    assert_eq!(
        (ended, called),
        (Some(miyu_kernel::event::EndReason::StepLimit), limit)
    );
    stop(&branch).await;
    stop(&parent).await;
}
