//! 用量 = 锚 + 锚以后新加的估算：锚盖住哪些、报的实测优先于本地估算、没有能用的锚就整份估。

use super::*;

#[test]
fn the_usage_is_the_anchor_plus_what_came_after_its_reply() {
    // 锚那次请求一条消息，回复是第 1 条；之后多了一条 4 字节、一条 8 字节的。
    let now = request(
        "sys",
        vec![
            user("hello"),
            assistant("hi"),
            user("abcd"),
            user("abcdefgh"),
        ],
    );
    assert_eq!(
        usage(&now, Some(&anchored(1, 1000)), &FLAT, Scale::ONE),
        1000 + 1 + 2
    );
    // 锚之后什么都没有。
    let now = request("sys", vec![user("hello"), assistant("hi")]);
    assert_eq!(
        usage(&now, Some(&anchored(1, 1000)), &FLAT, Scale::ONE),
        1000
    );
}

#[test]
fn the_reported_usage_wins_over_a_larger_local_estimate() {
    // 锚盖住的：system 400 字节本地估 100，两条各 1，一共 102，但实测只报了 50——照实测算。
    // 走压缩代理（billion-context）时本地估的是压缩前的历史，取大会把用量抬到十倍以上。
    let system = "x".repeat(400);
    let now = request(&system, vec![user("a"), assistant("b"), user("abcd")]);
    assert_eq!(
        usage(&now, Some(&anchored(1, 50)), &FLAT, Scale::ONE),
        50 + 1
    );
}

#[test]
fn the_whole_request_is_estimated_without_an_anchor() {
    let now = request("sys", vec![user("hello"), assistant("hi"), user("abcd")]);
    // 3 字节的 system 算 1，5 字节算 2，2 字节算 1，4 字节算 1。
    let whole = 1 + 2 + 1 + 1;
    assert_eq!(usage(&now, None, &FLAT, Scale::ONE), whole);

    // 这一次的消息没比锚多：锚说有三条，回复该是第 3 条，可一共只有三条。
    assert_eq!(
        usage(&now, Some(&anchored(3, 1000)), &FLAT, Scale::ONE),
        whole
    );
}
