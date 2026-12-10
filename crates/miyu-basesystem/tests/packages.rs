//! `packages`（`internal/blueprint/tools/packages.md`，施工 F-10 上）：列出一个一行，关着的、卸掉的、读不了的另说；看一个照原样交回
//! 核心那一份；看包文件夹装得上的交回看一眼的那一份，写错的说哪里不对、第几行，相对路径、两个都写的不问端口；没有端口说看不了。
//! 给人看的说法中文、英文都换得出字。

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

use miyu_kernel::block::{Block, Text};
use miyu_kernel::template::escape;
use miyu_kernel::tool::Access;
use miyu_tool::{Call, Done, Looking, PackageConflict, PackageRefusal, PackagesPort};

use crate::support::{Site, check, human, readable, said, tool};

/// 假的端口：列出、看一个、看文件夹各交回给的那一份；数着被问了几次。
struct Port {
    listed: Value,
    info: Result<Value, PackageRefusal>,
    inspected: Result<Value, PackageRefusal>,
    asked: AtomicUsize,
}

impl Port {
    fn new() -> Port {
        Port {
            listed: json!([]),
            info: Ok(json!({})),
            inspected: Ok(json!({})),
            asked: AtomicUsize::new(0),
        }
    }
}

impl PackagesPort for Port {
    fn list(&self) -> Looking<'_> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        let listed = self.listed.clone();
        Box::pin(async move { Ok(listed) })
    }

    fn info(&self, _package: String) -> Looking<'_> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        let info = self.info.clone();
        Box::pin(async move { info })
    }

    fn inspect(&self, _path: PathBuf) -> Looking<'_> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        let inspected = self.inspected.clone();
        Box::pin(async move { inspected })
    }

    fn install(&self, _path: PathBuf, _preset: Option<String>, _looked: Value) -> Looking<'_> {
        unreachable!("packages 不装")
    }

    fn enabling(&self, _package: String) -> Looking<'_> {
        unreachable!("packages 不打开")
    }

    fn enable(&self, _package: String) -> Looking<'_> {
        unreachable!("packages 不打开")
    }

    fn removing(&self, _package: String) -> Looking<'_> {
        unreachable!("packages 不卸")
    }

    fn remove(&self, _package: String) -> Looking<'_> {
        unreachable!("packages 不卸")
    }

    fn search(&self, query: String) -> Looking<'_> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        let found = json!([{"package": "memes", "version": "1.0", "query": query}]);
        Box::pin(async move { Ok(found) })
    }
}

fn refusal(reason: &str, problem: Option<&str>, line: Option<u64>) -> PackageRefusal {
    PackageRefusal {
        reason: reason.to_string(),
        problem: problem.map(str::to_string),
        line,
        conflicts: Vec::new(),
    }
}

fn text(done: &Done) -> &str {
    match done.blocks.as_slice() {
        [Block::Text(Text { text, .. })] => text,
        other => panic!("只有一段字：{other:?}"),
    }
}

async fn packages(port: &Arc<Port>, args: Value) -> Done {
    let port = Arc::clone(port) as Arc<dyn PackagesPort>;
    Site::new()
        .done_with_packages("packages", args, Some(port))
        .await
}

/// 一个绝对路径：Windows 上 `/x` 不算绝对的。
fn absolute(name: &str) -> String {
    std::env::temp_dir()
        .join(name)
        .to_string_lossy()
        .into_owned()
}

/// 参数是 `args` 的一次调用，别的都空着：只拿来问要碰的路径。
fn bare(args: Value) -> Call {
    Call {
        args: args.to_string(),
        cwd: String::new(),
        ..miyu_tool::testkit::call("{}")
    }
}

#[test]
fn it_only_reads_and_names_the_folder_it_looks_at() {
    let tool = tool("packages");
    assert_eq!(tool.spec().access, Access::Read);
    let targets = tool.targets(&bare(json!({"path": "/w/pane"})));
    assert_eq!(targets.len(), 1, "看文件夹的照读那个路径判");
    assert_eq!(targets[0].path, "/w/pane");
    assert!(!targets[0].write && !targets[0].itself);
    assert!(tool.targets(&bare(json!({}))).is_empty(), "列出不碰路径");
    assert!(tool.targets(&bare(json!({"package": "x"}))).is_empty());
}

#[tokio::test]
async fn the_list_is_one_line_each() {
    let mut checked = Vec::new();
    let port = Arc::new(Port {
        listed: json!([
            {"package": "basesystem", "kind": "builtin", "name": "Base system", "summary": "Files and commands"},
            {"package": "echo", "kind": "process", "name": "Echo", "summary": "Says it back", "enabled": false},
            {"package": "pane", "kind": "ui", "name": "Pane"},
            {"package": "net", "kind": "builtin", "name": "Net", "summary": "Web search", "removed": true},
            {"package": "bad", "layer": "home", "code": "bad_toml", "problem": "line 1 is not TOML"},
        ]),
        ..Port::new()
    });
    let done = packages(&port, json!({})).await;
    assert!(!done.error);
    assert_eq!(
        text(&done),
        "basesystem: Base system. Files and commands\n\
         echo: Echo. Says it back Turned off.\n\
         pane: Pane.\n\
         net: Net. Removed.\n\
         bad: cannot be read: line 1 is not TOML\n"
    );
    check(&mut checked, human(done), said("packages/listed"));
    readable(&checked, &["packages"]);
}

#[tokio::test]
async fn one_package_is_the_core_answer_as_it_is() {
    let mut checked = Vec::new();
    let info = json!({"package": "echo", "name": "Echo", "files": 3, "size": 120});
    let port = Arc::new(Port {
        info: Ok(info.clone()),
        ..Port::new()
    });
    let done = packages(&port, json!({"package": "echo"})).await;
    assert_eq!(text(&done), format!("{info}\n"));
    check(
        &mut checked,
        human(done),
        said("packages/shown").with("package", "echo"),
    );
    let port = Arc::new(Port {
        info: Err(refusal("unknown_package", None, None)),
        ..Port::new()
    });
    let done = packages(&port, json!({"package": "nope"})).await;
    assert!(done.error);
    assert_eq!(text(&done), "No package named nope.\n");
    check(&mut checked, human(done), said("packages/failed"));
    readable(&checked, &[]);
}

#[tokio::test]
async fn a_folder_is_checked_before_it_is_installed() {
    let mut checked = Vec::new();
    let path = absolute("pane");
    // 换进模板的字照模板的规矩转义：Windows 上路径里的反斜杠写成两个。
    let shown = escape(&path);
    let preview = json!({"package": "pane", "program": "ui", "files": 1, "size": 40});
    let port = Arc::new(Port {
        inspected: Ok(preview.clone()),
        ..Port::new()
    });
    let done = packages(&port, json!({"path": path})).await;
    assert_eq!(
        text(&done),
        format!("{shown} is a valid package. Installing it gives:\n{preview}\n")
    );
    check(
        &mut checked,
        human(done),
        said("packages/inspected").with("path", path.as_str()),
    );
    let port = Arc::new(Port {
        inspected: Err(refusal(
            "package_invalid",
            Some("Unknown key package.page"),
            Some(5),
        )),
        ..Port::new()
    });
    let done = packages(&port, json!({"path": path})).await;
    assert!(done.error);
    assert_eq!(
        text(&done),
        format!("{shown} is not a valid package, line 5: Unknown key package.page\n")
    );
    let port = Arc::new(Port {
        inspected: Err(refusal("path_unreadable", None, None)),
        ..Port::new()
    });
    let done = packages(&port, json!({"path": path})).await;
    assert_eq!(
        text(&done),
        format!("Cannot look at {shown}: path_unreadable.\n")
    );
    // 和装着的包撞了名：一处一行，她照它改自己的包（施工 F-8 六补修）。
    let port = Arc::new(Port {
        inspected: Err(PackageRefusal {
            conflicts: vec![
                PackageConflict {
                    kind: "skill".to_string(),
                    name: "pdf".to_string(),
                    package: "kit".to_string(),
                },
                PackageConflict {
                    kind: "tool".to_string(),
                    name: "read".to_string(),
                    package: "basesystem".to_string(),
                },
            ],
            ..refusal("package_conflict", None, None)
        }),
        ..Port::new()
    });
    let done = packages(&port, json!({"path": path})).await;
    assert!(done.error);
    assert_eq!(
        text(&done),
        format!(
            "{shown} cannot be installed: these names are already in use.\n- skill pdf (in kit)\n- tool read (in basesystem)\n"
        )
    );
    readable(&checked, &[]);
}

#[tokio::test]
async fn wrong_arguments_never_reach_the_core() {
    let port = Arc::new(Port::new());
    let relative = packages(&port, json!({"path": "pane"})).await;
    assert_eq!(text(&relative), "path must be absolute.\n");
    let both = packages(&port, json!({"package": "a", "path": absolute("a")})).await;
    assert_eq!(text(&both), "Give only one of package, path, search.\n");
    assert_eq!(port.asked.load(Ordering::Relaxed), 0);
    let none = Site::new()
        .done_with_packages("packages", json!({}), None)
        .await;
    assert!(none.error);
    assert_eq!(text(&none), "Packages cannot be looked at here.\n");
}

/// 在软件源里搜（施工 G-6）：交回核心那份搜到的 JSON；和 `package`、`path` 一起写的说只写一个、不问端口。
#[tokio::test]
async fn search_gives_the_core_answer_as_it_is() {
    let port = Arc::new(Port::new());
    let done = packages(&port, json!({"search": "meme"})).await;
    assert_eq!(
        text(&done),
        "[{\"package\":\"memes\",\"query\":\"meme\",\"version\":\"1.0\"}]\n"
    );
    assert_eq!(port.asked.load(Ordering::Relaxed), 1);
    let both = packages(&port, json!({"search": "meme", "package": "memes"})).await;
    assert_eq!(text(&both), "Give only one of package, path, search.\n");
    assert_eq!(port.asked.load(Ordering::Relaxed), 1, "不问端口");
}

/// 审计 #036 第 4 条（施工 AU-P1）：参数写错了的（不是对象、该是字的写成了数）说「参数不对」，不当成什么都没写、把整张表列给她。
/// 端口一次都不问。
#[tokio::test]
async fn bad_arguments_are_said_not_listed() {
    let port = Arc::new(Port::new());
    for args in [json!({"package": 3}), json!([1]), json!({"search": ["a"]})] {
        let done = packages(&port, args.clone()).await;
        assert!(done.error, "{args}");
        assert!(
            text(&done).starts_with("Bad arguments: "),
            "{args}：{}",
            text(&done)
        );
        assert_eq!(
            done.human.as_ref().map(|said| said.key.as_str()),
            Some("software/basesystem/common/bad-args")
        );
    }
    assert_eq!(port.asked.load(Ordering::Relaxed), 0, "端口一次都没问");
}
