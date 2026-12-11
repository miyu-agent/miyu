//! 另配的头的模板（施工 8-14、8-14 补、PH-1、PH-3）：摘要怎么算、同一个种子同一个值；请求级字段照这一次的请求换；只认写下的
//! 几种占位。

use super::*;
use crate::test_support::lookup;
use miyu_config::secret::Reference;

/// 摘要是 26 位：前 12 位是时间照 opencode 的倒序编法，后 14 位是 SHA-256 的十六进制前 14 位。不是 UUIDv7 的种子照
/// 2026-01-01 编（对照 `python3 -c "import hashlib; print(format(~(1767225600000*4096) & (1<<48)-1, '012x') +
/// hashlib.sha256(b'ses-1').hexdigest()[:14])"`）。
#[test]
fn a_plain_seed_gets_the_fixed_time_and_its_hash() {
    assert_eq!(digest("ses-1"), "4892557fffff09df36791e54c5");
    assert_eq!(digest(PROBE_SEED), "4892557fffff3dae4165d21094");
    assert_eq!(digest("ses-1"), digest("ses-1"), "同一个种子同一个值");
    assert_ne!(digest("ses-1"), digest("ses-2"));
}

/// 会话编号是 UUIDv7 的，前 12 位照它记的毫秒数编：同一个会话重启以后还是这个值，Zen 认它是 opencode 的会话。
#[test]
fn a_uuid_v7_seed_gets_its_own_time() {
    let session = "01a134bc-a180-7274-a8cd-9f7767ba6044";
    assert_eq!(digest(session), "ecb435e7ffff57dc90b026e36b");
    assert_eq!(&digest(session)[..12], time_part(0x01a1_34bc_a180));
}

/// 长得像 UUID、版本不是 7 的，长度不对的、不是十六进制的，都照固定的时间；36 个字却几乎全是 `-` 的也不越界。
#[test]
fn other_shapes_get_the_fixed_time() {
    let fixed = time_part(FIXED_MS);
    for seed in [
        "01a134bc-a180-4274-a8cd-9f7767ba6044",
        "01a134bc-a180-7274-a8cd-9f7767ba604",
        "01a134bca1807274a8cd9f7767ba6044",
        "0za134bc-a180-7274-a8cd-9f7767ba6044",
        "------------------------------------",
        "compact",
    ] {
        assert_eq!(&digest(seed)[..12], fixed, "{seed}");
    }
}

/// 照 opencode 的 `Identifier.descending`：`~(ms × 4096)` 的低 48 位，补够 12 位。
#[test]
fn the_time_part_is_opencode_descending_id() {
    assert_eq!(time_part(1_767_225_600_000), "4892557fffff");
    assert_eq!(time_part(0), "ffffffffffff");
    assert_eq!(time_part(1), "ffffffffefff");
    assert_eq!(
        time_part(0x000F_FFFF_FFFF),
        "000000000fff",
        "高位截掉、不够 12 位的补 0"
    );
}

#[test]
fn filling_replaces_every_digest_and_leaves_plain_values_alone() {
    let none = lookup(&[]);
    assert_eq!(
        fill("ses_{session_digest}", &Context::of_seed("ses-1"), &none),
        Ok("ses_4892557fffff09df36791e54c5".to_string())
    );
    assert_eq!(
        fill(
            "{session_digest}/{session_digest}",
            &Context::of_seed("ses-1"),
            &none
        ),
        Ok("4892557fffff09df36791e54c5/4892557fffff09df36791e54c5".to_string())
    );
    assert_eq!(
        fill("cli", &Context::of_seed("ses-1"), &none),
        Ok("cli".to_string())
    );
}

#[test]
fn only_the_written_placeholders_go_in_braces() {
    assert_eq!(check("ses_{session_digest}"), Ok(()));
    assert_eq!(check("{model}/{context_window}/{max_output}"), Ok(()));
    assert_eq!(check("cli"), Ok(()));
    for bad in [
        "msg_{call_digest}",
        "{version}",
        "ses_{session_digest",
        "ses_session_digest}",
        "{}",
    ] {
        let error = check(bad).expect_err(bad);
        assert!(error.contains("{session_digest}"), "{error}");
        assert!(error.contains("{model}"), "{error}");
    }
}

/// 施工 PH-3：`{model}`、`{context_window}`、`{max_output}` 照这一次发给的模型换；资料里没有的换成空的。
#[test]
fn request_fields_are_filled_from_the_context() {
    let none = lookup(&[]);
    let context = Context {
        seed: "ses-1",
        model: "vendor/model-x",
        window: Some(262_144),
        max_output: Some(32_768),
    };
    assert_eq!(
        fill("{model}/{context_window}/{max_output}", &context, &none),
        Ok("vendor/model-x/262144/32768".to_string())
    );
    let bare = Context::of_seed("ses-1");
    assert_eq!(
        fill("{model}/{context_window}/{max_output}", &bare, &none),
        Ok("//".to_string())
    );
    assert_eq!(
        fill("{session_digest}/{model}", &bare, &none),
        Ok("4892557fffff09df36791e54c5/".to_string())
    );
}

/// 施工 PH-1：密钥、环境变量照 `key` 的引用写进模板，`{secret:<名字>}` 的名字照密钥的写法，`{env:<变量>}` 照环境变量的。
#[test]
fn secrets_and_env_can_be_written_in_braces() {
    for good in [
        "Bearer {secret:relay-key}",
        "{env:RELAY_TOKEN}",
        "{secret:a}/{env:B}/{session_digest}",
    ] {
        assert_eq!(check(good), Ok(()), "{good}");
    }
    for bad in [
        "{secret:}",
        "{secret:Relay}",
        "{secret:relay key}",
        "{env:}",
        "{env:A=B}",
        "{password:x}",
        "{secret:{env:A}}",
    ] {
        assert!(check(bad).is_err(), "{bad}");
    }
}

/// 施工 PH-1：发之前才照引用取真值，和 `key` 走同一个取法；取不到的交回引用本身，不交半截的值。
#[test]
fn filling_takes_secrets_and_env_from_the_lookup() {
    let found = lookup(&[
        (Reference::Secret("relay".to_string()), "tok-1"),
        (Reference::Env("TRACE".to_string()), "t-9"),
    ]);
    assert_eq!(
        fill(
            "Bearer {secret:relay} {env:TRACE}",
            &Context::of_seed("ses-1"),
            &found
        ),
        Ok("Bearer tok-1 t-9".to_string())
    );
    assert_eq!(
        fill("Bearer {secret:other}", &Context::of_seed("ses-1"), &found),
        Err(Reference::Secret("other".to_string()))
    );
    assert_eq!(
        fill("{env:GONE}", &Context::of_seed("ses-1"), &found),
        Err(Reference::Env("GONE".to_string()))
    );
}

/// 施工 PH-1：值里可能就是令牌，报错只说第几个占位认不出、括号没配对，不带值的任何一段。
#[test]
fn errors_never_carry_the_value() {
    let token = "sk-live-0123456789abcdef";
    for bad in [
        format!("Bearer {token} {{version}}"),
        format!("Bearer {{{token}}}"),
        format!("Bearer {token}{{"),
        format!("Bearer {token}}}"),
        format!("{{secret:{token}X}}"),
    ] {
        let error = check(&bad).expect_err(&bad);
        assert!(!error.contains(token), "{error}");
        assert!(!error.contains("sk-live"), "{error}");
    }
    let error = check("a {session_digest} b {version}").expect_err("第二个认不出");
    assert!(error.contains('2'), "{error}");
}
