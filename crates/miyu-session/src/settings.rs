//! 会话这一块的配置项（`internal/blueprint/compaction.md` 第十五条第 7 条，施工 6-11 上）：提前压好 `compaction.prepare`；压缩
//! 触发线 `compaction.line`（施工 CT-1，第二条第 2 条）。
//!
//! 会话 actor 在回合开始冻结这一轮的配置时读它们（`actor/model.rs` 的 `turn_start`），跟着 `TurnStartHooksDone` 交给内核：
//! 下一轮生效。不开回合的手动压缩照上一轮的。
//!
//! 抽取的三项（施工 R-6 上，`memory.md` 第六条）：闲多久、攒几轮、照哪个模型。会话 actor 从忙到闲起闹钟时照这一轮的配置读。
//! 合并的两项（施工 R-7 上，第七条）：多久合一次、攒几个会话；抽取记下以后照那一轮的配置读。
//! 「AI 怎么认识你」的两项（施工 P-9 端点声明，R-6 再修挪到这里，同一份）：造会话时端点照它拼「关于你」；抽取、合并照这一轮的
//! 配置读称呼，写人。
//! 核心替人格记忆这个内置包声明（施工 F-4，设计 `30-插件框架.md` 第七节）：挂在「软件包」那一页、`base-memory` 那一组（组的编号是包编号，施工 PN-3）；包没装的照样
//! 认，设置页不画（`miyu-core` 的 `settings::Packaged`）。
//! 展示的一项（施工 D-5 补二）：system 里带不带 show 的那一句，同样核心替基础系统声明，造会话时读。
//! 等人确认等多久（施工 CD-1）：回合开始照这一轮的配置交给内核，下一轮生效。受保护的命令那五项开关（施工 HZ-1）施工 SEC-8
//! 随问人的高危命令去掉了（设计 `11-权限与沙盒.md` 的 A19）；施工 HZ-3 起认毁灭性命令、直接拒的那一步也整个去掉了（A21），
//! 没有任何跟它有关的配置项。

use std::time::Duration;

miyu_config::settings! {
    /// 展示（施工 D-5 补二，项目主人 2026-10-24 定）：核心替包 `base-show` 声明，挂在「软件包」那一页、那个包的一组（施工 PN-3）。造会话时
    /// 读一次钉进快照（`miyu_policy::Snapshot::no_show_hint`），新会话生效：会话中途改了 system 不变，前缀稳定。
    pub struct ShowSettings in "show" {
        /// system 里带 show 的那一句（`show/system.txt`）：做出来、拿到的图、网页、文档、音视频用 `show` 交给人看。工具面上
        /// 有 `show` 的才带。
        system_hint: bool = true {
            kind: bool,
            layers: [System],
            applies: new_session,
            ui: { page: "packages", group: "base-show", package: "base-show", control: toggle },
        },
    }
}

miyu_config::settings! {
    /// 压缩的配置。
    pub struct CompactionSettings in "compaction" {
        /// 自动压缩（施工 AC-1）：到线自动压缩、提前压好、供应商报超长以后压了重发、换人格或预设时的
        /// 隐式压缩，一起开、一起关。关掉以后这些都不做，手动压缩（`/compact`、`miyu compact`）照常；超出窗口的请求照发，
        /// 供应商报了超长就如实报错。留给在核心外面自己压缩的（例如 billion-context）。
        auto: bool = true {
            kind: bool,
            layers: [System],
            applies: next_turn,
            ui: { page: "advanced", group: "compaction", control: toggle },
        },
        /// 压缩触发线（施工 CT-1，2026-11-12 项目主人定）：上下文用到窗口的百分之几时自动压缩。压缩线照旧和「窗口 − 输出预留
        /// − 余量」取小的（`compaction.md` 第二条第 2 条）：20 万窗口调到 85 以上不起作用，百万窗口才到得了 95。回合开始照它换
        /// 策略快照里的数，会话钉了的照会话的。
        line: i64 = 85 {
            kind: int [20, 95],
            layers: [System],
            applies: next_turn,
            ui: { page: "advanced", group: "compaction", control: number },
        },
        /// 提前压好：用量快到压缩线时在后台先把旧的那一段压好，到线直接换上，不用停下来等摘要。关了照到线再压。
        prepare: bool = true {
            kind: bool,
            layers: [System],
            applies: next_turn,
            ui: { page: "advanced", group: "compaction", control: toggle },
        },
    }
}

miyu_config::settings! {
    /// 后台命令的配置（施工 7-12 下）：派活时照这一轮的配置读，下一轮生效。
    pub struct JobSettings in "jobs" {
        /// 后台命令最多跑多久，到了整组停掉。`0` 是不限，出厂就是 `0`（施工 TO-1，2026-12-07 项目主人定：装系统、编译这种长活
        /// 不该被杀；原来照 Claude Code 默认 30 分钟、最多 2 小时）。设了的最长一周。
        max_running: Duration = "0" {
            kind: duration [0, 604800],
            layers: [System],
            applies: next_turn,
            ui: { page: "general", group: "sessions", control: text },
        },
    }
}

miyu_config::settings! {
    /// 记忆抽取、合并的配置（施工 R-6 上、R-7 上）。
    pub struct MemorySettings in "memory" {
        /// 会话闲了多久才抽新的一段：短于常见的缓存寿命。
        extract_idle: Duration = "30m" {
            kind: duration [60, 3600],
            layers: [System],
            applies: next_turn,
            ui: { page: "packages", group: "base-memory", package: "base-memory", control: text },
        },
        /// 上次抽到以后至少有几轮她答了话才抽。
        extract_turns: i64 = 2 {
            kind: int [1, 100],
            layers: [System],
            applies: next_turn,
            ui: { page: "packages", group: "base-memory", package: "base-memory", control: number },
        },
        /// 一直不闲的会话（施工 E-5）：上次抽以后结束了这么多轮就不等闲、在后台抽。
        extract_max_turns: i64 = 20 {
            kind: int [2, 500],
            layers: [System],
            applies: next_turn,
            ui: { page: "packages", group: "base-memory", package: "base-memory", control: number },
        },
        /// 一直不闲的会话（施工 E-5）：最早没抽的那一轮结束了这么久就不等闲、在后台抽。
        extract_max_wait: Duration = "1h" {
            kind: duration [600, 86400],
            layers: [System],
            applies: next_turn,
            ui: { page: "packages", group: "base-memory", package: "base-memory", control: text },
        },
        /// 离上次合并至少多久才再合（施工 R-7 上；施工 E-9 起后台整理只看它，不再看抽过几个会话）。
        merge_every: Duration = "16h" {
            kind: duration [3600, 2592000],
            layers: [System],
            applies: next_turn,
            ui: { page: "packages", group: "base-memory", package: "base-memory", control: text },
        },
        /// 每一间留最近几趟整理会话（施工 D-1 下，设计 41 DS9）：一趟跑完删多的，`0` 是跑完就删。
        dream_keep: i64 = 20 {
            kind: int [0, 1000],
            layers: [System],
            applies: next_turn,
            ui: { page: "packages", group: "base-memory", package: "base-memory", control: number },
        },
    }
}

miyu_config::settings! {
    /// 「AI 怎么认识你」（施工 P-9，2026-10-13 项目主人定：两项，称呼和更多描述；P-9 补 2026-10-16 加回复语言，2026-10-17 项目主人定排第一；和称呼一样标常用，头把常用项排在组里前面）：写在配置里，新会话生效；设置页单独一页「用户」（P-9 再补，2026-10-16 项目主人定）。造会话时
    /// 照模板拼进 system（`miyu_policy::Profile`）；本机开的会话带，场所会话照桥交的 `profile`。抽取、合并照它写人（施工 R-6 再修，
    /// 从端点挪到这里：会话这一层要读）。
    pub struct ProfileSettings in "profile" {
        /// 希望她默认用哪种语言回（施工 P-9 补，2026-10-16 项目主人定）：可以空；设置页是下拉加「其他」手写，下拉里的建议值
        /// 在字表里（`suggestions`）。
        preferred_reply_language: Option<String> = none {
            kind: text [64],
            layers: [System],
            applies: new_session,
            ui: { page: "user", group: "profile", common: true, control: combo },
        },
        /// AI 怎么称呼你。
        name: Option<String> = none {
            kind: text [64],
            layers: [System],
            applies: new_session,
            ui: { page: "user", group: "profile", common: true, control: text },
        },
        /// 更多描述：可以空。
        about: Option<String> = none {
            kind: lines [2000],
            layers: [System],
            applies: new_session,
            ui: { page: "user", group: "profile", control: textarea },
        },
    }
}

miyu_config::settings! {
    /// 确认（施工 CD-1）：设置页「高级」那一页「权限」那一组（施工 UX-2：原来单独一页「隐私与安全」，只剩这一项，2026-12-05 项目主人定挪到「高级」）。
    pub struct ConfirmSettings in "permission.confirm" {
        /// 等人确认等多久，秒（施工 CD-1，2026-11-12 项目主人定）：所有「允许/拒绝」的确认（权限策略、扩展守卫问的）到时没人
        /// 确认，内核替人拒绝，她换别的办法往下走，自己跑的时候不会卡住；她的提问（`ask_user`）不算。`0` 是一直等，出厂就是 `0`（施工 TO-1，
        /// 2026-12-07 项目主人定：不要妨碍人正常使用的超时；原来 300）。回合开始照它交给内核（`TurnStartHooksDone` 的 `confirm_ms`）。
        timeout: i64 = 0 {
            kind: int [0, 86400],
            layers: [System],
            applies: next_turn,
            ui: { page: "advanced", group: "permission", control: number },
        },
    }
}

impl CompactionSettings {
    /// 这一轮该用的压缩触发线，窗口的百分之几（施工 CT-1）：会话钉的 `pinned`，没钉的照配置的。
    pub(crate) fn line_for(&self, pinned: Option<u64>) -> u64 {
        pinned.unwrap_or_else(|| u64::try_from(self.line).unwrap_or(miyu_policy::LINE_PERCENT))
    }

    /// `compaction.line` 能写的范围（施工 CT-1）：照这一项声明的，协议上钉会话的 `compaction_line` 照它查，不另抄一份。
    ///
    /// # Panics
    ///
    /// 实际不会：这一项照声明是整数。
    pub fn line_range() -> std::ops::RangeInclusive<u64> {
        let item = Self::ITEMS
            .iter()
            .find(|item| item.key == "compaction.line")
            .expect("声明里有这一项");
        match item.kind {
            miyu_config::Kind::Int { min, max } => {
                u64::try_from(min).unwrap_or(0)..=u64::try_from(max).unwrap_or(0)
            }
            _ => panic!("compaction.line 是整数"),
        }
    }
}

impl ConfirmSettings {
    /// 这一轮等人确认最多等多少毫秒（施工 CD-1）：`0` 是一直等，没有。
    pub(crate) fn wait_ms(&self) -> Option<u64> {
        u64::try_from(self.timeout)
            .ok()
            .filter(|seconds| *seconds > 0)
            .map(|seconds| seconds.saturating_mul(1000))
    }
}

#[cfg(test)]
mod tests;
