//! 出厂组件的受管覆盖升级（施工 IR-7，补 IR-2 没走通的那一段，设计 `74-组件独立发版.md` 第四节）：真核心从
//! `package.upgrade` 一路装到数据根。出厂那一层多放一个测试自己的包，官方源里有严格更新的一版：升成受管覆盖副本、
//! `package.list` 照新的；开关、批过的能力留着；`package.reset` 回到出厂版，再 reset 一次被拒；出厂版追上来自动回退；
//! 人自己从文件夹、包文件装同编号的照旧 `package_exists`。

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use miyu_http::testkit::Server;

use crate::support::source::{
    bytes, call_collecting, core_with_resources, file_entry, keys, serving, signed_entries,
};
use crate::support::*;

/// 出厂那一版。
const SHIPPED: &str = "2026.12.3";
/// 官方源里那一版。
const NEWER: &str = "2026.12.4";

/// 清单：`id` 的 `version`，`extra` 接在 `[package]` 后面。
fn manifest(id: &str, version: &str, extra: &str) -> String {
    format!("[package]\nversion = \"{version}\"\nname = {{ en = \"{id}\" }}\n{extra}")
}

/// 出厂那一层（源码树的拷一份，[`shipped::resources`]）多放一个 `id`，清单是 `text`。
fn resources_with(home: &Home, id: &str, text: &str) -> PathBuf {
    let resources = shipped::resources(home);
    let folder = resources.join("packages").join(id);
    std::fs::create_dir_all(&folder).expect("建得了");
    std::fs::write(folder.join("package.toml"), text).expect("写得进");
    resources
}

/// 打一个包文件：清单 `text`，`bin/` 下放这几个空文件；交回文件名、字节。
fn pack(home: &Home, id: &str, version: &str, text: &str, bins: &[&str]) -> (String, Vec<u8>) {
    let folder = home
        .work
        .join("src")
        .join(format!("{id}-{version}"))
        .join(id);
    std::fs::create_dir_all(folder.join("bin")).expect("建得了");
    std::fs::write(folder.join("package.toml"), text).expect("写得进");
    for bin in bins {
        std::fs::write(folder.join("bin").join(bin), "").expect("写得进");
    }
    let name = miyu_source::archive::file_name(id, version, None);
    let out = home.work.join("out").join(&name);
    std::fs::create_dir_all(out.parent().expect("有上一层")).expect("建得了");
    miyu_source::archive::pack(&folder, id, &out).expect("打得成");
    (name, std::fs::read(&out).expect("在"))
}

/// 官方源里只有 `id` 的那一份包文件：起一个假服务器，先后回索引、签名、包文件；交回服务器（留着）和连上的核心。
async fn upgradable(
    home: &Home,
    resources: &Path,
    file: &(String, Vec<u8>),
    id: &str,
) -> (Server, Client) {
    let (secret, trusted) = keys();
    let index = signed_entries(
        "2026-12-18T03:00:00Z",
        &[file_entry(id, NEWER, &[], file)],
        &secret,
    );
    let mut replies = serving(&index);
    replies.push(bytes(&file.1));
    let server = Server::start(replies).await;
    let mirror = format!("{}/m", server.base_url);
    let core = core_with_resources(
        home,
        resources,
        "https://unreachable.invalid/",
        &[&mirror],
        trusted,
    );
    let mut client = Client::connect(core);
    client.hello().await;
    (server, client)
}

/// 照 `package.upgrade` 升全部，交回回应。
async fn upgrade(client: &mut Client) -> Value {
    call_collecting(client, "package.upgrade", json!({}))
        .await
        .0
}

/// `package.list` 里的 `id`。
async fn listed(client: &mut Client, id: &str) -> Value {
    let listed = client.call("l", "package.list", json!({})).await;
    listed["result"]["packages"]
        .as_array()
        .and_then(|all| all.iter().find(|one| one["package"] == id).cloned())
        .unwrap_or_else(|| panic!("有 {id}：{listed}"))
}

/// 本地库记的 `id`。
fn desc(home: &Home, id: &str) -> Option<miyu_store::packages::local::Desc> {
    miyu_store::packages::local::desc(&home.root.local_packages(), id)
}

#[tokio::test]
async fn a_shipped_package_is_upgraded_into_a_managed_overlay() {
    let home = Home::new();
    let resources = resources_with(&home, "panel", &manifest("panel", SHIPPED, ""));
    let file = pack(&home, "panel", NEWER, &manifest("panel", NEWER, ""), &[]);
    let (_server, mut client) = upgradable(&home, &resources, &file, "panel").await;
    // 升级以前关掉它：开关照编号记，升了照旧关着。
    let off = client
        .call("d", "package.disable", json!({"package": "panel"}))
        .await;
    assert_eq!(off["result"]["enabled"], false, "{off}");
    let survey = client.call("u", "package.upgrades", json!({})).await;
    assert_eq!(
        survey["result"]["upgrades"],
        json!([{"package": "panel", "from": SHIPPED, "to": NEWER}]),
        "{survey}"
    );
    let upgraded = upgrade(&mut client).await;
    assert_eq!(
        upgraded["result"]["upgraded"],
        json!([{"package": "panel", "from": SHIPPED, "to": NEWER}]),
        "{upgraded}"
    );
    let item = listed(&mut client, "panel").await;
    assert_eq!(
        (
            &item["version"],
            &item["layer"],
            &item["from"],
            &item["source"]
        ),
        (
            &json!(NEWER),
            &json!("home"),
            &json!("official"),
            &json!("official")
        ),
        "{item}"
    );
    assert_eq!(item["enabled"], false, "开关留着：{item}");
    assert!(item.get("overlay_fallback").is_none(), "{item}");
    let desc = desc(&home, "panel").expect("本地库记着");
    assert!(desc.managed_overlay, "{desc:?}");
    assert_eq!(desc.version.as_deref(), Some(NEWER));
    // 重启以后照样是它（照本地库记的受管覆盖重新选一遍）。
    drop(client);
    let core = core_with_resources(
        &home,
        &resources,
        "https://unreachable.invalid/",
        &[],
        keys().1,
    );
    let mut again = Client::connect(core);
    again.hello().await;
    assert_eq!(listed(&mut again, "panel").await["version"], NEWER);
}

#[tokio::test]
async fn resetting_the_overlay_brings_the_shipped_version_back() {
    let home = Home::new();
    let resources = resources_with(&home, "panel", &manifest("panel", SHIPPED, ""));
    let file = pack(&home, "panel", NEWER, &manifest("panel", NEWER, ""), &[]);
    let (_server, mut client) = upgradable(&home, &resources, &file, "panel").await;
    let upgraded = upgrade(&mut client).await;
    assert_eq!(upgraded["result"]["upgraded"][0]["to"], NEWER, "{upgraded}");
    let reset = client
        .call("r", "package.reset", json!({"package": "panel"}))
        .await;
    assert_eq!(
        (&reset["result"]["version"], &reset["result"]["layer"]),
        (&json!(SHIPPED), &json!("shipped")),
        "{reset}"
    );
    let item = listed(&mut client, "panel").await;
    assert_eq!(
        (&item["version"], &item["from"]),
        (&json!(SHIPPED), &json!("shipped"))
    );
    assert!(!home.root.packages().join("panel").exists(), "覆盖副本删了");
    assert!(desc(&home, "panel").is_none(), "本地库那一份删了");
    let again = client
        .call("r2", "package.reset", json!({"package": "panel"}))
        .await;
    assert_eq!(reason(&again), Some("not_managed_overlay"), "{again}");
}

#[tokio::test]
async fn installing_a_shipped_id_by_hand_is_still_refused() {
    let home = Home::new();
    let resources = resources_with(&home, "panel", &manifest("panel", SHIPPED, ""));
    let file = pack(&home, "panel", NEWER, &manifest("panel", NEWER, ""), &[]);
    let (_server, mut client) = upgradable(&home, &resources, &file, "panel").await;
    let folder = home
        .work
        .join("src")
        .join(format!("panel-{NEWER}"))
        .join("panel");
    let packed = home.work.join("out").join(&file.0);
    // 升级以前、升成覆盖副本以后，人自己装同编号的都照旧拒。
    for round in ["before", "after"] {
        for path in [&folder, &packed] {
            let reply = client
                .call("i", "package.install", json!({"path": path}))
                .await;
            assert_eq!(reason(&reply), Some("package_exists"), "{round} {reply}");
        }
        if round == "before" {
            let upgraded = upgrade(&mut client).await;
            assert_eq!(upgraded["result"]["upgraded"][0]["to"], NEWER, "{upgraded}");
        }
    }
    let item = listed(&mut client, "panel").await;
    assert_eq!(item["version"], NEWER, "拒了的什么都没动：{item}");
    assert!(desc(&home, "panel").is_some_and(|desc| desc.managed_overlay));
}

#[tokio::test]
async fn the_shipped_version_catching_up_takes_over_again() {
    let home = Home::new();
    let resources = resources_with(&home, "panel", &manifest("panel", SHIPPED, ""));
    let file = pack(&home, "panel", NEWER, &manifest("panel", NEWER, ""), &[]);
    let (_server, mut client) = upgradable(&home, &resources, &file, "panel").await;
    let upgraded = upgrade(&mut client).await;
    assert_eq!(upgraded["result"]["upgraded"][0]["to"], NEWER, "{upgraded}");
    // Miyu 升级、出厂的那一份追过了覆盖副本：重启以后出厂的生效，说明为什么。
    drop(client);
    let newest = "2026.12.5";
    let shipped = resources
        .join("packages")
        .join("panel")
        .join("package.toml");
    std::fs::write(&shipped, manifest("panel", newest, "")).expect("写得进");
    let core = core_with_resources(
        &home,
        &resources,
        "https://unreachable.invalid/",
        &[],
        keys().1,
    );
    let mut client = Client::connect(core);
    client.hello().await;
    let item = listed(&mut client, "panel").await;
    assert_eq!(
        (&item["version"], &item["layer"], &item["overlay_fallback"]),
        (
            &json!(newest),
            &json!("shipped"),
            &json!("not_newer_than_shipped")
        ),
        "{item}"
    );
    // 退让了的覆盖副本照旧能 reset 掉。
    let reset = client
        .call("r", "package.reset", json!({"package": "panel"}))
        .await;
    assert_eq!(reset["result"]["version"], newest, "{reset}");
    assert!(!home.root.packages().join("panel").exists());
}

/// 出厂的扩展 `relay`：手动开，程序 `relay-run`，也要人批的能力（`login.page`）。
const RELAY: &str = "protocol = [1, 1]\n\n[command]\nname = \"relay\"\nprogram = \"relay-run\"\nabout = { en = \"Relay\" }\n\n[process]\nstart = \"manual\"\ncapabilities = [\"events.read\", \"login.page\"]\n";

#[tokio::test]
async fn an_incomplete_overlay_gives_way_at_once() {
    let home = Home::new();
    let resources = resources_with(&home, "relay", &manifest("relay", SHIPPED, RELAY));
    // 新版的包里没带它声明的程序：装上了也不用它，当场退回出厂版，不等重启。
    let file = pack(&home, "relay", NEWER, &manifest("relay", NEWER, RELAY), &[]);
    let (_server, mut client) = upgradable(&home, &resources, &file, "relay").await;
    let upgraded = upgrade(&mut client).await;
    assert_eq!(upgraded["result"]["upgraded"][0]["to"], NEWER, "{upgraded}");
    let item = listed(&mut client, "relay").await;
    assert_eq!(
        (&item["version"], &item["layer"], &item["overlay_fallback"]),
        (
            &json!(SHIPPED),
            &json!("shipped"),
            &json!("incomplete_unit")
        ),
        "{item}"
    );
}

#[tokio::test]
async fn approvals_of_a_shipped_extension_survive_its_upgrade() {
    let home = Home::new();
    // 出厂的扩展也要人批的能力批过了：升成覆盖副本，批准照旧，不再问一遍。
    let process = RELAY;
    let resources = resources_with(&home, "relay", &manifest("relay", SHIPPED, process));
    let file = pack(
        &home,
        "relay",
        NEWER,
        &manifest("relay", NEWER, process),
        &["relay-run", "relay-run.exe"],
    );
    home.write(
        "etc/extensions.json",
        &json!({"version": 1, "on": {}, "approved": {"relay": ["login.page"]}}).to_string(),
    );
    let (_server, mut client) = upgradable(&home, &resources, &file, "relay").await;
    let upgraded = upgrade(&mut client).await;
    assert_eq!(upgraded["result"]["upgraded"][0]["to"], NEWER, "{upgraded}");
    let item = listed(&mut client, "relay").await;
    assert_eq!(
        (&item["version"], &item["layer"]),
        (&json!(NEWER), &json!("home")),
        "{item}"
    );
    let switches: Value =
        serde_json::from_str(&std::fs::read_to_string(home.root.extensions_file()).expect("在"))
            .expect("读得成");
    assert_eq!(
        switches["approved"]["relay"],
        json!(["login.page"]),
        "{switches}"
    );
}
