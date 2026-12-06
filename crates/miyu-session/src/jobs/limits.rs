//! 一条后台命令的上限（施工 7-12 下，照 Claude Code）：最多跑多久（`jobs.max_running`，`0` 是不限，出厂不限，施工 TO-1），输出
//! 最多多少字节（5 GB，不给改，丢掉的中间也算）。到了整组停掉，报 `timed_out`、`too_large`（`run.rs`）。盘上留多少另算
//! （施工 AUD-8，[`Kept`]）：开头、末尾留着，中间丢掉，一条最多占几十 MiB。

use std::time::Duration;

pub(crate) use super::spool::{KEPT, Kept};
use crate::config::TurnConfig;
use crate::settings::JobSettings;

/// 输出最多多少字节（照 Claude Code）。
pub(crate) const OUTPUT_LIMIT: u64 = 5 * 1024 * 1024 * 1024;

/// 一条后台命令的上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct JobLimits {
    /// 最多跑多久。
    pub(crate) running: Duration,
    /// 输出最多多少字节，丢掉的中间也算。
    pub(crate) output: u64,
    /// 盘上留多少（施工 AUD-8）。
    pub(crate) kept: Kept,
}

impl JobLimits {
    /// 照这一轮的配置 `config`。
    pub(crate) fn of(config: &TurnConfig) -> JobLimits {
        JobLimits {
            running: JobSettings::from(&config.resolved.values()).max_running,
            output: OUTPUT_LIMIT,
            kept: KEPT,
        }
    }
}
