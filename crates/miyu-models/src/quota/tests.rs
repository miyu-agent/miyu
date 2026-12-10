//! 额度的纯逻辑（施工 QU-1）：档案的写法、配置盖地址、只在官方主机上查（施工 QK-1）、读 opencode Go 的回应；DeepSeek 的余额
//! （施工 QU-2）在 `tests/deepseek.rs`。

use miyu_config::Value as ConfigValue;
use serde_json::json;

use super::*;
use crate::profile::{Profile, Profiles};

/// 2026-11-14 实测的回应。
const REPLY: &str = r#"{"usage":{"rolling":{"status":"ok","percent":4,"resetsAt":"2026-11-14T08:31:28.000Z"},"weekly":{"status":"ok","percent":12.5,"resetsAt":"2026-11-17T00:00:00.000Z"},"monthly":{"status":"ok","percent":30,"resetsAt":"2026-12-01T00:00:00.000Z"}}}"#;

fn go() -> Quota {
    Quota {
        url: "https://opencode.ai/inference/go/v1/usage".to_string(),
        format: QuotaFormat::OpencodeGo,
    }
}

#[test]
fn the_profile_takes_a_quota_with_its_format() {
    let profiles = Profiles::parse(&json!({"providers": {"opencode-go": {
        "quota": {"url": "https://opencode.ai/inference/go/v1/usage", "format": "opencode-go"}
    }}}))
    .expect("读得进来");
    assert_eq!(profiles.providers["opencode-go"].quota, Some(go()));
    for wrong in [
        json!({"url": "https://x.invalid"}),
        json!({"url": "https://x.invalid", "format": "nope"}),
        json!({"url": "https://x.invalid", "format": "opencode-go", "more": 1}),
    ] {
        let parsed = Profiles::parse(&json!({"providers": {"a": {"quota": wrong}}}));
        assert!(parsed.is_err(), "{wrong}");
    }
}

/// opencode Go 的档案：没写地址（照目录），查额度照 [`go`]；`quota` 是 `None` 的什么都没写。
fn go_profile(quota: Option<Quota>) -> Profile {
    Profile {
        quota,
        ..Profile::default()
    }
}

/// 目录给 opencode Go 的地址（出厂快照里的那一个）。
const GO_BASE: &str = "https://opencode.ai/zen/go/v1";

fn literal(url: &str) -> Address {
    Address::Literal(url.to_string())
}

#[test]
fn the_config_moves_the_address_but_needs_the_profile() {
    let mut values = Values::default();
    let at = |values: &Values, profile: &Profile| {
        settled(profile, values, "opencode-go", &literal(GO_BASE))
    };
    assert_eq!(at(&values, &go_profile(Some(go()))), Some(go()));
    values.set(
        "providers.opencode-go.quota.url",
        ConfigValue::Text("https://moved.invalid/usage".into()),
    );
    let moved = at(&values, &go_profile(Some(go()))).expect("档案有");
    assert_eq!(moved.url, "https://moved.invalid/usage");
    assert_eq!(moved.format, QuotaFormat::OpencodeGo);
    assert_eq!(at(&values, &go_profile(None)), None, "格式只有档案知道");
}

/// 施工 QK-1：档案没写地址的一家，官方主机照 `quota` 地址的；说话的地址在别的主机上的不查，改了查的地址也不查。
#[test]
fn the_quota_is_asked_only_where_the_provider_talks_to_the_official_host() {
    let profile = go_profile(Some(go()));
    let mut moved = Values::default();
    moved.set(
        "providers.opencode-go.quota.url",
        ConfigValue::Text("https://relay.example.invalid/usage".into()),
    );
    for values in [Values::default(), moved] {
        let at = |base_url: Address| settled(&profile, &values, "opencode-go", &base_url);
        for official in [
            GO_BASE,
            "https://opencode.ai/inference/go/openai/v1",
            "https://OPENCODE.ai:443/inference/go/anthropic/v1",
        ] {
            assert!(at(literal(official)).is_some(), "{official}");
        }
        for elsewhere in [
            "https://relay.example.invalid/v1",
            "https://relay.example.invalid/opencode.ai/v1",
            "https://opencode.ai@relay.example.invalid/v1",
            "https://opencode.ai.relay.example.invalid/v1",
            "",
        ] {
            assert_eq!(
                at(literal(elsewhere)),
                None,
                "地址不是官方的不查：{elsewhere}"
            );
        }
        assert_eq!(
            at(Address::Env("GO_URL".to_string())),
            None,
            "环境变量的不查"
        );
    }
}

#[test]
fn the_go_reply_reads_into_three_windows_in_order() {
    let reading = read(QuotaFormat::OpencodeGo, REPLY.as_bytes()).expect("读得出");
    assert_eq!(reading.balance, None);
    let windows = reading.windows;
    let ids: Vec<_> = windows.iter().map(|window| window.id.as_str()).collect();
    assert_eq!(ids, ["rolling", "weekly", "monthly"]);
    assert_eq!(windows[0].percent, Number::from(4));
    assert_eq!(windows[1].percent.as_f64(), Some(12.5));
    assert_eq!(windows[0].status, "ok");
    assert_eq!(windows[0].resets_at.to_string(), "2026-11-14T08:31:28.000Z");
}

#[test]
fn a_missing_window_is_left_out_and_a_broken_one_spoils_the_reply() {
    let one =
        r#"{"usage":{"weekly":{"status":"ok","percent":1,"resetsAt":"2026-11-17T00:00:00.000Z"}}}"#;
    let windows = read(QuotaFormat::OpencodeGo, one.as_bytes())
        .expect("读得出")
        .windows;
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].id, WindowId::Weekly);
    for broken in [
        "not json",
        "{}",
        r#"{"usage":{}}"#,
        r#"{"usage":{"rolling":{"status":"ok","percent":"4","resetsAt":"2026-11-14T08:31:28.000Z"}}}"#,
        r#"{"usage":{"rolling":{"percent":4,"resetsAt":"2026-11-14T08:31:28.000Z"}}}"#,
        r#"{"usage":{"rolling":{"status":"ok","percent":4,"resetsAt":"tomorrow"}}}"#,
    ] {
        assert!(
            read(QuotaFormat::OpencodeGo, broken.as_bytes()).is_err(),
            "{broken}"
        );
    }
}

#[test]
fn reset_times_read_any_rfc3339_form_into_utc() {
    let at = |text: &str| {
        let reply = format!(
            r#"{{"usage":{{"rolling":{{"status":"ok","percent":1,"resetsAt":"{text}"}}}}}}"#
        );
        read(QuotaFormat::OpencodeGo, reply.as_bytes())
            .ok()
            .map(|reading| reading.windows[0].resets_at.to_string())
    };
    let wanted = Some("2026-11-14T08:31:28.000Z".to_string());
    for same in [
        "2026-11-14T08:31:28.000Z",
        "2026-11-14T08:31:28Z",
        "2026-11-14t08:31:28z",
        "2026-11-14 08:31:28Z",
        "2026-11-14T08:31:28.000123Z",
        "2026-11-14T17:31:28+09:00",
        "2026-11-14T03:01:28-05:30",
        "2026-11-14T08:31:28+00:00",
    ] {
        assert_eq!(at(same), wanted, "{same}");
    }
    assert_eq!(
        at("2026-11-14T08:31:28.5Z"),
        Some("2026-11-14T08:31:28.500Z".to_string())
    );
    for broken in [
        "2026-11-14T08:31:28",
        "2026-11-14T08:31:28.Z",
        "2026-11-14T08:31:28+0900",
        "2026-11-14T08:31:28+24:00",
        "2026-11-14T08:31:28++9:00",
        "2026-11-14X08:31:28Z",
        "2026-02-30T08:31:28Z",
        "2026-11-14T08:31:60Z",
    ] {
        assert_eq!(at(broken), None, "{broken}");
    }
}

mod deepseek;
