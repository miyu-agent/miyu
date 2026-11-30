//! 包带的网页部分（施工 WB-2，`internal/blueprint/packages.md`「网页部分」）：真核心走一遍。`[web] dir` 指包里的一个目录，
//! `package.list` 那一项多 `web: {"dir"}`、没带的没有；装之前看一眼多 `web: true`；`package.file` 照包目录给网页目录下的任何一份
//! 普通文件，出了网页目录的、链接指出去的不给，带吉祥物、后台页的包也一样；网页目录不在 `miyu check` 报 `web_missing`。

use std::path::PathBuf;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::support::extensions::{Program, core, install, quick};
use crate::support::*;
use miyu_session::testkit::Script;

/// 只带网页部分的包：认成 `bundle`。
const CLOCK: &str = "[package]\nname = { zh = \"时钟\", en = \"Clock\" }\n\n[web]\ndir = \"web\"\n";

/// 什么都不带的包。
const PLAIN: &str = "[package]\nname = { en = \"Plain\" }\n";

/// 带吉祥物、也带网页部分的包。
const PET: &str =
    "[package]\nname = { en = \"Pet\" }\n\n[mascot]\nmodel = \"m.json\"\n\n[web]\ndir = \"site\"\n";

async fn connected(home: &Home) -> Client {
    let mut client = Client::connect(home.core(&Script::new([])));
    client.hello().await;
    client
}

/// `package.list` 里编号是 `id` 的那一项。
async fn listed(client: &mut Client, id: &str) -> Value {
    let listed = client.call("l", "package.list", json!({})).await;
    listed["result"]["packages"]
        .as_array()
        .unwrap_or_else(|| panic!("{listed}"))
        .iter()
        .find(|item| item["package"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("列出来了：{listed}"))
}

/// 读一块：交回解出来的字节、`size`、`eof`；出错的交回整个回应。
async fn file(
    client: &mut Client,
    id: &str,
    path: &str,
    offset: u64,
) -> Result<(Vec<u8>, u64, bool), Value> {
    let reply = client
        .call(
            "f",
            "package.file",
            json!({"package": id, "path": path, "offset": offset}),
        )
        .await;
    let result = &reply["result"];
    let Some(data) = result["data"].as_str() else {
        return Err(reply);
    };
    Ok((
        STANDARD.decode(data).expect("是 base64"),
        result["size"].as_u64().expect("有 size"),
        result["eof"].as_bool().expect("有 eof"),
    ))
}

/// `miyu check` 报的网页部分那几条：代码和说法。
fn web_problems(reply: &Value) -> Vec<(String, String)> {
    reply["result"]["problems"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"))
        .iter()
        .filter(|problem| {
            problem["code"]
                .as_str()
                .is_some_and(|code| code.starts_with("web_") || code == "bad_web_dir")
        })
        .map(|problem| {
            (
                problem["code"].as_str().unwrap_or_default().to_string(),
                problem["message"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

#[tokio::test]
async fn the_web_part_is_listed_and_any_file_under_it_is_read() {
    let home = Home::new();
    home.write("opt/clock/package.toml", CLOCK);
    home.write("opt/clock/notes.txt", "outside web");
    home.write("opt/clock/web/manifest.json", "{\"inject\": {}}");
    home.write("opt/clock/web/index.js", "export default 1;");
    let font: Vec<u8> = (0..=255).collect();
    std::fs::create_dir_all(home.root.packages().join("clock/web/fonts")).expect("建得了");
    std::fs::write(home.root.packages().join("clock/web/fonts/a.woff2"), &font).expect("写得进");
    home.write("opt/clock/web/big.css", &"x".repeat(600 * 1024));
    home.write("opt/plain/package.toml", PLAIN);
    let mut client = connected(&home).await;

    let clock = listed(&mut client, "clock").await;
    assert_eq!(clock["kind"], "bundle");
    assert_eq!(clock["web"], json!({"dir": "web"}), "{clock}");
    let plain = listed(&mut client, "plain").await;
    assert!(plain.get("web").is_none(), "没带的不出这一格：{plain}");

    let (data, ..) = file(&mut client, "clock", "web/index.js", 0)
        .await
        .expect("给网页目录里的");
    assert_eq!(data, b"export default 1;");
    let (data, ..) = file(&mut client, "clock", "web/fonts/a.woff2", 0)
        .await
        .expect("什么类型都给");
    assert_eq!(data, font);
    // 分块照旧：一次最多 512 KiB。
    let (first, size, eof) = file(&mut client, "clock", "web/big.css", 0)
        .await
        .expect("第一块");
    assert_eq!((first.len(), size, eof), (512 * 1024, 600 * 1024, false));
    for path in [
        "notes.txt",
        "",
        "web",
        "web/missing.js",
        "web/../notes.txt",
        "package.toml",
        "webx/index.js",
    ] {
        let refused = file(&mut client, "clock", path, 0).await;
        assert!(refused.is_err(), "只给网页目录下的：{path:?} {refused:?}");
    }
    let reply = client.call("c", "check", json!({})).await;
    assert!(web_problems(&reply).is_empty(), "{reply}");
}

/// 带吉祥物的包：模型文件照给，网页目录下的也给（吉祥物那一支原来别的路径一律不给）。
#[tokio::test]
async fn a_mascot_package_still_serves_its_web_part() {
    let home = Home::new();
    home.write("opt/pet/package.toml", PET);
    home.write("opt/pet/m.json", "{}");
    home.write("opt/pet/site/index.js", "export default 3;");
    let mut client = connected(&home).await;
    assert_eq!(
        listed(&mut client, "pet").await["web"],
        json!({"dir": "site"})
    );
    let (data, ..) = file(&mut client, "pet", "m.json", 0).await.expect("模型");
    assert_eq!(data, b"{}");
    let (data, ..) = file(&mut client, "pet", "site/index.js", 0)
        .await
        .expect("网页部分");
    assert_eq!(data, b"export default 3;");
}

/// 带后台页的扩展：后台页照页目录写，网页部分照包目录写，两样都给。
#[tokio::test]
async fn an_extension_serves_its_page_and_its_web_part() {
    let home = Home::new();
    let program = Program::new();
    install(&home, "relay", &program.name(), "manual", &[]);
    let path = home.root.path().join("opt/relay/package.toml");
    let text = std::fs::read_to_string(&path).expect("装好了");
    let more = "\n[page]\ndir = \"page\"\n\n[web]\ndir = \"web\"\n";
    std::fs::write(&path, format!("{text}{more}")).expect("写得进");
    home.write("opt/relay/page/index.html", "<p>relay</p>");
    home.write("opt/relay/web/index.js", "export default 4;");
    let core = core(&home, quick());
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    assert_eq!(
        listed(&mut client, "relay").await["web"],
        json!({"dir": "web"})
    );
    let (data, ..) = file(&mut client, "relay", "", 0).await.expect("后台页");
    assert_eq!(data, b"<p>relay</p>");
    let (data, ..) = file(&mut client, "relay", "web/index.js", 0)
        .await
        .expect("网页部分");
    assert_eq!(data, b"export default 4;");
}

#[tokio::test]
async fn a_folder_with_a_web_part_previews_and_installs() {
    let home = Home::new();
    let folder: PathBuf = home.work.join("clock");
    std::fs::create_dir_all(folder.join("web")).expect("建得了");
    std::fs::write(folder.join("package.toml"), CLOCK).expect("写得进");
    std::fs::write(folder.join("web/index.js"), "export default 2;").expect("写得进");
    let mut client = connected(&home).await;
    let path = folder.to_string_lossy();
    let preview = client
        .call(
            "p",
            "package.install",
            json!({"path": path, "preview": true}),
        )
        .await;
    assert_eq!(
        preview["result"]["web"], true,
        "看一眼说带了网页部分：{preview}"
    );
    let installed = client
        .call("i", "package.install", json!({"path": path}))
        .await;
    assert!(installed.get("error").is_none(), "装得上：{installed}");
    let (data, ..) = file(&mut client, "clock", "web/index.js", 0)
        .await
        .expect("读得到");
    assert_eq!(data, b"export default 2;");
}

#[tokio::test]
async fn check_says_when_the_web_dir_is_missing() {
    let home = Home::new();
    home.write("opt/clock/package.toml", CLOCK);
    let mut client = connected(&home).await;
    let reply = client.call("c", "check", json!({})).await;
    assert_eq!(
        web_problems(&reply),
        [("web_missing".to_string(), "包目录里没有 web".to_string())],
        "{reply}"
    );
    // 是个文件不是目录的也算不在。
    home.write("opt/clock/web", "not a dir");
    let reply = client.call("c2", "check", json!({})).await;
    assert_eq!(web_problems(&reply).len(), 1, "{reply}");
}

/// 链接指出网页目录的不给：指出包目录的、指到包里网页目录外面的、网页目录本身指出包目录的（只在 Unix 上建得了链接不要权限）；
/// 网页目录本身指出包目录的 `miyu check` 也当它不在。
#[cfg(unix)]
#[tokio::test]
async fn links_out_of_the_web_dir_are_not_followed() {
    use std::os::unix::fs::symlink;
    let home = Home::new();
    home.write("opt/clock/package.toml", CLOCK);
    home.write("opt/clock/notes.txt", "inside the package, outside web");
    home.write("opt/clock/web/index.js", "1");
    home.write("opt/outside/secret.txt", "not yours");
    home.write("opt/away/package.toml", CLOCK);
    let root = home.root.packages();
    symlink(
        root.join("outside/secret.txt"),
        root.join("clock/web/leak.txt"),
    )
    .expect("建得了链接");
    symlink(root.join("clock/notes.txt"), root.join("clock/web/up.txt")).expect("建得了链接");
    symlink(
        root.join("clock/web/index.js"),
        root.join("clock/web/same.js"),
    )
    .expect("建得了链接");
    symlink(root.join("outside"), root.join("away/web")).expect("建得了链接");
    let mut client = connected(&home).await;
    for (id, path) in [
        ("clock", "web/leak.txt"),
        ("clock", "web/up.txt"),
        ("away", "web/secret.txt"),
    ] {
        let reply = file(&mut client, id, path, 0).await.expect_err("不给");
        assert_eq!(
            reply["error"]["data"]["reason"], "not_found",
            "{id} {path}：{reply}"
        );
    }
    let (data, ..) = file(&mut client, "clock", "web/same.js", 0)
        .await
        .expect("网页目录里指来指去的照给");
    assert_eq!(data, b"1");
    let reply = client.call("c", "check", json!({})).await;
    assert_eq!(
        web_problems(&reply),
        [("web_missing".to_string(), "包目录里没有 web".to_string())],
        "只有 away 的网页目录指出了包目录：{reply}"
    );
}
