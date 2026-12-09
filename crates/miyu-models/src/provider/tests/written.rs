//! 手写的另配的头（`providers.<id>.headers`）：并进档案那一份、同名不分大小写盖掉、坏格式当场报出来。

use super::*;

/// 手写的另配的头盖过档案的、不分大小写，值照会话编号换：写了什么发什么，名字里的空白不算，格式不对的当场报出来。
#[test]
fn written_headers_ride_on_top_of_the_profile() {
    let held = go_held(true);
    let written = values(
        "[providers.opencode-go]\nlocal = false\nheaders = [\"X-OpenCode-Session: mine\", \"x-bili-plugin: miyu\", \"x-bili-plugin-conversation: {session_digest}\"]\n",
    );
    let go = provider(&written, &held.knowledge(), "opencode-go").expect("目录推得出");
    assert_eq!(
        go.headers("ses-1"),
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
