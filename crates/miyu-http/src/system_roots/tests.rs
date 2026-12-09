//! 子进程交回的格式来回一样、坏的都不认；子进程好的读得回来，起不来、退出码不是 0、乱写、写个没完、睡着不写的都报原因、
//! 不挂住（施工 LW-43）。假的子进程用系统自带的 `sh`、`cat`、`yes`、`sleep`，不写临时脚本：刚写完的脚本碰上别的测试线程
//! 正在起子进程，内核会拒绝执行它（`ETXTBSY`，LiteMiyu2 KC-1 撞到过）。

use rustls::pki_types::CertificateDer;

use super::{HEADER, LARGEST, MOST, decode, encode};

/// 几张假的「证书」：格式不管里面是什么，带中文和零字节的也照字节来回。
fn certs() -> Vec<CertificateDer<'static>> {
    vec![
        CertificateDer::from(b"first".to_vec()),
        CertificateDer::from("第二张 \u{1f600}".as_bytes().to_vec()),
        CertificateDer::from(vec![0_u8, 1, 0, 0, 255]),
    ]
}

/// 照格式手写：头一行，每张长度加字节，再接 `tail`。
fn framed(lengths_and_bytes: &[(u32, &[u8])], tail: &[u8]) -> Vec<u8> {
    let mut out = HEADER.to_vec();
    for (length, bytes) in lengths_and_bytes {
        out.extend_from_slice(&length.to_be_bytes());
        out.extend_from_slice(bytes);
    }
    out.extend_from_slice(tail);
    out
}

#[test]
fn what_is_written_reads_back_the_same() {
    assert_eq!(decode(&encode(&certs())), Ok(certs()));
    assert_eq!(decode(&encode(&[])), Ok(Vec::new()), "零张也是好的");
    let with_empty = [CertificateDer::from(Vec::new()), certs()[0].clone()];
    assert_eq!(
        decode(&encode(&with_empty)),
        Ok(vec![certs()[0].clone()]),
        "空的那一张跳过：长度 0 是收尾"
    );
}

#[test]
fn bad_output_is_refused() {
    let end = 0_u32.to_be_bytes();
    let mut other = encode(&certs());
    other[HEADER.len() - 2] = b'2';
    assert_eq!(decode(&other), Err("header"), "格式的版本对不上");
    assert_eq!(decode(b"hello\n"), Err("header"));
    assert_eq!(decode(HEADER), Err("truncated"), "没有收尾");
    assert_eq!(decode(&framed(&[(9, b"abc")], &[])), Err("truncated"));
    let mut after = encode(&certs());
    after.push(b'x');
    assert_eq!(decode(&after), Err("bytes after the end"));
    let large = vec![7_u8; LARGEST + 1];
    let too_large = framed(&[(u32::try_from(large.len()).expect("小"), &large)], &end);
    assert_eq!(decode(&too_large), Err("too large"));
    let one: &[u8] = b"x";
    let many = framed(&[(1, one); MOST + 1], &end);
    assert_eq!(decode(&many), Err("too many"));
    let most = framed(&[(1, one); MOST], &end);
    assert_eq!(
        decode(&most).map(|certs| certs.len()),
        Ok(MOST),
        "正好上限的认"
    );
}

#[cfg(unix)]
mod processes {
    // 只有起真子进程的这几条用得到（Windows 上没有 `sh`，整组不编，放在外面会成了没用到的引用，LW-43 补）。
    use std::process::Command;
    use std::time::{Duration, Instant};

    use super::super::{Failed, fetch};
    use super::*;

    fn sh(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn a_good_helper_is_read_back() {
        let file = std::env::temp_dir().join(format!("miyu-roots-{}.bin", std::process::id()));
        std::fs::write(&file, encode(&certs())).expect("写得进");
        let mut cat = Command::new("cat");
        cat.arg(&file);
        let got = fetch(cat, Duration::from_secs(10));
        std::fs::remove_file(&file).expect("删得掉");
        assert_eq!(got.expect("读得回来"), certs());
    }

    #[test]
    fn failures_say_why() {
        let long = Duration::from_secs(10);
        let missing = Command::new("/nonexistent/miyu-roots");
        assert!(matches!(fetch(missing, long), Err(Failed::Spawn(_))));
        assert!(matches!(
            fetch(sh("exit 3"), long),
            Err(Failed::Exited(status)) if status.code() == Some(3)
        ));
        assert!(matches!(
            fetch(sh("echo hello"), long),
            Err(Failed::Bad("header"))
        ));
        let started = Instant::now();
        assert!(matches!(
            fetch(Command::new("yes"), long),
            Err(Failed::TooLong)
        ));
        assert!(started.elapsed() < long, "写个没完的读满就杀");
    }

    #[test]
    fn a_silent_helper_is_killed_when_time_is_up() {
        let started = Instant::now();
        let got = fetch(sh("sleep 30"), Duration::from_millis(300));
        assert!(matches!(got, Err(Failed::TimedOut)), "{got:?}");
        assert!(started.elapsed() < Duration::from_secs(10), "到点就回");
        let started = Instant::now();
        let closes_then_sleeps = sh("exec >&-; sleep 30");
        let got = fetch(closes_then_sleeps, Duration::from_millis(300));
        assert!(matches!(got, Err(Failed::TimedOut)), "{got:?}");
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "关了输出不退的也到点就回"
        );
    }
}
