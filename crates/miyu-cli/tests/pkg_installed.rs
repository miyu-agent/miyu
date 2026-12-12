//! `miyu pkg install <编号>` 装出厂那一层装着、没卸过的包（施工 PK-13）：不再报「软件包不存在」，在标准输出上说它已随 Miyu
//! 安装，退出码 0，什么都不动；卸掉以后再装照旧装回来。系统加装那一层的说法在 `src/pkg/install/tests.rs`。

use std::sync::Arc;

use crate::pkg_source::pkg_speaking;
use crate::support::{Home, Tape};
use miyu_cli::language::Language;
use miyu_session::testkit::Script;

/// 跑 `miyu pkg <words>`，交回退出码、标准输出、标准错误。
async fn run(home: &Home, words: &[&str], language: Language) -> (u8, String, String) {
    let (code, tape): (u8, Tape) = pkg_speaking(home, words, b"", language).await;
    (code, tape.text(|err| !err), tape.text(|err| err))
}

#[tokio::test]
async fn installing_a_shipped_package_that_is_there_says_so() {
    let home = Home::new(Arc::new(Script::new([])));
    let resolving = "正在解析依赖…\n正在检查冲突…\n";
    // `-S <编号>` 照 pacman 指明从软件源装（`source`），不归这里管。
    for words in [
        &["install", "base-roleplay"][..],
        &["install", "base-roleplay", "--yes"],
    ] {
        let said = run(&home, words, Language::Chinese).await;
        assert_eq!(
            said,
            (
                0,
                "'base-roleplay' 已随 Miyu 安装\n".to_string(),
                resolving.to_string()
            ),
            "{words:?}"
        );
    }
    assert!(
        !home.root.removed_markers().join("base-roleplay").exists(),
        "什么都不动"
    );
    let (code, out, _) = run(&home, &["install", "base-roleplay"], Language::English).await;
    assert_eq!(
        (code, out.as_str()),
        (0, "'base-roleplay' is already installed with Miyu\n")
    );

    // 卸掉以后再装：照旧装回来。
    let (code, _, err) = run(
        &home,
        &["remove", "base-roleplay", "--yes"],
        Language::Chinese,
    )
    .await;
    assert_eq!(code, 0, "{err}");
    assert!(home.root.removed_markers().join("base-roleplay").exists());
    let (code, out, err) = run(
        &home,
        &["install", "base-roleplay", "--yes"],
        Language::Chinese,
    )
    .await;
    assert_eq!(code, 0, "{err}");
    assert!(!out.contains("已随 Miyu 安装"), "{out}");
    assert!(
        !home.root.removed_markers().join("base-roleplay").exists(),
        "装回来了：{out}"
    );
}
