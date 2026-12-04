//! 扩展的标准错误的文件（施工 9-4 上，AUD-8）：一行行追加；读管道的那一头照行写、满了换一份；最后 20 行、最多 4 KiB，截了
//! 半截的那一行不要。

use std::fs;
use std::path::PathBuf;

use super::*;

/// 测试用的临时目录：用完删掉。
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!(
            "miyu-extension-stderr-{name}-{}",
            std::process::id()
        ));
        drop(fs::remove_dir_all(&dir));
        // 标准错误的文件只在数据根里建目录（施工 TMP-1）：写上标记。
        fs::create_dir_all(&dir).expect("建得了临时目录");
        fs::write(
            dir.join(miyu_store::root::MARKER),
            miyu_store::root::MARKER_TEXT,
        )
        .expect("写得进标记");
        Scratch(dir)
    }

    fn log(&self) -> PathBuf {
        self.0.join("logs").join("echo.stderr")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

#[test]
fn it_appends_line_by_line() {
    let scratch = Scratch::new("append");
    let log = scratch.log();
    open(&log).expect("建得了目录、开得了").write_line("first");
    open(&log).expect("开得了").write_line("second");
    assert_eq!(fs::read_to_string(&log).expect("在"), "first\nsecond\n");
}

/// 读管道的那一头（施工 AUD-8）：照换行切成行；一直不换行的满 [`LINE`] 切一次；最后没换行的半行也写；满了换一份，只留一份。
#[tokio::test]
async fn the_pump_writes_lines_and_rotates() {
    let scratch = Scratch::new("pump");
    let log = scratch.log();
    let dir = log.parent().expect("有上一级").to_path_buf();
    fs::create_dir_all(&dir).expect("建得了");
    let long = "z".repeat(LINE + 10);
    let source = format!("one\ntwo\n{long}\nhalf");
    let file = RotatingFile::open_file(&dir, "echo.stderr", 1 << 20, KEEP).expect("开得了");
    copy(source.as_bytes(), file).await;
    let expected = format!("one\ntwo\n{}\n{}\nhalf\n", &long[..LINE], &long[LINE..]);
    assert_eq!(fs::read_to_string(&log).expect("在"), expected);

    let file = RotatingFile::open_file(&dir, "echo.stderr", 100, KEEP).expect("开得了");
    let lines: String = (0..40).map(|n| format!("line {n:02}\n")).collect();
    copy(lines.as_bytes(), file).await;
    let rotated = dir.join("echo.stderr.1");
    assert!(fs::metadata(&log).expect("在").len() <= 100);
    assert!(fs::metadata(&rotated).expect("换下了一份").len() <= 100);
    assert!(!dir.join("echo.stderr.2").exists(), "只留一份");
    assert!(fs::read_to_string(&log).expect("在").ends_with("line 39\n"));
}

#[test]
fn the_tail_is_the_last_lines_without_a_cut_one() {
    let scratch = Scratch::new("tail");
    let log = scratch.log();
    assert_eq!(tail(&log), None, "没有的没有");
    fs::create_dir_all(log.parent().expect("有上一级")).expect("建得了");
    fs::write(&log, "\n\n").expect("写得进");
    assert_eq!(tail(&log), None, "空行不算");
    let lines: Vec<String> = (1..=30).map(|n| format!("line {n}")).collect();
    fs::write(&log, lines.join("\n") + "\n").expect("写得进");
    assert_eq!(tail(&log), Some(lines[10..].join("\n")), "最后 20 行");
    let long = "y".repeat(5000);
    fs::write(&log, format!("{long}\nport 6700 is taken\n")).expect("写得进");
    assert_eq!(
        tail(&log).as_deref(),
        Some("port 6700 is taken"),
        "最多 4 KiB，截了半截的那一行不要"
    );
}
