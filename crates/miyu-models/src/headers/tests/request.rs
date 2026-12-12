//! 施工 PH-3：头模板里照这一次请求填的 `{model}`、`{context_window}`、`{max_output}`。

use super::*;
use crate::test_support::lookup;

/// 一次请求：模型 `relay-m1`，窗口 200000，最大输出 8192。
fn sent() -> Sent<'static> {
    Sent {
        model: "relay-m1",
        context_window: Some(200_000),
        max_output: Some(8192),
    }
}

/// 换好种子、密钥，再照 `sent` 填。
fn sent_with(
    template: &str,
    sent: Option<&Sent<'_>>,
    secret: &dyn Fn(&Reference) -> Option<Secret>,
) -> Result<Option<String>, Reference> {
    fill(template, "ses-1", secret).map(|filled| filled.finish(sent))
}

#[test]
fn each_field_is_filled_from_the_request() {
    let none = lookup(&[]);
    let sent = sent();
    assert_eq!(
        sent_with("{model}", Some(&sent), &none),
        Ok(Some("relay-m1".to_string()))
    );
    assert_eq!(
        sent_with("{context_window}", Some(&sent), &none),
        Ok(Some("200000".to_string()))
    );
    assert_eq!(
        sent_with("{max_output}", Some(&sent), &none),
        Ok(Some("8192".to_string()))
    );
    assert_eq!(
        sent_with(
            "m={model}; ctx={context_window}; out={max_output}; m={model}",
            Some(&sent),
            &none
        ),
        Ok(Some(
            "m=relay-m1; ctx=200000; out=8192; m=relay-m1".to_string()
        ))
    );
}

/// 用到的哪一格这一次没有值，整条不发；不是模型请求的（`None`）用到哪一格都不发。
#[test]
fn a_missing_value_drops_the_whole_header() {
    let none = lookup(&[]);
    let no_window = Sent {
        context_window: None,
        ..sent()
    };
    let no_output = Sent {
        max_output: None,
        ..sent()
    };
    assert_eq!(
        sent_with("ctx={context_window}", Some(&no_window), &none),
        Ok(None)
    );
    assert_eq!(
        sent_with("{model}/{max_output}", Some(&no_output), &none),
        Ok(None)
    );
    assert_eq!(
        sent_with("{model}/{max_output}", Some(&no_window), &none),
        Ok(Some("relay-m1/8192".to_string())),
        "没用到窗口的照发"
    );
    for template in ["{model}", "{context_window}", "{max_output}", "a {model} b"] {
        assert_eq!(sent_with(template, None, &none), Ok(None), "{template}");
    }
}

/// 和 `{session_digest}`、`{secret:…}` 混写：种子、密钥先换好，请求那几格真发时再填。
#[test]
fn mixed_with_the_digest_and_secrets() {
    let found = lookup(&[(Reference::Secret("relay".to_string()), "tok-1")]);
    let sent = sent();
    let filled = fill(
        "ses_{session_digest};{model};Bearer {secret:relay};{context_window}",
        "ses-1",
        &found,
    )
    .expect("密钥取得到");
    assert!(filled.waits());
    assert_eq!(
        filled.finish(Some(&sent)),
        Some("ses_4892557fffff09df36791e54c5;relay-m1;Bearer tok-1;200000".to_string())
    );
    assert_eq!(filled.finish(None), None);
    assert!(
        !format!("{filled:?}").contains("tok-1"),
        "打印不带密钥：{filled:?}"
    );
}

/// 用到请求那几格的头，引用的密钥照样要取得到：取不到的照旧交回引用，不看这一次发不发它。
#[test]
fn a_waiting_header_still_needs_its_secret() {
    assert_eq!(
        fill("{model} {secret:gone}", "ses-1", &lookup(&[])),
        Err(Reference::Secret("gone".to_string()))
    );
}

/// 新的三格读配置时认得，认不出的照旧报，报错列出能写的几种、不带值；它们不是引用。
#[test]
fn the_new_fields_pass_the_check_and_others_still_fail() {
    for good in [
        "{model}",
        "{context_window}",
        "{max_output}",
        "{model}@{session_digest}/{env:A}",
    ] {
        assert_eq!(check(good), Ok(()), "{good}");
    }
    assert!(references("{model} {context_window} {max_output}").is_empty());
    let token = "sk-live-0123456789abcdef";
    for bad in [
        format!("Bearer {token} {{models}}"),
        format!("Bearer {token} {{Model}}"),
        format!("Bearer {token} {{max_output"),
        format!("Bearer {token} {{model:x}}"),
    ] {
        let error = check(&bad).expect_err(&bad);
        assert!(!error.contains("sk-live"), "{error}");
        for known in ["{model}", "{context_window}", "{max_output}"] {
            assert!(
                error.contains(known) || error.contains("not paired"),
                "{error}"
            );
        }
    }
    let error = check("{models}").expect_err("认不出");
    for known in ["{model}", "{context_window}", "{max_output}"] {
        assert!(error.contains(known), "{error}");
    }
}

/// 没用到新格的模板：不等请求，不管有没有请求都和以前换出来的一个字节不差。
#[test]
fn templates_without_the_new_fields_are_unchanged() {
    let found = lookup(&[(Reference::Env("TRACE".to_string()), "t-9")]);
    let sent = sent();
    for (template, wanted) in [
        ("cli", "cli"),
        ("ses_{session_digest}", "ses_4892557fffff09df36791e54c5"),
        ("t_{env:TRACE}", "t_t-9"),
    ] {
        let filled = fill(template, "ses-1", &found).expect("取得到");
        assert!(!filled.waits(), "{template}");
        assert_eq!(filled.finish(None).as_deref(), Some(wanted));
        assert_eq!(filled.finish(Some(&sent)).as_deref(), Some(wanted));
    }
}
