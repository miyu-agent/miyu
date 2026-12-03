//! `miyu pkg enable`、`miyu pkg disable`（施工 PK-12）：在进程里起的核心上一个一个启用、停用，印「已启用」「已停用」，开关的
//! 文件里记下；没装的说「未找到软件包」、后面的不做；启用时要的能力还没批的，列出来、问一句，答「是」、写 `--yes` 的带上
//! `approve` 再开、说批了哪些，标准输入关着的不批、照核心的回应报。

use std::sync::Arc;

use serde_json::Value;

use crate::pkg_source::pkg_speaking;
use crate::support::{Home, Tape};
use miyu_cli::language::Language;
use miyu_session::testkit::Script;

fn home() -> Home {
    Home::new(Arc::new(Script::new([])))
}

/// 开关的文件。
fn switches(home: &Home) -> Value {
    let text = std::fs::read_to_string(home.root.extensions_file()).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

/// 现在的目录下放一个包 `id`、从那里装上（`--yes`）：`head` 接在 `[package]` 那一节里，`tail` 接在清单最后。
async fn installed(home: &Home, id: &str, (head, tail): (&str, &str)) {
    let dir = home.outside().join(id);
    std::fs::create_dir_all(&dir).expect("建得了");
    let manifest = format!(
        "[package]\nname = {{ en = \"P\" }}\n{head}\n[command]\nname = \"{id}\"\nprogram = \"miyu-pk12-{id}\"\n\
         about = {{ en = \"P\" }}\n{tail}"
    );
    std::fs::write(dir.join("package.toml"), manifest).expect("写得进");
    let folder = format!("./{id}");
    let (code, tape) =
        pkg_speaking(home, &["install", &folder, "--yes"], b"", Language::Chinese).await;
    assert_eq!(code, 0, "{}", tape.text(|err| err));
}

/// 跑 `miyu pkg <words>`，交回退出码、标准输出、标准错误。
async fn run(
    home: &Home,
    words: &[&str],
    input: &[u8],
    language: Language,
) -> (u8, String, String) {
    let (code, tape): (u8, Tape) = pkg_speaking(home, words, input, language).await;
    (code, tape.text(|err| !err), tape.text(|err| err))
}

#[tokio::test]
async fn disable_then_enable_switches_a_package_and_says_so() {
    let home = home();
    installed(&home, "tool", ("", "")).await;
    let said = run(&home, &["disable", "tool"], b"", Language::Chinese).await;
    assert_eq!(said, (0, "已停用 tool\n".to_string(), String::new()));
    assert_eq!(switches(&home)["on"]["tool"], false);
    let (_, listed, _) = run(&home, &["list"], b"", Language::Chinese).await;
    assert!(
        listed
            .lines()
            .any(|line| line.starts_with("tool ") && line.ends_with(" P（已关闭）")),
        "{listed}"
    );

    let said = run(&home, &["enable", "tool"], b"", Language::English).await;
    assert_eq!(said, (0, "enabled tool\n".to_string(), String::new()));
    assert_eq!(switches(&home)["on"]["tool"], true);

    let (code, out, err) = run(
        &home,
        &["disable", "tool", "--format", "json"],
        b"",
        Language::Chinese,
    )
    .await;
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let item: Value = serde_json::from_str(out.trim_end()).expect("一行 JSON");
    assert_eq!(
        item["package"], "tool",
        "回应同 `package.list` 的一项：{item}"
    );
}

#[tokio::test]
async fn several_go_one_by_one_and_an_unknown_one_stops_the_rest() {
    let home = home();
    installed(&home, "one", ("", "")).await;
    installed(&home, "two", ("", "")).await;
    let said = run(&home, &["disable", "one", "two"], b"", Language::Chinese).await;
    assert_eq!(
        said,
        (0, "已停用 one\n已停用 two\n".to_string(), String::new())
    );

    let said = run(
        &home,
        &["enable", "one", "nothing", "two"],
        b"",
        Language::Chinese,
    )
    .await;
    assert_eq!(
        said,
        (
            1,
            "已启用 one\n".to_string(),
            "miyu: 未找到软件包 'nothing'\n".to_string()
        )
    );
    assert_eq!(switches(&home)["on"]["two"], false, "没找到的后面的不做");
    let said = run(&home, &["disable", "nothing"], b"", Language::English).await;
    assert_eq!(
        said,
        (
            1,
            String::new(),
            "miyu: package 'nothing' not found\n".to_string()
        )
    );
}

/// 装一个要联网、提供工具的扩展 `kit`（程序是包 `bin/` 里一个空文件：在就行，拉起来跑不成不碍事），装好就开了、能力也批了；
/// 再停用、把批过的从开关的文件里抹掉，好让下一次启用要批。
async fn unapproved_extension(home: &Home) {
    let bin = home.outside().join("kit").join("bin");
    std::fs::create_dir_all(&bin).expect("建得了");
    let program = format!("miyu-pk12-kit{}", std::env::consts::EXE_SUFFIX);
    std::fs::write(bin.join(program), b"").expect("写得进");
    let process = "\n[process]\nstart = \"manual\"\ncapabilities = [\"network\", \"tools\"]\n";
    installed(home, "kit", ("protocol = [1, 1]\n", process)).await;
    let (code, _, err) = run(home, &["disable", "kit"], b"", Language::Chinese).await;
    assert_eq!(code, 0, "{err}");
    let off = serde_json::json!({"version": 1, "on": {"kit": false}});
    std::fs::write(home.root.extensions_file(), off.to_string()).expect("写得进");
}

#[tokio::test]
async fn enabling_asks_for_the_capabilities_it_still_needs() {
    let home = home();
    unapproved_extension(&home).await;
    let (code, out, err) = run(&home, &["enable", "kit"], b"", Language::Chinese).await;
    assert_eq!(
        out,
        "需要：提供工具：给 AI 添加可以调用的工具\n      联网：访问网络、开端口\n\n\
         启用 'kit' 并批准它需要的能力？[Y/n] \n"
    );
    assert_eq!(code, 1, "标准输入关着的不批：{err}");
    assert!(err.starts_with("miyu: "), "照核心的回应报：{err}");
    assert_eq!(switches(&home)["on"]["kit"], false);
    assert_eq!(switches(&home)["approved"], Value::Null);

    let (code, out, err) = run(&home, &["enable", "kit"], b"y\n", Language::Chinese).await;
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.ends_with("[Y/n] 已启用 kit\n已批准 kit 的能力：提供工具、联网\n"),
        "{out}"
    );
    assert_eq!(switches(&home)["on"]["kit"], true);
    assert_eq!(
        switches(&home)["approved"]["kit"],
        serde_json::json!(["network", "tools"])
    );
}

#[tokio::test]
async fn yes_approves_without_listing_or_asking() {
    let home = home();
    unapproved_extension(&home).await;
    let said = run(&home, &["enable", "kit", "--yes"], b"", Language::English).await;
    assert_eq!(
        said,
        (
            0,
            "enabled kit\napproved capabilities for kit: Provide tools, Network\n".to_string(),
            String::new()
        )
    );
    assert_eq!(
        switches(&home)["approved"]["kit"],
        serde_json::json!(["network", "tools"])
    );
}
