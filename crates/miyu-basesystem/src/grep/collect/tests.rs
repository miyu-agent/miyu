use grep_regex::RegexMatcher;
use grep_searcher::{BinaryDetection, SearcherBuilder, Sink, SinkContext, SinkMatch};

use super::{Collect, Quota};
use crate::grep::search::Line;

/// 不限的额度。
fn plenty(skip: usize) -> Quota {
    Quota {
        skip,
        matches: usize::MAX,
        room: usize::MAX,
    }
}

/// 照这里的办法收：`passthru` 的同 `search.rs` 的 `line_by_line_searcher`，不然同 `context_searcher`（库自己带前后行）。
fn collected_by(
    passthru: bool,
    text: &str,
    pattern: &str,
    quota: Quota,
    before: usize,
    after: usize,
) -> Collect {
    let matcher = RegexMatcher::new(pattern).expect("正则写得对");
    let mut builder = SearcherBuilder::new();
    builder
        .binary_detection(BinaryDetection::quit(b'\x00'))
        .line_number(true);
    if passthru {
        builder.passthru(true);
    } else {
        builder.before_context(before).after_context(after);
    }
    let mut sink = Collect::new(quota, before, after);
    builder
        .build()
        .search_slice(&matcher, text.as_bytes(), &mut sink)
        .expect("搜得了");
    sink
}

/// 库自己带前后行时交来的每一行：行号和是不是匹配。拿来对照。
#[derive(Default)]
struct Plain(Vec<(u64, bool)>);

impl Sink for Plain {
    type Error = std::io::Error;

    fn matched(
        &mut self,
        _: &grep_searcher::Searcher,
        found: &SinkMatch<'_>,
    ) -> Result<bool, std::io::Error> {
        let first = found.line_number().unwrap_or(0);
        for (at, _) in (first..).zip(found.lines()) {
            self.0.push((at, true));
        }
        Ok(true)
    }

    fn context(
        &mut self,
        _: &grep_searcher::Searcher,
        context: &SinkContext<'_>,
    ) -> Result<bool, std::io::Error> {
        self.0.push((context.line_number().unwrap_or(0), false));
        Ok(true)
    }
}

/// 一行一行交、自己数前后行：最费的那一种，下面几条都照它测。
fn collected(text: &str, pattern: &str, quota: Quota, before: usize, after: usize) -> Collect {
    collected_by(true, text, pattern, quota, before, after)
}

fn by_the_library(text: &str, pattern: &str, before: usize, after: usize) -> Vec<(u64, bool)> {
    let matcher = RegexMatcher::new(pattern).expect("正则写得对");
    let mut sink = Plain::default();
    SearcherBuilder::new()
        .line_number(true)
        .before_context(before)
        .after_context(after)
        .build()
        .search_slice(&matcher, text.as_bytes(), &mut sink)
        .expect("搜得了");
    sink.0
}

fn numbers(lines: &[Line]) -> Vec<(u64, bool)> {
    lines
        .iter()
        .map(|line| (line.number, line.matched))
        .collect()
}

/// 定下的伪随机：一行是不是 `x`。
fn sample(seed: u64, count: usize) -> String {
    let mut state = seed;
    (0..count)
        .map(|k| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            if (state >> 33).is_multiple_of(7) {
                "x\n".to_string()
            } else {
                format!("line {k}\n")
            }
        })
        .collect()
}

#[test]
fn counting_context_itself_gives_what_the_library_gives_when_nothing_is_left_out() {
    for seed in 0..40 {
        let text = sample(seed, 60);
        for (before, after) in [(0, 0), (0, 2), (1, 0), (2, 1), (3, 3), (0, 9), (9, 0)] {
            for passthru in [false, true] {
                let ours = collected_by(passthru, &text, "^x$", plenty(0), before, after);
                assert_eq!(
                    numbers(&ours.lines),
                    by_the_library(&text, "^x$", before, after),
                    "种子 {seed}，前 {before} 后 {after}，passthru {passthru}"
                );
                assert!(!ours.cut);
            }
        }
    }
}

#[test]
fn context_lines_count_toward_the_room_and_stop_the_search() {
    // 一万行，中间一处匹配，前后各要一万行：只收到地方满了为止。
    let text: String = (1..=10_000)
        .map(|k| {
            if k == 5000 {
                "hit\n".to_string()
            } else {
                format!("{k:063}\n")
            }
        })
        .collect();
    let quota = Quota {
        skip: 0,
        matches: 2,
        room: 4096,
    };
    for passthru in [false, true] {
        let sink = collected_by(passthru, &text, "hit", quota, 10_000, 10_000);
        let bytes: usize = sink.lines.iter().map(|line| line.text.len() + 1).sum();
        assert!(bytes <= 4096, "收了 {bytes} 字节");
        assert!(sink.cut);
        assert_eq!(sink.matches, 1);
        // 前文留离它最近的几行，后文从它下一行接着。
        let at = sink
            .lines
            .iter()
            .position(|line| line.matched)
            .expect("有匹配");
        assert_eq!(sink.lines[at].number, 5000);
        assert_eq!(sink.lines[at - 1].number, 4999);
        assert_eq!(sink.lines[at + 1].number, 5001);
    }
}

#[test]
fn skipped_matches_are_counted_not_kept_but_their_lines_can_lead_into_the_next() {
    let text = "a\nx 1\nb\nc\nx 2\nd\n";
    for passthru in [false, true] {
        let sink = collected_by(passthru, text, "x", plenty(1), 2, 1);
        assert_eq!(sink.skipped, 1);
        assert_eq!(sink.matches, 1);
        // 第 3、4 行是第二处的前文；跳过的第 2 行不留。
        assert_eq!(
            numbers(&sink.lines),
            [(3, false), (4, false), (5, true), (6, false)]
        );
    }
}

#[test]
fn it_stops_at_one_past_the_page() {
    let text = "x\nx\nx\nx\n";
    let quota = Quota {
        skip: 1,
        matches: 2,
        room: usize::MAX,
    };
    let sink = collected(text, "x", quota, 0, 0);
    assert_eq!(sink.skipped, 1);
    assert_eq!(numbers(&sink.lines), [(2, true), (3, true)]);
    assert_eq!(sink.left().matches, 0);
}
