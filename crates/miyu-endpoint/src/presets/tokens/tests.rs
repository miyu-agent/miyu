//! 估 token 一共等多久（施工 PR-12）：估得完的都带，卡住的那一个连同后面的不带，到点就交回。

use std::time::Duration;

use super::within;

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

#[tokio::test]
async fn every_estimate_done_in_time_is_kept_and_the_unestimated_are_left_out() {
    let ids = ids(&["full", "broken", "dev"]);
    let counted = within(Duration::from_secs(10), &ids, |id| async move {
        (id != "broken").then_some(7)
    })
    .await;
    let counted: Vec<(&str, u64)> = counted.iter().map(|(id, n)| (id.as_str(), *n)).collect();
    assert_eq!(counted, [("dev", 7), ("full", 7)]);
}

#[tokio::test]
async fn a_stuck_estimate_is_given_up_at_the_deadline() {
    let ids = ids(&["full", "stuck", "dev"]);
    let waited = within(Duration::from_millis(100), &ids, |id| async move {
        if id == "stuck" {
            std::future::pending::<()>().await;
        }
        Some(7)
    });
    // 没有时限的话这里一直等：外面再套一层，坏了的报红，不挂住整套测试。
    let counted = tokio::time::timeout(Duration::from_secs(10), waited)
        .await
        .expect("到点就交回，不等卡住的那一个");
    let counted: Vec<&str> = counted.keys().map(String::as_str).collect();
    assert_eq!(counted, ["full"], "卡住以前估好的照带，卡住的和后面的不带");
}
