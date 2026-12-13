//! 调用的事实（施工 X-43、VL-2）：本机的会话是主人；关起来的场所会话照这一轮开口的人，没人开口的、几个人里有一个不是的、别的一轮
//! 的、没记下的都不是；没关起来的场所会话（例如语音助手、主人私聊）没人开口或没记下时仍是主人，只有明确有非主人发言才不是。

use miyu_kernel::id::{ExternalId, Seq};

use super::*;

fn speaker(id: &str, owner: bool) -> Speaker {
    Speaker {
        id: ExternalId::parse(id).expect("合写法"),
        owner,
    }
}

fn turn(seq: u64) -> TurnId {
    TurnId::new(Seq::new(seq).expect("序号合写法"))
}

fn callers(venue: &str, confined: bool) -> Callers {
    Callers::new(VenueId::parse(venue).expect("合写法"), confined, None, None)
}

#[test]
fn a_venue_round_is_the_owners_only_when_every_speaker_is() {
    for (speakers, owner) in [
        (vec![speaker("qq:1", true)], true),
        (vec![speaker("qq:1", true), speaker("qq:2", true)], true),
        (vec![speaker("qq:1", true), speaker("qq:2", false)], false),
        (vec![speaker("qq:2", false)], false),
        (Vec::new(), false),
    ] {
        let mut group = callers("qq:group:1", true);
        group.start(turn(5), &speakers);
        let caller = group.of(Some(turn(5)));
        assert_eq!(caller.owner, owner, "{speakers:?}");
        assert_eq!(caller.venue.as_str(), "qq:group:1");
    }
}

#[test]
fn another_round_or_none_recorded_is_not_the_owners() {
    let mut group = callers("qq:group:1", true);
    assert!(!group.of(Some(turn(5))).owner, "没记下的");
    group.start(turn(5), &[speaker("qq:1", true)]);
    assert!(!group.of(Some(turn(9))).owner, "别的一轮");
    assert!(!group.of(None).owner, "不在哪一轮的");
}

#[test]
fn a_local_session_is_always_the_owners() {
    let local = callers("local", false);
    assert!(local.of(None).owner);
    let mut local = callers("local", false);
    local.start(turn(5), &[]);
    assert!(local.of(Some(turn(5))).owner);
}

#[test]
fn an_unconfined_venue_stays_the_owners_when_nobody_spoke() {
    let mut voice = callers("voice:local", false);
    assert!(voice.of(None).owner, "没记下的仍是主人");
    assert!(voice.of(Some(turn(5))).owner, "别的一轮仍是主人");
    voice.start(turn(5), &[]);
    assert!(
        voice.of(Some(turn(5))).owner,
        "后台任务/重启恢复没人开口仍是主人"
    );
    voice.start(turn(6), &[speaker("voice:owner", true)]);
    assert!(voice.of(Some(turn(6))).owner);
    voice.start(turn(7), &[speaker("qq:2", false)]);
    assert!(!voice.of(Some(turn(7))).owner, "明确有非主人发言时不是");
}

/// 交出去的调用带着现在的模型和日志目录（施工 E-M）：换了模型以后派的照新的。
#[test]
fn a_call_carries_the_model_in_use_and_the_log_dir() {
    let log = std::path::PathBuf::from("/data/home/alice/sessions/s");
    let mut callers = Callers::new(
        VenueId::parse("local").expect("合写法"),
        false,
        Some(log.clone()),
        None,
    );
    assert_eq!(callers.of(None).model, None, "还没解析过模型");
    assert_eq!(callers.of(None).log, Some(log));
    let in_use = InUse {
        model: "m".to_string(),
        effort: "high".to_string(),
    };
    callers.model = Some(in_use.clone());
    assert_eq!(callers.of(Some(turn(1))).model, Some(in_use));
}

/// 交限额时记下的人格交给以后派的调用（施工 TC-1）：换了人格的照新的。
#[test]
fn the_persona_in_use_goes_with_the_call() {
    let mut local = callers("local", false);
    assert_eq!(local.of(None).persona, None, "还没交过");
    local.persona = Some("miyu".to_string());
    assert_eq!(local.of(None).persona.as_deref(), Some("miyu"));
    local.persona = None;
    assert_eq!(local.of(None).persona, None, "换成无人格");
}
