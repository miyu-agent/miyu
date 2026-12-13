use std::io::Write;

use super::*;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("xtask-reuse-{name}-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("清得掉");
        }
        fs::create_dir_all(&dir).expect("建得了");
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("临时目录没删掉：{error}");
        }
    }
}

fn make_miyu(path: &Path, files: &[(&str, &[u8])]) {
    let file = fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, bytes) in files {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn valid_miyu_packages_are_unpacked_and_verified() {
    let scratch = Scratch::new("ok");
    let pool = scratch.0.join("pool");
    let work = scratch.0.join("work");
    fs::create_dir_all(&pool).unwrap();
    let exe = std::env::consts::EXE_SUFFIX;
    let tui_bin = format!("bin/miyu-tui{exe}");
    let web_bin = format!("bin/miyu-web{exe}");
    let tui_path = pool.join("tui-2026.12.5-linux-x86_64.miyu");
    let web_path = pool.join("webui-2026.12.3-linux-x86_64.miyu");
    make_miyu(
        &tui_path,
        &[
            (
                "package.toml",
                b"[package]\nid = \"tui\"\nversion = \"2026.12.5\"\nmiyu = \"2026.12.0\"\nprotocol = [1, 1]\n",
            ),
            ("LICENSE", b"agpl"),
            ("THIRD-PARTY-LICENSES.txt", b"tui notices"),
            (&tui_bin, b"binary"),
        ],
    );
    make_miyu(
        &web_path,
        &[
            (
                "webui/package.toml",
                b"[package]\nid = \"webui\"\nversion = \"2026.12.3\"\nmiyu = \"2026.12.0\"\nprotocol = [1, 1]\n",
            ),
            ("webui/LICENSE", b"agpl"),
            ("webui/THIRD-PARTY-LICENSES.txt", b"web notices"),
            ("webui/pages/index.html", b"<html></html>"),
            (&format!("webui/{web_bin}"), b"webbin"),
        ],
    );
    let tui_sum = sha256_hex(&fs::read(&tui_path).unwrap());
    let web_sum = sha256_hex(&fs::read(&web_path).unwrap());
    fs::write(
        pool.join("SHA256SUMS"),
        format!(
            "{tui_sum}  tui-2026.12.5-linux-x86_64.miyu\n{web_sum}  webui-2026.12.3-linux-x86_64.miyu\n"
        ),
    )
    .unwrap();

    let tui = try_tui(&pool, &work, "linux-x86_64", "2026.12.0")
        .unwrap()
        .expect("找到 tui");
    assert!(tui.binary.is_file());
    assert_eq!(tui.notices, "tui notices");
    assert!(
        tui.package_files
            .iter()
            .all(|(_, rel)| !rel.starts_with("bin")),
        "packages/tui 不含 bin/"
    );
    let web = try_web(&pool, &work, "linux-x86_64", "2026.12.0")
        .unwrap()
        .expect("找到 webui");
    assert!(web.binary.is_file());
    assert!(web.stage.join("pages/index.html").is_file());
}

#[test]
fn incompatible_core_floor_or_wrong_id_is_rejected() {
    let scratch = Scratch::new("bad-floor");
    let pool = scratch.0.join("pool");
    let work = scratch.0.join("work");
    fs::create_dir_all(&pool).unwrap();
    let exe = std::env::consts::EXE_SUFFIX;
    let tui_bin = format!("bin/miyu-tui{exe}");
    make_miyu(
        &pool.join("tui-2026.13.0-linux-x86_64.miyu"),
        &[
            (
                "package.toml",
                b"[package]\nid = \"tui\"\nversion = \"2026.13.0\"\nmiyu = \"2027.1.0\"\nprotocol = [1, 1]\n",
            ),
            ("LICENSE", b"agpl"),
            ("THIRD-PARTY-LICENSES.txt", b"notices"),
            (&tui_bin, b"binary"),
        ],
    );
    let err = try_tui(&pool, &work, "linux-x86_64", "2026.12.0")
        .err()
        .expect("核心版本不够应拒绝");
    assert!(
        err.contains("2027.1.0") && err.contains("2026.12.0"),
        "{err}"
    );
}

#[test]
fn incompatible_protocol_filename_mismatch_and_bad_digest_are_rejected() {
    let exe = std::env::consts::EXE_SUFFIX;
    let tui_bin = format!("bin/miyu-tui{exe}");

    let scratch = Scratch::new("bad-proto");
    let pool = scratch.0.join("pool");
    let work = scratch.0.join("work");
    fs::create_dir_all(&pool).unwrap();
    make_miyu(
        &pool.join("tui-2026.12.5-linux-x86_64.miyu"),
        &[
            (
                "package.toml",
                b"[package]\nid = \"tui\"\nversion = \"2026.12.5\"\nmiyu = \"2026.12.0\"\nprotocol = [2, 3]\n",
            ),
            ("LICENSE", b"agpl"),
            ("THIRD-PARTY-LICENSES.txt", b"notices"),
            (&tui_bin, b"binary"),
        ],
    );
    let err = try_tui(&pool, &work, "linux-x86_64", "2026.12.0")
        .err()
        .expect("不兼容协议应拒绝");
    assert!(err.contains("协议范围"), "{err}");

    let scratch = Scratch::new("bad-ver");
    let pool = scratch.0.join("pool");
    let work = scratch.0.join("work");
    fs::create_dir_all(&pool).unwrap();
    make_miyu(
        &pool.join("tui-2026.12.9-linux-x86_64.miyu"),
        &[
            (
                "package.toml",
                b"[package]\nid = \"tui\"\nversion = \"2026.12.5\"\nmiyu = \"2026.12.0\"\nprotocol = [1, 1]\n",
            ),
            ("LICENSE", b"agpl"),
            ("THIRD-PARTY-LICENSES.txt", b"notices"),
            (&tui_bin, b"binary"),
        ],
    );
    let err = try_tui(&pool, &work, "linux-x86_64", "2026.12.0")
        .err()
        .expect("文件名与清单版本不一致应拒绝");
    assert!(
        err.contains("2026.12.9") && err.contains("2026.12.5"),
        "{err}"
    );

    let scratch = Scratch::new("bad-sha");
    let pool = scratch.0.join("pool");
    let work = scratch.0.join("work");
    fs::create_dir_all(&pool).unwrap();
    make_miyu(
        &pool.join("tui-2026.12.5-linux-x86_64.miyu"),
        &[
            (
                "package.toml",
                b"[package]\nid = \"tui\"\nversion = \"2026.12.5\"\nmiyu = \"2026.12.0\"\nprotocol = [1, 1]\n",
            ),
            ("LICENSE", b"agpl"),
            ("THIRD-PARTY-LICENSES.txt", b"notices"),
            (&tui_bin, b"binary"),
        ],
    );
    fs::write(
        pool.join("SHA256SUMS"),
        "0000000000000000000000000000000000000000000000000000000000000000  tui-2026.12.5-linux-x86_64.miyu\n",
    )
    .unwrap();
    let err = try_tui(&pool, &work, "linux-x86_64", "2026.12.0")
        .err()
        .expect("摘要不匹配应拒绝");
    assert!(err.contains("SHA-256"), "{err}");

    assert!(
        try_tui(&pool, &work, "macos-aarch64", "2026.12.0")
            .unwrap()
            .is_none()
    );
}
