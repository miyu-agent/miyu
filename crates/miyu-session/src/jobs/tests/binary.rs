//! 后台命令的输出是二进制的（施工 SH-5，`internal/blueprint/session/tools.md`「后台命令」）：回报不带最后一段，照「有多少字、
//! 用 `jobs output` 读」那一句说，乱码字不进回报；最后一段是文本的，前面夹过二进制也照旧带上。自己退出的、停掉的一样。

use super::*;

/// 照一个简单的线性同余造 `len` 个看着随机的字节，再照 `shell/background.rs` 那样有损解成字（写盘的就是这个样子）。
fn garbage(seed: u32, len: usize) -> String {
    let mut state = seed;
    let bytes: Vec<u8> = (0..len)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// 起一条输出照 `pieces` 一段段交的命令，交回它和它的进程。
fn started(jobs: &SessionJobs, pieces: Vec<String>) -> (JobId, Arc<Held>) {
    let held = Held::new(&[]);
    let mut background = held.background();
    background.output = Box::new(pieces.into_iter());
    let job = jobs
        .port(call(), cause(), roomy())
        .start(background)
        .unwrap();
    landed(jobs, call());
    (job, held)
}

#[tokio::test]
async fn a_binary_output_is_reported_without_its_tail() {
    let scratch = Scratch::new();
    let table = Arc::new(Jobs::new());
    let (jobs, mut back) = session(&scratch, &table, 0);
    let bytes = garbage(5, 3000);
    let (_, held) = started(&jobs, vec![bytes.clone()]);
    held.end(Exit::Code(0));
    let ended = next_end(&mut back).await;
    assert_eq!(ended.reported.tail, None, "乱码字不进回报");
    assert_eq!(
        ended.reported.chars,
        Some(bytes.chars().count() as u64),
        "字数照旧，回报照它说怎么读"
    );
    assert!(ended.reported.output.is_some(), "整份照旧存下");
}

#[tokio::test]
async fn a_text_tail_after_a_binary_blob_is_kept() {
    let scratch = Scratch::new();
    let table = Arc::new(Jobs::new());
    let (jobs, mut back) = session(&scratch, &table, 0);
    let end = "\x1b[32mdone\x1b[0m\t完成 🎉\r50%\n".repeat(200);
    let (_, held) = started(
        &jobs,
        vec!["start\n".to_string(), garbage(9, 4000), end.clone()],
    );
    held.end(Exit::Code(0));
    let ended = next_end(&mut back).await;
    let tail = ended.reported.tail.expect("最后一段是文本，照旧带上");
    assert!(end.ends_with(&tail), "一个字不改：{tail:?}");
}

#[tokio::test]
async fn a_stopped_binary_job_is_reported_without_its_tail() {
    let scratch = Scratch::new();
    let table = Arc::new(Jobs::new());
    let (jobs, _back) = session(&scratch, &table, 0);
    let bytes = garbage(3, 3000);
    let (job, _held) = started(&jobs, vec![bytes.clone()]);
    until_written(&scratch.output(1), &bytes).await;
    let stopped = jobs.stop_command(job, who()).await.expect("在跑，停得了");
    assert_eq!(stopped.reported.tail, None);
    assert_eq!(stopped.reported.chars, Some(bytes.chars().count() as u64));
}
