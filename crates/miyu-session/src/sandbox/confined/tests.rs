//! 关起来的会话的规格（施工 AU-001、AU-002）：命令能改的 `.tmp` 不进名单，宽的工作目录退回默认工作区、宽的加进来的目录不给，
//! 数据根别处怎么都不落进只准读、能写的名单；只准读的名单里数据根本身在、凭据那几处藏着（施工 RD-1）。

use std::path::{Path, PathBuf};

use miyu_kernel::event::{Level, Permission};
use miyu_kernel::id::SessionId;
use miyu_store::root::DataRoot;

use crate::default_workspace::DefaultWorkspace;
use crate::sandbox::Sandbox;

/// 一个临时的家目录，数据根在 `<家>/.miyu`，数据根的 `workspace/` 建好。
struct Scratch {
    base: PathBuf,
    home: PathBuf,
    root: PathBuf,
}

impl Scratch {
    /// 数据根的 `workspace/`。
    fn workspace(&self) -> PathBuf {
        DataRoot::at(self.root.clone()).workspace()
    }
}

impl Scratch {
    fn new(name: &str) -> Scratch {
        let base =
            std::env::temp_dir().join(format!("miyu-confined-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&base));
        let home = base.join("home");
        let root = home.join(".miyu");
        std::fs::create_dir_all(DataRoot::at(root.clone()).workspace()).expect("建得了数据根");
        std::fs::create_dir_all(root.join("etc/private")).expect("建得了数据根");
        let base = std::fs::canonicalize(&base).expect("换得成真实位置");
        let home = base.join("home");
        let root = home.join(".miyu");
        Scratch { base, home, root }
    }

    /// 关起来的会话的沙盒，默认工作区是会话 `session` 的。
    fn sandbox(&self, session: &SessionId) -> Sandbox {
        Sandbox::new(
            PathBuf::from("miyu-sandbox"),
            Some(self.home.clone()),
            self.root.clone(),
            true,
        )
        .with_workplace(DefaultWorkspace::new(
            &DataRoot::at(self.root.clone()),
            session,
        ))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.base));
    }
}

fn full() -> Permission {
    Permission {
        level: Level::Full,
        read_only: false,
    }
}

fn session() -> SessionId {
    SessionId::parse("01a0d78c-ca52-7d19-8b64-0e3f5a7c2d91").expect("合编号的写法")
}

/// 名单里有没有一条（照真实的位置）落在数据根里、包住数据根、或者包住家目录。
fn reaches(paths: &[PathBuf], scratch: &Scratch) -> Option<PathBuf> {
    paths
        .iter()
        .find(|path| {
            let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            let workspace = scratch.workspace();
            (real.starts_with(&scratch.root) && !real.starts_with(&workspace))
                || scratch.root.starts_with(&real)
        })
        .cloned()
}

/// 只准读的名单去掉数据根本身那一条（施工 RD-1 起整个读得到，凭据照 `hidden` 藏），再照 [`reaches`] 查。
fn reaches_beyond_root(read: &[PathBuf], scratch: &Scratch) -> Option<PathBuf> {
    let rest: Vec<PathBuf> = read
        .iter()
        .filter(|path| **path != scratch.root)
        .cloned()
        .collect();
    reaches(&rest, scratch)
}

/// 外部身份的会话读得到数据根（施工 RD-1，2026-11-23 项目主人定）：只准读的名单里有数据根，凭据 `etc/private/`、运行时 `run/`
/// （本机令牌）藏着。修以前名单里没有数据根，别的包放在数据根里的图她读不到。
#[test]
fn the_data_root_is_readable_but_its_secrets_are_hidden() {
    let scratch = Scratch::new("secrets");
    let workspace = scratch.workspace().join("venue");
    std::fs::create_dir_all(&workspace).expect("建得了工作区");
    let sandboxed = scratch
        .sandbox(&session())
        .for_call((&full(), false), &workspace.to_string_lossy(), &[])
        .expect("写得成")
        .expect("进沙盒");
    let read = sandboxed.spec.read.clone().expect("写了只准读的名单");
    assert!(read.contains(&scratch.root), "{read:?}");
    assert_eq!(
        sandboxed.spec.hidden,
        vec![scratch.root.join("etc/private"), scratch.root.join("run")]
    );
    let media = scratch.root.join("var/lib/pkg/media/x.jpg");
    assert!(!sandboxed.spec.hides(&media), "包放在数据根里的图读得到");
    for secret in ["etc/private/secrets.toml", "run/token"] {
        assert!(sandboxed.spec.hides(&scratch.root.join(secret)), "{secret}");
    }
}

/// 修以前：命令把工作区里的 `.tmp` 删了换成指向数据根的链接，下一条命令的规格把 `.tmp` 原样放进只准读、能写的名单，助手顺着
/// 链接打开，数据根整个能读能写（审计 #001）。现在 `.tmp` 不单独进名单（它在工作区里，工作区已经在），链接换回真的目录。
#[cfg(unix)]
#[test]
fn a_tmp_link_planted_by_a_command_never_opens_the_data_root() {
    let scratch = Scratch::new("tmp-link");
    let workspace = scratch.workspace().join("venue");
    std::fs::create_dir_all(&workspace).expect("建得了工作区");
    std::os::unix::fs::symlink(&scratch.root, workspace.join(".tmp")).expect("建得了链接");
    let sandboxed = scratch
        .sandbox(&session())
        .for_call((&full(), false), &workspace.to_string_lossy(), &[])
        .expect("写得成")
        .expect("进沙盒");
    let read = sandboxed
        .spec
        .read
        .clone()
        .expect("关起来的写了只准读的名单");
    assert_eq!(
        reaches_beyond_root(&read, &scratch),
        None,
        "只准读的名单碰到了数据根"
    );
    assert_eq!(
        reaches(&sandboxed.spec.write, &scratch),
        None,
        "能写的名单碰到了数据根"
    );
    let tmp = std::fs::symlink_metadata(workspace.join(".tmp")).expect("在");
    assert!(
        tmp.is_dir() && !tmp.file_type().is_symlink(),
        "换回真的目录"
    );
    assert!(
        scratch.root.join("etc/private").is_dir(),
        "链接指到的一样没动"
    );
}

/// `.tmp` 是一个文件（命令写的）：换成目录，照样起得来。
#[test]
fn a_tmp_file_is_replaced_by_a_directory() {
    let scratch = Scratch::new("tmp-file");
    let workspace = scratch.workspace().join("venue");
    std::fs::create_dir_all(&workspace).expect("建得了工作区");
    std::fs::write(workspace.join(".tmp"), "x").expect("写得进");
    let sandboxed = scratch
        .sandbox(&session())
        .for_call((&full(), false), &workspace.to_string_lossy(), &[])
        .expect("写得成")
        .expect("进沙盒");
    assert!(workspace.join(".tmp").is_dir());
    let env: Vec<_> = sandboxed.env.iter().map(|(key, _)| key.clone()).collect();
    assert!(env.contains(&"TMPDIR".into()));
}

/// 修以前：工作目录是家目录、根目录、数据根里别处的，规格原样把它放进只准读、能写的名单，数据根整个露出来（审计 #002）。
/// 现在照 `miyu_fs::broad` 退回这个会话的默认工作区，`HOME` 跟着指过去。
#[test]
fn a_broad_working_directory_falls_back_to_the_default_workspace() {
    let scratch = Scratch::new("broad");
    let fallback = DataRoot::at(scratch.root.clone()).session_workspace(&session());
    let mut cwds = vec![
        scratch.home.to_string_lossy().into_owned(),
        "~".to_string(),
        scratch.root.join("etc").to_string_lossy().into_owned(),
        scratch.root.to_string_lossy().into_owned(),
    ];
    if cfg!(unix) {
        cwds.push(Path::new("/").to_string_lossy().into_owned());
    }
    for cwd in cwds {
        let sandboxed = scratch
            .sandbox(&session())
            .for_call((&full(), false), &cwd, &[])
            .expect("写得成")
            .expect("进沙盒");
        let read = sandboxed.spec.read.clone().expect("写了只准读的名单");
        assert_eq!(
            reaches_beyond_root(&read, &scratch),
            None,
            "{cwd}：只准读的碰到了数据根"
        );
        assert_eq!(
            reaches(&sandboxed.spec.write, &scratch),
            None,
            "{cwd}：能写的碰到了数据根"
        );
        let real = std::fs::canonicalize(&fallback).expect("默认工作区建好了");
        assert_eq!(sandboxed.spec.write, vec![real.clone()], "{cwd}");
        let home = sandboxed
            .env
            .iter()
            .find(|(key, _)| key == "HOME")
            .map(|(_, value)| PathBuf::from(value));
        assert_eq!(home, Some(real), "{cwd}");
    }
}

/// 宽的加进来的目录（家目录、包住数据根的）不给；不宽的照给。
#[test]
fn a_broad_extra_directory_is_left_out() {
    let scratch = Scratch::new("dirs");
    let workspace = scratch.workspace().join("venue");
    let shared = scratch.base.join("shared");
    for dir in [&workspace, &shared] {
        std::fs::create_dir_all(dir).expect("建得了目录");
    }
    let dirs = [
        scratch.home.to_string_lossy().into_owned(),
        scratch.base.to_string_lossy().into_owned(),
        shared.to_string_lossy().into_owned(),
    ];
    let sandboxed = scratch
        .sandbox(&session())
        .for_call((&full(), false), &workspace.to_string_lossy(), &dirs)
        .expect("写得成")
        .expect("进沙盒");
    assert_eq!(sandboxed.spec.write, vec![workspace, shared]);
}

/// 没有默认工作区可退的（造的时候没交）：工作目录宽的不跑，不给宽的。
#[test]
fn a_broad_working_directory_without_a_fallback_is_refused() {
    let scratch = Scratch::new("no-fallback");
    let sandbox = Sandbox::new(
        PathBuf::from("miyu-sandbox"),
        Some(scratch.home.clone()),
        scratch.root.clone(),
        true,
    );
    assert!(
        sandbox
            .for_call((&full(), false), &scratch.home.to_string_lossy(), &[])
            .is_err()
    );
}

/// 这一轮由可信的人直接叫的（施工 SEC-9）：关起来的会话也照级别写，完全放开的不进沙盒；只读的进只读的那一种（整盘能读、
/// 哪儿都不能写），不关进工作区。不可信的照旧关着。
#[test]
fn a_trusted_turn_goes_by_the_level_not_the_workspace() {
    let scratch = Scratch::new("trusted");
    let workspace = scratch.workspace().join("venue");
    std::fs::create_dir_all(&workspace).expect("建得了工作区");
    let cwd = workspace.to_string_lossy();
    let sandbox = scratch.sandbox(&session());
    let full_trusted = sandbox
        .for_call((&full(), true), &cwd, &[])
        .expect("写得成");
    assert!(full_trusted.is_none(), "完全放开不进沙盒：{full_trusted:?}");
    let read_only = Permission {
        level: Level::Full,
        read_only: true,
    };
    let looked = sandbox
        .for_call((&read_only, true), &cwd, &[])
        .expect("写得成")
        .expect("只读进沙盒");
    assert!(
        looked.spec.read.is_none() && looked.spec.write.is_empty(),
        "整盘能读、哪儿都不能写：{:?}",
        looked.spec
    );
    let untrusted = sandbox
        .for_call((&full(), false), &cwd, &[])
        .expect("写得成")
        .expect("不可信的照旧进沙盒");
    assert!(untrusted.spec.read.is_some(), "读只限名单");
}

/// 同一批并行的调用一齐对还没建的 `path` 调 `fresh_dir`，每个都成、最后是一个真目录（施工 SB-4）。`plant` 先在那摆上
/// 命令会换上的东西（链接、文件），几个调用一齐看到要删。修以前后建的拿到 `AlreadyExists`、后删的拿到 `NotFound`，
/// 工具结果成了内部错误。轮数、线程数照修前稳定报红定。
fn fresh_dir_races(name: &str, plant: impl Fn(&Path)) {
    const THREADS: usize = 16;
    const ROUNDS: usize = 200;
    let scratch = Scratch::new(name);
    for round in 0..ROUNDS {
        let path = scratch.base.join(format!("tmp-{round}"));
        plant(&path);
        let barrier = std::sync::Barrier::new(THREADS);
        let results: Vec<_> = std::thread::scope(|scope| {
            let calls: Vec<_> = (0..THREADS)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        super::fresh_dir(&path)
                    })
                })
                .collect();
            calls
                .into_iter()
                .map(|call| call.join().expect("没 panic"))
                .collect()
        });
        for result in results {
            assert!(result.is_ok(), "第 {round} 轮有一个没建成：{result:?}");
        }
        let meta = std::fs::symlink_metadata(&path).expect("在");
        assert!(
            meta.is_dir() && !meta.file_type().is_symlink(),
            "第 {round} 轮不是真目录"
        );
    }
}

/// 第一次建 `.tmp` 时两个并行调用一齐看到没有、一齐去建。
#[test]
fn parallel_calls_create_the_same_tmp_together() {
    fresh_dir_races("race-new", |_| {});
}

/// `.tmp` 是命令换上的链接，几个并行调用一齐看到、一齐去删。
#[cfg(unix)]
#[test]
fn parallel_calls_replace_the_same_tmp_link_together() {
    fresh_dir_races("race-link", |path| {
        std::os::unix::fs::symlink(std::env::temp_dir(), path).expect("建得了链接");
    });
}
