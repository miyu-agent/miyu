//! 落盘的留法（施工 AUD-8）：开头写满了写末尾的段，只留最新的两段；读的照盘上拼，丢了的中间补一行省略；结束时接成整份、
//! 删掉几段；开头切在一个字后面；拼成的一份能跳着读。

use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

use miyu_kernel::id::JobId;
use miyu_kernel::template::Template;
use miyu_store::jobs::output_path;

use super::*;

/// 一个用完就删的会话目录，`jobs/` 建好了。
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("miyu-spool-{}-{n}", std::process::id()));
        drop(fs::remove_dir_all(&dir));
        fs::create_dir_all(dir.join("jobs")).unwrap();
        Scratch(dir)
    }

    fn spool(&self, kept: Kept) -> Spool {
        let job = JobId::new(1).unwrap();
        let head = File::create(output_path(&self.0, &job)).unwrap();
        Spool::new(output_path(&self.0, &job), head, kept)
    }

    fn read(&self) -> String {
        let mut text = String::new();
        open(&output_path(&self.0, &JobId::new(1).unwrap()), &cut())
            .expect("开得了")
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.0.join("jobs"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

/// 出厂的那一行省略。
fn cut() -> Reports {
    Reports {
        chars: 100,
        omitted: Template::parse("[... {count} characters omitted ...]\n").unwrap(),
        others: false,
    }
}

#[test]
fn the_head_and_the_last_two_parts_are_kept_with_a_seam_between() {
    let scratch = Scratch::new();
    let mut spool = scratch.spool(Kept { head: 6, part: 4 });
    spool.write("abc\n").unwrap();
    assert_eq!(scratch.read(), "abc\n", "开头没写满的就是开头");
    spool.write("defgh\n").unwrap();
    spool.write("ijk\n").unwrap();
    assert_eq!(
        scratch.read(),
        "abc\ndefgh\nijk\n",
        "两段都在，没丢的不补省略"
    );
    spool.write("lmn\n").unwrap();
    assert_eq!(
        scratch.files(),
        ["j1.out", "j1.out.10", "j1.out.14"],
        "只留最新的两段"
    );
    let joined = "abc\nde\n[... 4 characters omitted ...]\nijk\nlmn\n";
    assert_eq!(scratch.read(), joined, "开头不是整行的先换一行");
    spool.finish(&cut()).unwrap();
    assert_eq!(scratch.files(), ["j1.out"], "几段接回去、删掉");
    assert_eq!(
        fs::read_to_string(scratch.0.join("jobs").join("j1.out")).unwrap(),
        joined,
        "接成的和跑着时读到的一样"
    );
}

#[test]
fn the_head_is_cut_after_a_whole_character() {
    let scratch = Scratch::new();
    let mut spool = scratch.spool(Kept { head: 4, part: 4 });
    spool.write("猫狗").unwrap();
    assert_eq!(
        fs::read(scratch.0.join("jobs").join("j1.out")).unwrap(),
        "猫".as_bytes()
    );
    assert_eq!(scratch.read(), "猫狗", "从第 1 个字起的那一段接着，没丢");
}

#[test]
fn nothing_is_dropped_while_it_fits_and_finishing_leaves_it_alone() {
    let scratch = Scratch::new();
    let mut spool = scratch.spool(KEPT);
    spool.write("one\n").unwrap();
    spool.write("two\n").unwrap();
    spool.finish(&cut()).unwrap();
    assert_eq!(scratch.files(), ["j1.out"]);
    assert_eq!(scratch.read(), "one\ntwo\n");
}

#[test]
fn the_joined_output_can_be_read_from_anywhere() {
    let scratch = Scratch::new();
    let mut spool = scratch.spool(Kept { head: 6, part: 4 });
    for text in ["abc\n", "defgh\n", "ijk\n", "lmn\n"] {
        spool.write(text).unwrap();
    }
    let mut text = open(&output_path(&scratch.0, &JobId::new(1).unwrap()), &cut()).unwrap();
    let end = text.seek(SeekFrom::End(0)).unwrap();
    assert_eq!(end, 46);
    text.seek(SeekFrom::End(-4)).unwrap();
    let mut last = String::new();
    text.read_to_string(&mut last).unwrap();
    assert_eq!(last, "lmn\n");
    text.seek(SeekFrom::Start(5)).unwrap();
    let mut rest = String::new();
    text.read_to_string(&mut rest).unwrap();
    assert_eq!(rest, "e\n[... 4 characters omitted ...]\nijk\nlmn\n");
    assert!(
        text.seek(SeekFrom::Current(-100)).is_err(),
        "跳到开头前面的报错"
    );
}

#[test]
fn a_missing_head_reads_as_nothing() {
    let scratch = Scratch::new();
    assert!(open(&output_path(&scratch.0, &JobId::new(1).unwrap()), &cut()).is_none());
}
