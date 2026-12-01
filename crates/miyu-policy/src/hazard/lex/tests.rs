//! 拆命令（施工 5-17）：边界、引号、反斜杠、替换、注释。

use super::*;

/// 每条管道里每个简单命令的词。
fn words(text: &str) -> Vec<Vec<Vec<String>>> {
    parse(text)
        .pipelines
        .iter()
        .map(|pipeline| {
            pipeline
                .iter()
                .map(|simple| simple.words.iter().map(|word| word.text.clone()).collect())
                .collect()
        })
        .collect()
}

fn one(text: &str) -> Vec<String> {
    vec![text.to_string()]
}

#[test]
fn boundaries_split_pipelines_and_commands() {
    assert_eq!(words("a || b"), [[one("a")], [one("b")]]);
    assert_eq!(words("a && b"), [[one("a")], [one("b")]]);
    assert_eq!(words("a |& b"), [vec![one("a"), one("b")]]);
    assert_eq!(
        words("a | b; c"),
        vec![vec![one("a"), one("b")], vec![one("c")]]
    );
    // 词中间的花括号不是边界。
    assert_eq!(words("a{b}c"), [[one("a{b}c")]]);
    // 注释到行尾；词中间的 `#` 是字。
    assert_eq!(words("ls # rm -rf ~"), [[one("ls")]]);
    assert_eq!(words("a#b"), [[one("a#b")]]);
}

#[test]
fn quotes_and_backslashes_are_taken_off() {
    assert_eq!(words("a\\ b"), [[one("a b")]]);
    assert_eq!(words("a\\\nb"), [[one("ab")]]);
    assert_eq!(words("'a b'\"c d\""), [[one("a bc d")]]);
    let word = |text: &str| parse(text).pipelines[0][0].words[0].clone();
    assert!(word("$X").unresolved);
    assert!(word("\"$X\"").unresolved);
    assert!(!word("'$X'").unresolved);
    assert!(!word("plain").unresolved);
}

#[test]
fn substitutions_are_read_again_inside() {
    let parsed = parse("echo $(rm -rf ~)");
    assert_eq!(parsed.inner, ["rm -rf ~"]);
    assert!(parsed.pipelines[0][0].words[1].unresolved);
    assert_eq!(parse("echo $(a $(b) c)").inner, ["a $(b) c"]);
    assert_eq!(parse("echo $(echo ')')").inner, ["echo ')'"]);
    assert_eq!(parse("echo \"$(x)\" `y`").inner, ["x", "y"]);
    assert_eq!(parse("bash <(curl z)").inner, ["curl z"]);
}

#[test]
fn redirects_are_written_targets() {
    let parsed = parse("echo x > /dev/sda 2>&1 < in");
    let simple = &parsed.pipelines[0][0];
    let writes: Vec<&str> = simple
        .writes
        .iter()
        .map(|word| word.text.as_str())
        .collect();
    assert_eq!(writes, ["/dev/sda", "1"]);
    let words: Vec<&str> = simple.words.iter().map(|word| word.text.as_str()).collect();
    assert_eq!(words, ["echo", "x"], "文件描述符、读进来的都不是参数");
}

/// `$'…'` 里 `\'` 不收尾，`$( )` 里双引号中的 `\"` 不收尾（施工 AU-007，外部审计 #007）：原来引号在这里失步，后面那条命令
/// 整个进了前一个词。
#[test]
fn escaped_quotes_do_not_lose_track_of_the_line() {
    assert_eq!(
        words("echo $'\\'' 'b'; rm -rf /"),
        vec![
            // `\'` 解成一个撇号（施工 SEC-8 起 `$'…'` 的转义照 bash 解，原来记成说不清的 `$` 加那个字）。
            vec![vec!["echo".to_string(), "'".to_string(), "b".to_string()]],
            vec![vec!["rm".to_string(), "-rf".to_string(), "/".to_string()]],
        ]
    );
    let parsed = parse("echo \"$(printf \"%s\" \"a\\\"b\")\"; shutdown -h now");
    assert_eq!(parsed.inner, ["printf \"%s\" \"a\\\"b\""]);
    assert_eq!(parsed.pipelines.len(), 2);
    let inside = parse("x $(echo $'it\\'s )'); rm -rf ~");
    assert_eq!(inside.pipelines.len(), 2, "{:?}", inside.inner);
    assert_eq!(parse("echo `a \\` b`; rm x").pipelines.len(), 2);
}

/// `$'…'` 的转义照 bash 解成字（施工 SEC-8，`lex/ansi.rs`，照 LiteMiyu）：解得出的照字面、词不再说不清。解不开的也照字面判，
/// 不当说不清放过：bash 原样留着的（`\x`、`\u` 后面没有数字，`\q` 这类不认的，末尾的 `\c`）照原样，拼不成字的字节、码点换成
/// `�`，NUL（`\0`、`\u0000`、`\c@`）记一个 NUL、这一段里后面的丢掉（同 bash）。几种都照 2026-12-01 在 bash 5.3 上实测的。
#[test]
fn ansi_c_quotes_are_decoded() {
    let word = |text: &str| {
        let parsed = parse(text);
        let w = parsed.pipelines[0][0].words[1].clone();
        (w.text, w.unresolved)
    };
    for (text, expected) in [
        ("x $'\\x2f'", "/"),
        ("x $'\\057'", "/"),
        ("x $'\\57'", "/"),
        ("x $'\\1234'", "S4"),
        ("x $'\\u002F'", "/"),
        ("x $'\\u2f'", "/"),
        ("x $'\\U0000002f'", "/"),
        ("x $'a\\tb\\n'", "a\tb\n"),
        ("x $'\\x2fhome'", "/home"),
        ("x $'中\\x2f文'", "中/文"),
        ("x $'\\xe4\\xb8\\xad'", "中"),
        ("x $'\\u4e2d😀'", "中😀"),
        ("x $'\\cA'", "\x01"),
        ("x $'it\\'s'", "it's"),
        ("x $'plain'", "plain"),
        ("x $'\\q'", "\\q"),
        ("x $'\\x'", "\\x"),
        ("x $'\\u'", "\\u"),
        ("x $'a\\c'", "a\\c"),
        ("x $'\\xff'", "\u{fffd}"),
        ("x $'\\ud800'", "\u{fffd}"),
        ("x $'a\\0b'c", "a\0c"),
        ("x $'/\\0tmp'", "/\0"),
        ("x $'a\\u0000b'", "a\0"),
        ("x $'a\\c@b'", "a\0"),
    ] {
        assert_eq!(word(text), (expected.to_string(), false), "{text}");
    }
}
