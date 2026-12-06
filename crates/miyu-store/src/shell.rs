//! 会话目录下人跑的命令边跑边写的输出（施工 BG-1，`internal/blueprint/store.md`「数据根里有什么」）：人用 `!` 打的一条命令
//! 在跑时，输出写进 `shell/<那句话的序号>.out`，过了开头的写进末尾的几段 `shell/<序号>.out.<从第几个字起>`，和后台命令的
//! 输出同一个写法（[`crate::jobs`]，怎么写、留多少在 `miyu-session` 的 `jobs/spool.rs`）。头读 `shell.output` 读的就是它。
//!
//! 只是跑着时给头看的：命令跑完、`shell.ran` 记下以后会话删掉它，载入会话时整个 `shell/` 删掉（载入的会话不会再跑之前的
//! 命令）。删会话删整个会话目录，它跟着一起删。

use std::io;
use std::path::{Path, PathBuf};

use crate::jobs::parts_of;

/// 会话目录 `session_dir` 下放人跑的命令输出的目录：`shell/`。
pub fn dir(session_dir: &Path) -> PathBuf {
    session_dir.join("shell")
}

/// 第 `message` 句（写了 `shell` 的 `message.user` 的序号）的命令输出放在哪：`shell/<序号>.out`，例如 `shell/7.out`。
pub fn output_path(session_dir: &Path, message: u64) -> PathBuf {
    dir(session_dir).join(format!("{message}.out"))
}

/// 删掉第 `message` 句的命令输出：开头那一份和末尾的几段。不在的当删过了。
///
/// # Errors
///
/// 有删不掉的（第一个出的错）。
pub fn remove(session_dir: &Path, message: u64) -> io::Result<()> {
    let head = output_path(session_dir, message);
    let mut first = None;
    let paths =
        std::iter::once(head.clone()).chain(parts_of(&head).into_iter().map(|(_, path)| path));
    for path in paths {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                first.get_or_insert(error);
            }
        }
    }
    first.map_or(Ok(()), Err)
}

/// 整个 `shell/` 删掉：载入会话时清掉崩溃、重启前没跑完的那几条留下的。不在的当删过了。
///
/// # Errors
///
/// 删不掉。
pub fn clear(session_dir: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(dir(session_dir)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::{create_at, part_of};

    /// 放在会话目录的 `shell/` 下，照序号起名；删一条删它开头和几段，别的序号的不碰；整个清掉的不在也不报错。
    #[test]
    fn the_live_output_lives_under_shell_and_is_removed_whole() {
        let dir = std::env::temp_dir().join(format!("miyu-store-shell-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(crate::root::MARKER), crate::root::MARKER_TEXT).unwrap();
        assert_eq!(output_path(&dir, 7), dir.join("shell").join("7.out"));
        drop(create_at(&output_path(&dir, 7)).unwrap());
        std::fs::write(part_of(&output_path(&dir, 7), 20), b"x").unwrap();
        drop(create_at(&output_path(&dir, 71)).unwrap());
        assert_eq!(
            part_of(&output_path(&dir, 7), 20),
            dir.join("shell").join("7.out.20")
        );
        remove(&dir, 7).unwrap();
        remove(&dir, 7).unwrap();
        let mut left: Vec<String> = std::fs::read_dir(super::dir(&dir))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["71.out"], "只删这一条的");
        clear(&dir).unwrap();
        assert!(!super::dir(&dir).exists());
        clear(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
