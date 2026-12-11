//! 清单声明的主人（施工 VA-1 起，VL-1 改成照清单读，`internal/blueprint/venues.md`「清单声明的主人」）：平台桥的清单写了
//! `[connection] owner = "voice:owner"`，桥报这个号不用写进对应表就是主人本人：私聊不关，说的话记成本人，`venue.binding` 答
//! 是主人。别的平台的桥报同一个号不算（照场所的平台认），照外人关起来、记成外部身份。核心不再认写死的 `voice`：同一个平台
//! 没声明的，这个号照外人。

use serde_json::json;

use miyu_kernel::event::Body;
use miyu_kernel::origin::By;
use miyu_session::testkit::{Play, Script};
use miyu_store::log::read_events;

use crate::support::extensions::*;
use crate::support::served::{replies, served_core};
use crate::support::*;

/// 清单 `[connection]` 里声明主人的那一行（`[connection]` 是清单最后一张表，接在后面就是它的）。
const OWNER: &str = "owner = \"voice:owner\"\n";

/// 平台是 `platform` 的桥在场所 `venue` 开 `voice:owner` 的私聊、说一句、问对应表：交回造会话那一条记的关不关、那句话记成谁、
/// `venue.binding` 答的。`declared` 是桥自己的清单声明了这个主人；`elsewhere` 另装一个不拉起的 `voice` 平台的包声明它。
async fn opened(platform: &str, venue: &str, declared: bool, elsewhere: bool) -> (bool, By, bool) {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "bridge");
    let open = json!({"venue": venue, "kind": "private", "peer": "voice:owner"}).to_string();
    install_bridge_on(
        &home,
        "bridge",
        &program.name(),
        &steps(&[
            &step,
            "hello",
            &format!("ask:venue.session:{open}"),
            r#"ask:session.send:{"session":"{session}","text":"在吗","as":{"external":"voice:owner"}}"#,
            r#"ask:venue.binding:{"id":"voice:owner"}"#,
            "wait",
        ]),
        "always",
        Some(platform),
    );
    if declared {
        declare(&home, "bridge");
    }
    if elsewhere {
        install_bridge_on(&home, "ears", "miyu-ears", &[], "manual", Some("voice"));
        declare(&home, "ears");
    }
    let _core = served_core(&home, &Script::new([Play::Says("在。")]));
    let got = replies(&path, 4).await;
    let session = got[1]["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("造了会话：{got:?}"))
        .to_string();
    assert!(got[2].get("error").is_none(), "{got:?}");
    let owner = got[3]["result"]["owner"]
        .as_bool()
        .unwrap_or_else(|| panic!("答了对应表：{got:?}"));
    let dir = dir(&home, &session);
    let events = read_events(&dir).expect("读得了");
    let Body::SessionCreated(created) = &events[0].body else {
        panic!("第一条是 session.created");
    };
    let said = events
        .iter()
        .find(|event| matches!(event.body, Body::MessageUser(_)))
        .map(|event| event.by.clone())
        .expect("记了那句话");
    (created.confined, said, owner)
}

/// 包 `id` 的清单 `[connection]` 声明主人 `voice:owner`。
fn declare(home: &Home, id: &str) {
    let path = home.root.path().join(format!("opt/{id}/package.toml"));
    let text = std::fs::read_to_string(&path).expect("装了");
    std::fs::write(&path, format!("{text}{OWNER}")).expect("写得进");
}

#[tokio::test]
async fn the_declared_owner_is_the_owner() {
    let (confined, said, owner) = opened("voice", "voice:local", true, false).await;
    assert!(!confined, "主人的私聊不关");
    assert!(matches!(said, By::Person(_)), "记成本人：{said:?}");
    assert!(owner, "接这个平台的桥问，答是主人");
}

#[tokio::test]
async fn another_bridge_cannot_claim_the_declared_owner() {
    let (confined, said, owner) = opened("qq", "qq:private:1", false, true).await;
    assert!(confined, "不是 voice 的场所，照外人关起来");
    assert!(
        matches!(&said, By::External(external) if !external.owner),
        "记成外部身份、不是主人：{said:?}"
    );
    assert!(!owner, "别的平台的桥问，不答是主人");
}

#[tokio::test]
async fn an_undeclared_voice_platform_has_no_built_in_owner() {
    let (confined, said, owner) = opened("voice", "voice:local", false, false).await;
    assert!(confined, "核心不认写死的 voice：没声明的照外人关起来");
    assert!(
        matches!(&said, By::External(external) if !external.owner),
        "记成外部身份、不是主人：{said:?}"
    );
    assert!(!owner);
}
