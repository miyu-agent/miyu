//! 哪些请求在后台答（施工 8-20 补、V-6 上、7-4 修）：`job.stop` 要等子代理停完，在后台答，不挡同一条连接后面的请求。

use std::sync::Arc;

use miyu_kernel::id::CommandId;
use miyu_session::testkit::Script;
use miyu_store::resources::ResourceRoot;
use miyu_tool::Catalog;
use serde_json::json;

use super::answered_later;
use crate::Core;
use crate::test_support::{resources, temp_root};
use crate::wire::Request;

#[test]
fn stopping_a_job_is_answered_in_the_background() {
    let (root, _dir) = temp_root("later");
    let core = Core::new(
        root,
        ResourceRoot::at(resources()),
        Arc::new(Script::new([])),
        Catalog::default(),
        None,
        "token".to_string(),
    );
    let request = |method: &str| Request {
        id: CommandId::parse("c1").expect("合写法"),
        method: method.to_string(),
        params: json!({"session": "s", "job": "j1"}),
    };
    assert!(answered_later(&core, &request("job.stop")));
    assert!(answered_later(&core, &request("model.call")));
    assert!(!answered_later(&core, &request("session.list")));
}

/// 装、卸、升级软件包在后台答，连接断了也办完（施工 PK-9）；看一眼照旧按顺序答。
#[test]
fn package_changes_are_answered_in_the_background_and_outlive_the_connection() {
    let (root, _dir) = temp_root("later-packages");
    let core = Core::new(
        root,
        ResourceRoot::at(resources()),
        Arc::new(Script::new([])),
        Catalog::default(),
        None,
        "token".to_string(),
    );
    let request = |method: &str, params: serde_json::Value| Request {
        id: CommandId::parse("c1").expect("合写法"),
        method: method.to_string(),
        params,
    };
    for method in ["package.install", "package.remove", "package.upgrade"] {
        let asked = request(method, json!({"source": "app"}));
        assert!(answered_later(&core, &asked), "{method}");
        assert!(super::outlives_connection(&asked), "{method}");
    }
    let preview = request("package.install", json!({"source": "app", "preview": true}));
    assert!(!answered_later(&core, &preview), "看一眼照旧按顺序答");
    assert!(!super::outlives_connection(&request("job.stop", json!({}))));
}

/// 要等补索引、会碰网络的在后台答（施工 CB-1）；列库、列文档、搜只有带 `wait: true` 的在后台答，不带的照顺序答。
#[test]
fn slow_knowledge_and_network_methods_are_answered_in_the_background() {
    let (root, _dir) = temp_root("later-slow");
    let core = Core::new(
        root,
        ResourceRoot::at(resources()),
        Arc::new(Script::new([])),
        Catalog::default(),
        None,
        "token".to_string(),
    );
    let request = |method: &str, params: serde_json::Value| Request {
        id: CommandId::parse("c1").expect("合写法"),
        method: method.to_string(),
        params,
    };
    for method in ["kb.reindex", "kb.mount", "kb.delete", "kb.read"] {
        assert!(
            answered_later(&core, &request(method, json!({"kb": "a"}))),
            "{method}"
        );
    }
    for method in ["kb.list", "kb.documents", "kb.search"] {
        let waiting = request(method, json!({"kb": "a", "query": "q", "wait": true}));
        assert!(answered_later(&core, &waiting), "{method}");
        let glance = request(method, json!({"kb": "a", "query": "q"}));
        assert!(
            !answered_later(&core, &glance),
            "{method} 不带 wait 的照顺序答"
        );
        let not_waiting = request(method, json!({"kb": "a", "query": "q", "wait": false}));
        assert!(!answered_later(&core, &not_waiting), "{method}");
    }
    for method in [
        "package.info",
        "package.search",
        "package.sync",
        "package.upgrades",
        "package.check",
        "package.clean",
        "model.list",
        "model.embed",
        "provider.detect",
        "provider.catalog",
        "provider.test",
        "session.quota",
        "session.recap",
        "driver.check",
        "usage.query",
        "usage.convert",
        "session.export",
        "session.import",
        "trash.list",
        "trash.purge",
        "trash.clear",
        "mcp.login",
        "mcp.login_finish",
    ] {
        let asked = request(method, json!({}));
        assert!(answered_later(&core, &asked), "{method}");
        assert!(
            !super::outlives_connection(&asked),
            "{method} 连接断了跟着停"
        );
    }
    assert!(!answered_later(
        &core,
        &request("kb.add", json!({"kb": "a"}))
    ));
    // 恢复照顺序答（施工 TRI-2）：后面的请求看得到它回来了。
    assert!(!answered_later(
        &core,
        &request("trash.restore", json!({"session": "x"}))
    ));
}
