//! 输出多的后台命令（施工 AUD-8，审计 M-3）：盘上只留开头和末尾、只有一份，结束了挪进 blob，不另存第二份；回报带的最后一段
//! 照旧。

use super::*;

/// 一张表、一个会话的那一份，截法里带出厂的那一行省略。
fn session_with_seam(
    scratch: &Scratch,
    table: &Arc<Jobs>,
) -> (SessionJobs, mpsc::UnboundedReceiver<Back>) {
    let (backs, back) = mpsc::unbounded_channel();
    let kit = Kit {
        table: Arc::clone(table),
        dir: scratch.0.join("session"),
        blobs: scratch.blobs(),
        ids: Arc::new(JobIds::starting_after(None, 0)),
        roster: Roster::default(),
        agents: None,
        cut: miyu_kernel::session::Reports {
            chars: miyu_kernel::session::LINE_CHARS,
            omitted: miyu_kernel::template::Template::parse(
                "[... {count} characters omitted ...]\n",
            )
            .expect("合写法"),
            others: false,
        },
    };
    (SessionJobs::new(kit, backs), back)
}

/// `dir` 下所有文件一共多少字节。
fn disk(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| match entry.file_type() {
                    Ok(kind) if kind.is_dir() => disk(&entry.path()),
                    _ => entry.metadata().map_or(0, |meta| meta.len()),
                })
                .sum()
        })
        .unwrap_or(0)
}

/// 等表里那一条交来了 `bytes` 个字节，最多三十秒。
async fn until_taken(table: &Jobs, bytes: u64) {
    for _ in 0..6000 {
        if table
            .lock()
            .values()
            .any(|entry| entry.output.written() >= bytes)
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("三十秒内没交来 {bytes} 个字节");
}

/// 第 `n` 块：1 MiB，一行打头写着它是第几块。
fn chunk(n: usize) -> String {
    let mark = format!("chunk {n:02}\n");
    let mut chunk = mark.clone();
    chunk.push_str(&"y".repeat((1 << 20) - mark.len() - 1));
    chunk.push('\n');
    chunk
}

/// 审计 M-3 缩小了的重现：一条命令输出 40 MiB（原来整份写盘、结束时再抄一份进 blob，数据根占 80 MiB）。出厂的留法下盘上
/// 最多开头 16 MiB 加末尾两段，结束了只剩 blob 那一份：开头、末尾在，中间丢了的补一行省略，最后一段照旧带在回报里。
#[tokio::test]
async fn a_flood_of_output_keeps_one_bounded_copy() {
    let scratch = Scratch::new();
    let table = Arc::new(Jobs::new());
    let (jobs, mut back) = session_with_seam(&scratch, &table);
    let held = Held::new(&[]);
    let mut background = held.background();
    background.output = Box::new((0..40).map(chunk));
    jobs.port(call(), cause(), roomy())
        .start(background)
        .unwrap();
    landed(&jobs, call());
    until_taken(&table, 40 << 20).await;
    let running = disk(&scratch.0);
    held.end(Exit::Code(0));
    let ended = next_end(&mut back).await;
    let ceiling = (32 << 20) + (1 << 20);
    assert!(running <= ceiling, "跑着时盘上占 {running} 字节");
    let after = disk(&scratch.0);
    assert!(after <= ceiling, "结束了盘上占 {after} 字节");
    assert!(!scratch.output(1).exists(), "挪进了 blob，不留第二份");
    let hash = ended.reported.output.expect("存下了");
    let text = String::from_utf8(scratch.blobs().get(&hash).expect("在")).expect("是 UTF-8");
    assert!(text.starts_with("chunk 00\n"), "开头在");
    assert!(
        text.contains("chunk 15\n") && text.contains("chunk 39\n"),
        "开头、末尾都在"
    );
    assert!(!text.contains("chunk 20\n"), "中间丢了");
    assert!(
        text.contains("\n[... 8388608 characters omitted ...]\nchunk 24\n"),
        "丢了的补一行省略"
    );
    assert_eq!(ended.reported.chars, Some(text.chars().count() as u64));
    assert!(
        ended
            .reported
            .tail
            .expect("带着最后一段")
            .ends_with("yyy\n")
    );
}

/// 回报带的最后一段（施工 7-13）：不长的整份；长的取最后几个字，切在行首；后一半里没有换行的照字切；开头切在一个字中间的
/// 不出乱码。
#[test]
fn the_tail_is_the_last_lines() {
    use super::output::tail_of;
    assert_eq!(tail_of(b"a\nb\n", 10), "a\nb\n");
    assert_eq!(tail_of(b"line one\nline two\n", 12), "line two\n");
    assert_eq!(tail_of(b"abcdefghij", 4), "ghij");
    // 末尾的字节从「猫」的第二个字节起：照字取最后两个，坏掉的那一个不在里面。
    let cut = "猫狗".as_bytes()[1..].to_vec();
    assert_eq!(tail_of(&cut, 1), "狗");
}
