//! 太长的输出整份存盘（施工 SO-1）：两处都写着在哪，`read`、`grep` 照那个路径读得到中间；没超过上限的、二进制的不留文件；写不了
//! 盘的照旧只留头尾、命令照成；到时被杀的存到那一刻；一齐跑的各存各的；叫停了的不留半份；脚本工具一样。

#![cfg(unix)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;

use miyu_kernel::block::Block;
use miyu_kernel::id::{CallId, Seq, SessionId};
use miyu_store::root::{MARKER, MARKER_TEXT};
use miyu_tool::{Call, CallIds, Done, Progress, Seen, Stop};

use crate::support::{Site, tool};

/// 中间那一行、末尾那一句里路径前面的几个字。
const GAP: &str = "characters omitted, output saved in ";

fn text(done: &Done) -> String {
    done.blocks
        .iter()
        .map(|block| match block {
            Block::Text(text) => text.text.clone(),
            other => panic!("只该有字：{other:?}"),
        })
        .collect()
}

/// 场地的数据根写上标记（施工 TMP-1：里面的目录才建得出来）。
fn rooted() -> Site {
    let site = Site::new();
    std::fs::create_dir_all(site.0.join("data")).expect("建得了");
    std::fs::write(site.0.join("data").join(MARKER), MARKER_TEXT).expect("写得进");
    site
}

/// 会话里第 `index` 次的调用。
fn call(site: &Site, args: serde_json::Value, index: u32) -> Call {
    Call {
        ids: Some(CallIds {
            session: SessionId::parse("01a12f08-e382-70dc-942b-5deddc48d4da").expect("合写法"),
            call: CallId::new(Seq::new(4).expect("合写法"), index).expect("合写法"),
            asked: None,
            preset: None,
        }),
        ..site.call_for("work", args, Seen::new(), Stop::default())
    }
}

async fn run(site: &Site, command: &str) -> Done {
    let args = json!({"command": command, "description": "Test"});
    tool("shell")
        .run(call(site, args, 1), Progress::new(|_| {}))
        .await
}

/// 结果里写的那个路径：中间一行、末尾一句说的是同一个。
fn path(printed: &str) -> PathBuf {
    let (_, rest) = printed
        .split_once(GAP)
        .unwrap_or_else(|| panic!("没写在哪"));
    let (path, _) = rest.split_once(" ...]\n").expect("中间那一行");
    let last = printed.lines().last().expect("有末尾那一句");
    assert!(last.contains(path), "{last}");
    PathBuf::from(path)
}

fn saved(site: &Site) -> usize {
    std::fs::read_dir(site.0.join("data/var/tmp")).map_or(0, Iterator::count)
}

#[tokio::test]
async fn a_long_output_is_saved_whole_and_the_file_tools_read_it() {
    let site = rooted();
    // 40 万行约 2.7 MB：边读边写的那一路。
    let printed = text(&run(&site, "seq 1 400000").await);
    let path = path(&printed);
    let whole: String = (1..=400_000).map(|n: u32| format!("{n}\n")).collect();
    assert!(
        std::fs::read_to_string(&path).expect("读得到") == whole,
        "一字不差"
    );
    assert!(
        printed.contains(&format!("start and end of {} characters", whole.len())),
        "{}",
        printed.lines().last().unwrap_or_default()
    );
    let file = path.to_string_lossy();
    let read = site
        .done(
            "read",
            json!({"file_path": file, "offset": 200_000, "limit": 2}),
        )
        .await;
    assert!(text(&read).contains("200001"), "{}", text(&read));
    let grep = site
        .done(
            "grep",
            json!({"pattern": "^234567$", "path": file, "output_mode": "content"}),
        )
        .await;
    assert!(text(&grep).contains("234567"), "{}", text(&grep));
}

#[tokio::test]
async fn an_output_that_fits_in_memory_is_saved_too() {
    let site = rooted();
    let printed = text(&run(&site, "seq 1 20000 | sed 's/$/\\r/'").await);
    let whole: String = (1..=20_000).map(|n: u32| format!("{n}\n")).collect();
    let kept = std::fs::read_to_string(path(&printed)).expect("读得到");
    assert!(kept == whole, "行尾换过，和给她看的一样");
}

#[tokio::test]
async fn short_and_binary_outputs_leave_no_file() {
    let site = rooted();
    run(&site, "seq 1 5000").await;
    let binary = text(&run(&site, "head -c 3000000 /dev/zero").await);
    assert!(binary.starts_with("Binary output"), "{binary}");
    // 开头是字、后面才是二进制：边写边存过，读完了判成二进制，收掉。
    let mixed = "head -c 20000 /dev/zero | tr '\\0' a; head -c 3000000 /dev/zero";
    let mixed = text(&run(&site, mixed).await);
    assert!(mixed.starts_with("Binary output"), "{}", &mixed[..80]);
    assert_eq!(saved(&site), 0);
}

/// 写不了盘（`var/` 是个文件）：命令照成，照旧只留头尾，不写路径。
#[tokio::test]
async fn a_disk_that_cannot_be_written_only_loses_the_middle() {
    let site = rooted();
    std::fs::write(site.0.join("data/var"), b"").expect("写得进");
    let done = run(&site, "seq 1 400000").await;
    assert!(!done.error);
    let printed = text(&done);
    assert!(printed.contains(" characters omitted ...]\n"));
    assert!(
        printed.ends_with(
            "The middle was dropped. Output redirected to a file can be read in full.)\n"
        )
    );
}

#[tokio::test]
async fn a_timed_out_command_keeps_what_it_had_printed() {
    let site = rooted();
    let args = json!({"command": "seq 1 400000; sleep 30", "description": "Test", "timeout": 1500});
    let done = tool("shell")
        .run(call(&site, args, 1), Progress::new(|_| {}))
        .await;
    assert!(done.error);
    let printed = text(&done);
    let (_, rest) = printed.split_once(GAP).expect("写了在哪");
    let (path, _) = rest.split_once(" ...]\n").expect("中间那一行");
    let kept = std::fs::read_to_string(path).expect("读得到");
    assert!(kept.ends_with("\n399999\n400000\n"));
}

#[tokio::test]
async fn outputs_side_by_side_do_not_mix() {
    let site = rooted();
    let one = |n: u32| {
        let args = json!({"command": format!("seq -f '{n}-%.0f' 1 200000"), "description": "Test"});
        // 两次一样的编号也不撞。
        let call = call(&site, args, n / 2 + 1);
        async move {
            (
                n,
                text(&tool("shell").run(call, Progress::new(|_| {})).await),
            )
        }
    };
    let done = tokio::join!(one(0), one(1), one(2), one(3));
    for (n, printed) in [done.0, done.1, done.2, done.3] {
        let kept = std::fs::read_to_string(path(&printed)).expect("读得到");
        assert_eq!(kept.lines().count(), 200_000);
        assert!(kept.lines().all(|line| line.starts_with(&format!("{n}-"))));
    }
    assert_eq!(saved(&site), 4);
}

/// 叫停了的（这次调用被丢掉）：没人看得到路径，不留半份。
#[tokio::test]
async fn a_dropped_call_leaves_no_half_file() {
    let site = rooted();
    let args = json!({"command": "seq 1 400000; sleep 30", "description": "Test"});
    let shell = tool("shell");
    let running = shell.run(call(&site, args, 1), Progress::new(|_| {}));
    let stopped = tokio::time::timeout(Duration::from_millis(1500), running).await;
    assert!(stopped.is_err());
    let begun = Instant::now();
    while saved(&site) > 0 && begun.elapsed() < Duration::from_secs(10) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(saved(&site), 0);
}

#[tokio::test]
async fn a_script_tool_saves_the_same_way() {
    use std::os::unix::fs::PermissionsExt;
    let site = rooted();
    let file = site.0.join("work/long");
    std::fs::write(
        &file,
        "#!/bin/sh\n# Description: Long.\necho 'miyu-progress: 1'\nseq 1 400000\n",
    )
    .expect("写得进");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).expect("改得了");
    let script: Arc<dyn miyu_tool::Tool> = site.script_tool("work/long");
    let done = script
        .run(call(&site, json!({}), 1), Progress::new(|_| {}))
        .await;
    let kept = std::fs::read_to_string(path(&text(&done))).expect("读得到");
    assert!(
        kept.starts_with("1\n2\n") && kept.ends_with("\n400000\n"),
        "进度行不进去"
    );
}
