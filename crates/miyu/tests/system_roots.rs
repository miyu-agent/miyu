//! 读系统根证书的子进程（施工 LW-43，`internal/blueprint/http.md`「客户端」第 2 条）：`miyu __system-roots` 交回的证书和在这个
//! 进程里读的一样，核心照它们验证书，信不信谁和在进程里读时一样。
//!
//! - 环境照常（不设 `SSL_CERT_FILE`、`SSL_CERT_DIR`）：交回的和在进程里读的（测试程序另起一份读）是同样的几张，一字节不差。macOS 上读的是
//!   钥匙串，人自己加进钥匙串、设成信任的 CA 也在里面；Linux 上读的是系统的证书文件。
//! - `SSL_CERT_FILE` 指一张自签的测试证书：交回的正好是那一张（自签的、公司的 CA 照这样信任的，经子进程照样信任）。

use std::process::Command;

use miyu_http::system_roots::{ARG, Failed, HEADER, read_with};

use crate::support::{Home, MIYU};

/// 自签的测试证书（`CN=miyu test, not a real certificate`，同 `miyu-http` 的 `tests/support` 那一张，拷一份不跨 crate 引路径）。
const CERT: &[u8] = include_bytes!("support/self-signed.cert.der");

/// 测试程序把自己再起一份、在那一份里读的时候，往这个变量指的文件里写。
const DUMP: &str = "MIYU_TEST_ROOTS_HERE";

/// 照常的环境：不设 `SSL_CERT_FILE`、`SSL_CERT_DIR`。cargo 自己会给它起的进程设上 `SSL_CERT_FILE`（它用 `openssl-probe`），
/// 所以两边都另起进程、去掉这两个变量来比；测试进程自己在 `cargo test` 下读的是那个文件，不是钥匙串。
fn plain(command: &mut Command) -> &mut Command {
    command
        .env_remove("SSL_CERT_FILE")
        .env_remove("SSL_CERT_DIR")
}

#[test]
fn the_helper_hands_back_the_same_roots_as_reading_here() {
    if let Some(file) = std::env::var_os(DUMP) {
        // 下面起的那一份：在这个进程里读，照同样的格式写进文件。
        let mut out = std::fs::File::create(file).expect("建得了");
        miyu_http::system_roots::serve(&mut out).expect("写得进");
        return;
    }
    let home = Home::new();
    let here = home.dir.join("here.bin");
    let me = std::env::current_exe().expect("知道自己在哪");
    // 输出不接到这里：那一份自己也印「test result」，混进门禁读的结果里。
    let ran = plain(&mut Command::new(me))
        .args([
            "system_roots::the_helper_hands_back_the_same_roots_as_reading_here",
            "--exact",
            "--test-threads=1",
        ])
        .env(DUMP, &here)
        .output()
        .expect("起得来");
    assert!(ran.status.success(), "在进程里读的那一份：{ran:?}");
    let output = plain(&mut Command::new(MIYU))
        .arg(ARG)
        .output()
        .expect("起得来");
    assert!(output.status.success(), "{output:?}");
    let here = certificates(&std::fs::read(here).expect("写了"));
    let helper = certificates(&output.stdout);
    assert!(!here.is_empty(), "这台机器上读得到系统的根证书");
    assert!(
        helper == here,
        "子进程交回 {} 张，在进程里读的 {} 张",
        helper.len(),
        here.len()
    );
}

/// 照交回的格式拆成一张张证书，排好：macOS 上读钥匙串每次的先后不一样（`rustls-native-certs` 经一张散列表收），只比有哪几张。
fn certificates(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut rest = bytes.strip_prefix(HEADER).expect("头一行对得上");
    let mut found = Vec::new();
    loop {
        let (length, after) = rest.split_first_chunk::<4>().expect("没截断");
        let length = usize::try_from(u32::from_be_bytes(*length)).expect("小");
        if length == 0 {
            assert!(after.is_empty(), "收尾以后没有字节");
            found.sort();
            return found;
        }
        let (cert, after) = after.split_at(length);
        found.push(cert.to_vec());
        rest = after;
    }
}

#[test]
fn a_self_signed_root_named_by_ssl_cert_file_comes_back() {
    let home = Home::new();
    let file = home.dir.join("trust.pem");
    std::fs::write(&file, pem(CERT)).expect("写得进");
    let output = Command::new(MIYU)
        .arg(ARG)
        .env("SSL_CERT_FILE", &file)
        .env_remove("SSL_CERT_DIR")
        .output()
        .expect("跑得起来");
    assert!(output.status.success(), "{output:?}");
    let mut want = HEADER.to_vec();
    want.extend_from_slice(&u32::try_from(CERT.len()).expect("小").to_be_bytes());
    want.extend_from_slice(CERT);
    want.extend_from_slice(&0_u32.to_be_bytes());
    assert_eq!(output.stdout, want, "交回的正好是那一张");
}

#[test]
fn a_program_that_does_not_know_the_word_is_a_failure() {
    let home = Home::new();
    let got = read_with(&home.dir.join("no-such-program"));
    assert!(matches!(got, Err(Failed::Spawn(_))), "{got:?}");
    if cfg!(unix) {
        let got = read_with("true".as_ref());
        assert!(
            matches!(got, Err(Failed::Bad("header"))),
            "什么都不写的：{got:?}"
        );
    }
}

/// 一张证书写成 PEM：`SSL_CERT_FILE` 要的写法。
fn pem(der: &[u8]) -> String {
    let encoded = base64(der);
    let mut pem = String::from("-----BEGIN CERTIFICATE-----\n");
    for line in encoded.as_bytes().chunks(64) {
        pem.push_str(&String::from_utf8_lossy(line));
        pem.push('\n');
    }
    pem.push_str("-----END CERTIFICATE-----\n");
    pem
}

/// 标准的 base64（RFC 4648，带 `=` 补齐）。只编这一张证书用，不为它拉一个包（同 `miyu-perf` 的 `fake/tls.rs`）。
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let n = group
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, byte)| n | (u32::from(*byte) << (16 - 8 * i)));
        for i in 0..4 {
            let sextet = if i <= group.len() {
                ALPHABET[((n >> (18 - 6 * i)) & 63) as usize]
            } else {
                b'='
            };
            text.push(char::from(sextet));
        }
    }
    text
}
