//! 解开两种压缩包、查新版缺什么。

use std::io;
use std::path::PathBuf;

use super::*;

/// 测试的临时目录，用完删掉。
pub(crate) struct Scratch(pub(crate) PathBuf);

impl Scratch {
    pub(crate) fn new(name: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("miyu-cli-upgrade-{name}-{}", std::process::id()));
        if dir.exists() {
            miyu_store::testkit::remove_tree(&dir);
        }
        fs::create_dir_all(&dir).expect("建得了");
        Scratch(dir)
    }

    pub(crate) fn put(&self, file: &str, text: &str) -> PathBuf {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().expect("有上一级")).expect("建得了");
        fs::write(&path, text).expect("写得进");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        miyu_store::testkit::remove_tree(&self.0);
    }
}

/// 一个新版的目录 `<root>/miyu-<版本>-t/`：要有的程序（写着 `new`）、一份资源。
pub(crate) fn new_version(scratch: &Scratch, top: &str) -> PathBuf {
    for program in wanted(Bundle::Agent) {
        scratch.put(&format!("{top}/{program}"), "new");
    }
    scratch.put(&format!("{top}/resources/core/a.md"), "new resource");
    scratch.0.join(top)
}

/// 照 `dir`（相对 `scratch`）打一个 tar.gz：里面一层 `name/`。
pub(crate) fn tar_gz(dir: &Path, name: &str) -> Vec<u8> {
    let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut tar = tar::Builder::new(encoder);
    tar.append_dir_all(name, dir).expect("打得进");
    tar.into_inner().expect("收得了").finish().expect("压得完")
}

#[test]
fn both_kinds_unpack_into_one_folder() {
    let scratch = Scratch::new("unpack");
    let top = new_version(&scratch, "src/miyu-1.0.0-t");
    let tgz = scratch.0.join("a.tar.gz");
    fs::write(&tgz, tar_gz(&top, "miyu-1.0.0-t")).unwrap();
    unpack(&tgz, &scratch.0.join("out-tar")).unwrap();
    assert_eq!(
        fs::read_to_string(scratch.0.join("out-tar/miyu-1.0.0-t/resources/core/a.md")).unwrap(),
        "new resource"
    );

    let zipped = scratch.0.join("a.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&zipped).unwrap());
    zip.start_file(
        "miyu-1.0.0-t/miyu",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    io::Write::write_all(&mut zip, b"new").unwrap();
    zip.finish().unwrap();
    unpack(&zipped, &scratch.0.join("out-zip")).unwrap();
    assert_eq!(
        fs::read_to_string(scratch.0.join("out-zip/miyu-1.0.0-t/miyu")).unwrap(),
        "new"
    );

    let broken = scratch.put("b.tar.gz", "not gzip");
    assert!(unpack(&broken, &scratch.0.join("out-bad")).is_err());
}

#[test]
fn what_the_new_version_lacks_is_listed() {
    let scratch = Scratch::new("missing");
    let top = new_version(&scratch, "miyu-1.0.0-t");
    assert_eq!(missing(&top, "", Bundle::Agent), Vec::<String>::new());
    assert!(
        !top.join("miyu-web").exists(),
        "终端版不带网页也不缺（施工 UP-6）"
    );
    fs::remove_file(top.join("miyu-tui")).unwrap();
    assert_eq!(
        missing(&top, "", Bundle::Core),
        Vec::<String>::new(),
        "只有核心的那一份不要终端界面"
    );
    miyu_store::testkit::remove_tree(&top.join("resources"));
    assert_eq!(
        missing(&top, "", Bundle::Agent),
        vec!["miyu-tui".to_string(), "resources/".to_string()]
    );
    assert_eq!(
        missing(&top, ".exe", Bundle::Agent).len(),
        wanted(Bundle::Agent).len() + 1,
        "Windows 上找带 .exe 的"
    );
}
