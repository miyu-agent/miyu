//! 会话目录下后台命令的输出（施工 7-3，`internal/blueprint/store.md`「数据根里有什么」）：`jobs/<编号>.out` 是开头那一段，
//! 过了开头的写进末尾的几段 `jobs/<编号>.out.<从第几个字起>`，只留最新的几段（施工 AUD-8：怎么写、留多少在 `miyu-session`
//! 的 `jobs/spool.rs`）。结束了几段接回 `.out`，整个挪进 blob。会话日志只认名字是 12 位数字的段，`jobs/` 不碍着它（「打开、
//! 自检」第 1 条）；删会话删整个会话目录，它跟着一起删。

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use miyu_kernel::id::JobId;

use crate::durable;

/// 会话目录 `session_dir` 下放后台命令输出的目录：`jobs/`。
pub fn dir(session_dir: &Path) -> PathBuf {
    session_dir.join("jobs")
}

/// 后台命令 `job` 的输出放在会话目录 `session_dir` 下的哪里：`jobs/<编号>.out`，例如 `jobs/j1.out`。
pub fn output_path(session_dir: &Path, job: &JobId) -> PathBuf {
    dir(session_dir).join(format!("{job}.out"))
}

/// 后台命令 `job` 末尾的一段放在哪（施工 AUD-8）：`jobs/<编号>.out.<从第几个字起>`，例如 `jobs/j1.out.4194304`。`from` 是
/// 这一段的头一个字在整份输出里是第几个（从 0 数），丢掉了多少照它算。
pub fn part_path(session_dir: &Path, job: &JobId, from: u64) -> PathBuf {
    part_of(&output_path(session_dir, job), from)
}

/// 开头那一份在 `head` 的输出，末尾的一段放在哪（施工 BG-1 从 [`part_path`] 抽出来，人跑的命令的输出照同一个规矩，
/// [`crate::shell`]）：同一个目录下的 `<开头那一份的名字>.<从第几个字起>`。
pub fn part_of(head: &Path, from: u64) -> PathBuf {
    let mut name = head.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{from}"));
    head.with_file_name(name)
}

/// 后台命令 `job` 留着的末尾几段，照 `from` 从小到大排：（`from`，在哪）。没有 `jobs/`、读不了的当没有。名字照
/// [`part_path`] 认：`<编号>.out.` 后面是数字的才算，别的编号的（`j1.1.out.5` 不是 `j1` 的）不算。
pub fn parts(session_dir: &Path, job: &JobId) -> Vec<(u64, PathBuf)> {
    parts_of(&output_path(session_dir, job))
}

/// 开头那一份在 `head` 的输出留着的末尾几段，照 `from` 从小到大排（施工 BG-1 从 [`parts`] 抽出来）：名字照 [`part_of`] 认。
pub fn parts_of(head: &Path) -> Vec<(u64, PathBuf)> {
    let (Some(dir), Some(name)) = (
        head.parent(),
        head.file_name().and_then(|name| name.to_str()),
    ) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let prefix = format!("{name}.");
    let mut parts: Vec<(u64, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let from = entry
                .file_name()
                .to_str()?
                .strip_prefix(&prefix)?
                .parse()
                .ok()?;
            Some((from, entry.path()))
        })
        .collect();
    parts.sort_unstable();
    parts
}

/// 给后台命令 `job` 建一份空的输出文件，交回写的一头。没有 `jobs/` 的先建（Unix 上 0700，同步上一层）。已经有的
/// 清空重写：编号在这个会话里不重复，已经有的只会是崩溃前起了、没来得及记下的那一条留下的。
///
/// # Errors
///
/// 建不了目录、建不了文件。
pub fn create_output(session_dir: &Path, job: &JobId) -> io::Result<File> {
    create_at(&output_path(session_dir, job))
}

/// 在 `head` 建一份空的输出文件，交回写的一头（施工 BG-1 从 [`create_output`] 抽出来）：没有上一层目录的先建（Unix 上
/// 0700，同步上一层），已经有的清空重写。
///
/// # Errors
///
/// 建不了目录、建不了文件。
pub fn create_at(head: &Path) -> io::Result<File> {
    if let Some(dir) = head.parent() {
        durable::create_dir(dir)?;
    }
    File::create(head)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_output_lives_under_jobs_in_the_session_dir() {
        let dir = std::env::temp_dir().join(format!("miyu-store-jobs-{}", std::process::id()));
        let job = JobId::new(3).unwrap();
        assert_eq!(output_path(&dir, &job), dir.join("jobs").join("j3.out"));
        let deep = JobId::parse("j2.1.3").unwrap();
        assert_eq!(
            output_path(&dir, &deep),
            dir.join("jobs").join("j2.1.3.out"),
            "子会话的带着前缀（施工 7-1 补）"
        );
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(dir.join("jobs")).unwrap();
        std::fs::write(output_path(&dir, &job), b"old").unwrap();
        drop(create_output(&dir, &job).unwrap());
        assert_eq!(
            std::fs::read(output_path(&dir, &job)).unwrap(),
            b"",
            "已经有的清空"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// 末尾的几段（施工 AUD-8）：照起点从小到大列，只认这个编号的。
    #[test]
    fn the_parts_are_listed_in_order_and_only_for_that_job() {
        let dir =
            std::env::temp_dir().join(format!("miyu-store-jobs-parts-{}", std::process::id()));
        let job = JobId::new(1).unwrap();
        assert!(parts(&dir, &job).is_empty(), "没有目录的当没有");
        std::fs::create_dir_all(dir.join("jobs")).unwrap();
        for name in [
            "j1.out",
            "j1.out.20",
            "j1.out.3",
            "j1.1.out.7",
            "j1.out.x",
            "j2.out.1",
        ] {
            std::fs::write(dir.join("jobs").join(name), b"").unwrap();
        }
        assert_eq!(
            parts(&dir, &job),
            vec![
                (3, part_path(&dir, &job, 3)),
                (20, part_path(&dir, &job, 20))
            ]
        );
        assert_eq!(part_path(&dir, &job, 3), dir.join("jobs").join("j1.out.3"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn the_jobs_dir_is_only_for_its_owner() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("miyu-store-jobs-mode-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // 任务目录只在数据根里建（施工 TMP-1）。
        std::fs::write(dir.join(crate::root::MARKER), crate::root::MARKER_TEXT).unwrap();
        drop(create_output(&dir, &JobId::new(1).unwrap()).unwrap());
        let mode = std::fs::metadata(dir.join("jobs"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
