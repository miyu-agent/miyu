//! 手写的另配的头（`providers.<id>.headers`）：并进档案那一份、同名不分大小写盖掉、坏格式当场报出来。

use super::*;
use crate::test_support::lookup;
use miyu_config::secret::Reference;

/// 手写的另配的头盖过档案的、不分大小写，值照会话编号换：写了什么发什么，名字里的空白不算，格式不对的当场报出来。
#[test]
fn written_headers_ride_on_top_of_the_profile() {
    let held = go_held(true);
    let written = values(
        "[providers.opencode-go]\nlocal = false\nheaders = [\"X-OpenCode-Session: mine\", \"x-bili-plugin: miyu\", \"x-bili-plugin-conversation: {session_digest}\"]\n",
    );
    let go = provider(&written, &held.knowledge(), "opencode-go").expect("目录推得出");
    assert_eq!(
        go.headers("ses-1", &lookup(&[])).expect("没有引用").plain,
        [
            ("X-OpenCode-Session".to_string(), "mine".to_string()),
            ("x-bili-plugin".to_string(), "miyu".to_string()),
            (
                "x-bili-plugin-conversation".to_string(),
                "4892557fffff09df36791e54c5".to_string()
            ),
        ]
    );
    for bad in ["nocolon", "x bad: 1", "x@y: 1", "x-key: {version}"] {
        let broken = values(&format!(
            "[providers.deepseek]\nlocal = false\nheaders = [{bad:?}]\n"
        ));
        assert!(provider(&broken, &held.knowledge(), "deepseek").is_err());
    }
}

/// 一家 `relay`，手写的头是 `entries`（TOML 的字面写法，逗号分开）。
fn relay(entries: &str) -> Result<Provider, NoModel> {
    let held = go_held(true);
    let written = values(&format!(
        "[providers.relay]\nbase_url = \"https://relay.invalid/v1\"\nheaders = [{entries}]\n"
    ));
    provider(&written, &held.knowledge(), "relay")
}

/// 施工 PH-1：值前后的空白都去掉（粘贴时常带着）。
#[test]
fn values_are_trimmed_at_both_ends() {
    let relay = relay(r#""x-a:   v  ", "x-b:w   ""#).expect("写法对");
    assert_eq!(
        relay
            .headers("ses-1", &lookup(&[]))
            .expect("没有引用")
            .plain,
        [
            ("x-a".to_string(), "v".to_string()),
            ("x-b".to_string(), "w".to_string())
        ]
    );
}

/// 施工 PH-1：HTTP 执行器、驱动自己写的几个头不许盖（不分大小写），读配置就报，报错带头名、不带值。
#[test]
fn transport_headers_cannot_be_written() {
    for name in [
        "Host",
        "content-length",
        "Transfer-Encoding",
        "CONNECTION",
        "Content-Type",
        "accept",
    ] {
        let NoModel(why) = relay(&format!("\"{name}: secret-value-123\"")).expect_err(name);
        assert!(why.contains(name), "{why}");
        assert!(!why.contains("secret-value-123"), "{why}");
    }
    assert!(
        relay(r#""Accept-Language: zh""#).is_ok(),
        "前缀一样的别的头照收"
    );
}

/// 施工 PH-1：一条放得下一个 JWT（几千个字符）。
#[test]
fn a_long_token_fits() {
    let jwt = format!("eyJ{}", "a".repeat(5000));
    let relay = relay(&format!("\"x-jwt: {jwt}\"")).expect("写法对");
    assert_eq!(
        relay
            .headers("ses-1", &lookup(&[]))
            .expect("没有引用")
            .plain,
        [("x-jwt".to_string(), jwt)]
    );
}

/// 施工 PH-1：令牌写成 `{secret:…}`、`{env:…}`，配置里只有占位；发的时候才照 `key` 的取法换成真值，取不到的报供应商、头名、
/// 占位，不带值。
#[test]
fn references_are_filled_only_when_sending() {
    let relay =
        relay(r#""Authorization: Bearer {secret:relay}", "x-trace: {env:TRACE}""#).expect("写法对");
    assert_eq!(
        relay.headers["Authorization"], "Bearer {secret:relay}",
        "这一家的样子里只有占位"
    );
    let found = lookup(&[
        (Reference::Secret("relay".to_string()), "tok-live-1"),
        (Reference::Env("TRACE".to_string()), "t-9"),
    ]);
    assert_eq!(
        relay.headers("ses-1", &found).expect("都取得到").plain,
        [
            ("Authorization".to_string(), "Bearer tok-live-1".to_string()),
            ("x-trace".to_string(), "t-9".to_string())
        ]
    );
    let half = lookup(&[(Reference::Env("TRACE".to_string()), "t-9")]);
    let unfilled = relay.headers("ses-1", &half).expect_err("密钥没设");
    assert_eq!(unfilled.reference, Reference::Secret("relay".to_string()));
    assert_eq!(unfilled.header, "Authorization");
    let NoModel(why) = NoModel::from(unfilled);
    assert_eq!(
        why,
        r#"provider "relay" header "Authorization" has no usable {secret:relay}"#
    );
}

/// 施工 PH-1：坏占位的报错不带值，值里的令牌不进 `NoModel`、`model.called`、日志。
#[test]
fn a_bad_placeholder_does_not_leak_the_token() {
    let NoModel(why) =
        relay(r#""Authorization: Bearer sk-live-0123456789 {version}""#).expect_err("坏占位");
    assert!(why.contains("Authorization"), "{why}");
    assert!(!why.contains("sk-live"), "{why}");
}

/// 施工 PH-3：用到 `{model}`、`{context_window}`、`{max_output}` 的头分开放，等真发的那一刻照这一次请求填；别的照旧现在就
/// 换好。它们引用的密钥也照样取。
#[test]
fn request_fields_wait_for_the_request() {
    let relay = relay(
        r#""x-trace: {env:TRACE}", "x-model: {model}", "x-budget: {context_window}/{max_output} {secret:relay}""#,
    )
    .expect("写法对");
    let found = lookup(&[
        (Reference::Secret("relay".to_string()), "tok-1"),
        (Reference::Env("TRACE".to_string()), "t-9"),
    ]);
    let headers = relay.headers("ses-1", &found).expect("都取得到");
    assert_eq!(headers.plain, [("x-trace".to_string(), "t-9".to_string())]);
    let sent = crate::headers::Sent {
        model: "m1",
        context_window: Some(64_000),
        max_output: None,
    };
    let waiting: Vec<(&str, Option<String>)> = headers
        .waiting
        .iter()
        .map(|(name, value)| (name.as_str(), value.finish(Some(&sent))))
        .collect();
    assert_eq!(
        waiting,
        [("x-budget", None), ("x-model", Some("m1".to_string()))],
        "照名字排，最大输出不知道的那条不发"
    );
    assert!(
        !format!("{headers:?}").contains("tok-1"),
        "打印不带值：{headers:?}"
    );
    let half = lookup(&[(Reference::Env("TRACE".to_string()), "t-9")]);
    let unfilled = relay.headers("ses-1", &half).expect_err("密钥没设");
    assert_eq!(unfilled.header, "x-budget");
}
