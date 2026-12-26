//! 出厂的英文：组装器要的固定字、驱动的占位，资源目录里的真文件（施工 7-2 从 `mod.rs` 挪出来，加上回报的写法；驱动的占位
//! 3-9 四补挪来；别的 harness 发来的话的标签，施工 7-10）。

use miyu_assemble::{
    HarnessTexts, IdleTexts, JobTexts, PeerTexts, Recap, RestoredWrap, Texts, Title,
    TurnEndedTexts, Vision,
};
use miyu_drivers::{
    DriverTextSources, DriverTexts, ImageDescriptionSources, ImageNameSources, TextFileSources,
};
use miyu_kernel::template::Template;

/// 出厂的摘要指令（3-9 三补合并时从 `mod.rs` 挪来）：摘要请求的最后一块（施工 6-2 上）；正文接最后那一句（施工 6-8 拆开）。
pub const SUMMARIZE: &str = concat!(
    include_str!("../../../../resources/core/compaction/summarize-task.txt"),
    include_str!("../../../../resources/core/compaction/summarize-end.txt")
);

/// 子代理的场所说明（施工 7-5）：出厂的原文，子会话的 system 接在人设后面。
pub const VENUE: &str = include_str!("../../../../resources/core/jobs/subagent-venue.txt");

/// 核心的几行（施工 2-7 补）：出厂的两句，一行一句，system 的最后一块。探针的工具面不是空的，权限那一句也带。探针的存档是
/// 旧摆法的会话（施工 SF-1 以前造的）：本机文件的路径那一句的资源删了，这里照当时的原文写死，存档一个字节不变。
pub const LINES: &str = concat!(
    include_str!("../../../../resources/core/permission-rule.txt"),
    "Relative paths in links and embeds in a reply resolve against the session working directory.\n",
);

/// 出厂的英文，资源目录里的真文件。
pub(super) fn texts() -> Texts {
    // 压缩的几份字：`resources/core/compaction/` 下的同名文件。
    macro_rules! compaction {
        ($name:literal) => {
            include_str!(concat!("../../../../resources/core/compaction/", $name)).to_string()
        };
    }
    Texts {
        checkpoint_open: include_str!("../../../../resources/core/checkpoint-open.txt").to_string(),
        checkpoint_close: include_str!("../../../../resources/core/checkpoint-close.txt")
            .to_string(),
        checkpoint_end: include_str!("../../../../resources/core/checkpoint-end.txt").to_string(),
        restored: Some(RestoredWrap {
            open: Template::parse(include_str!(
                "../../../../resources/core/compaction/restored-open.txt"
            ))
            .expect("出厂的模板合写法"),
            close: compaction!("restored-close.txt"),
        }),
        turn_ended: TurnEndedTexts {
            interrupted: include_str!("../../../../resources/core/turn-ended/interrupted.txt")
                .to_string(),
            error: include_str!("../../../../resources/core/turn-ended/error.txt").to_string(),
            step_limit: include_str!("../../../../resources/core/turn-ended/step_limit.txt")
                .to_string(),
            aborted: include_str!("../../../../resources/core/turn-ended/aborted.txt").to_string(),
            restarted: include_str!("../../../../resources/core/turn-ended/restarted.txt")
                .to_string(),
        },
        summarize_task: compaction!("summarize-task.txt"),
        outline: Some(miyu_assemble::OutlineWrap {
            open: compaction!("outline-open.txt"),
            close: compaction!("outline-close.txt"),
            end: compaction!("outline-end.txt"),
            omitted: compaction!("outline-omitted.txt"),
        }),
        truncated: compaction!("truncated.txt"),
        summarize_system: compaction!("summarize-system.txt"),
        summarize_instructions: compaction!("summarize-instructions.txt"),
        summarize_end: compaction!("summarize-end.txt"),
        jobs: Some(job_texts()),
        schedule: None,
        harness: Some(HarnessTexts {
            open: Template::parse(include_str!(
                "../../../../resources/core/harness/message-open.txt"
            ))
            .expect("出厂的模板合写法"),
            close: include_str!("../../../../resources/core/harness/message-close.txt").to_string(),
        }),
        peers: Some(PeerTexts {
            open: Template::parse(include_str!(
                "../../../../resources/core/peers/message-open.txt"
            ))
            .expect("出厂的模板合写法"),
            close: include_str!("../../../../resources/core/peers/message-close.txt").to_string(),
            idle: Some(idle_texts()),
        }),
        recap: Some(recap()),
        title: Some(title()),
        vision: Some(vision()),
        group: None,
        forward: None,
        private_media: None,
    }
}

/// 群会话的字（施工 FT-1，`forged.rs` 用）：同 [`texts`]，带着群会话那一格：时区东八区，空的那一条照出厂的字，不出群聊近况。
/// 群里的人说的话渲染成一行一条。
pub fn group_texts() -> Texts {
    Texts {
        group: Some(miyu_assemble::GroupChat {
            offset: miyu_kernel::time::UtcOffset::from_minutes(480).expect("东八区在范围里"),
            no_text: include_str!("../../../../resources/core/venues/no-text.txt")
                .trim_end()
                .to_string(),
            recent: None,
            voice: None,
            poke: None,
        }),
        ..texts()
    }
}

/// 出厂的转述一张图的两份（施工 8-17），资源目录里的真文件。
pub fn vision() -> Vision {
    Vision {
        instruction: include_str!("../../../../resources/core/vision/instruction.txt").to_string(),
        question: include_str!("../../../../resources/core/vision/question.txt").to_string(),
    }
}

/// 出厂的起标题的字（施工 3-8 五补），资源目录里的真文件；数照 `miyu-policy` 的出厂数（`TITLE`）。
pub fn title() -> Title {
    Title {
        instruction: include_str!("../../../../resources/core/title/instruction.txt").to_string(),
        tokens: 1_024,
    }
}

/// 出厂的回顾的字（施工 3-8 四补），资源目录里的真文件；数照 `miyu-policy` 的出厂数（`RECAP`）。
pub fn recap() -> Recap {
    macro_rules! recap {
        ($name:literal) => {
            include_str!(concat!("../../../../resources/core/recap/", $name)).to_string()
        };
    }
    Recap {
        instruction: recap!("instruction.txt"),
        user: recap!("user.txt"),
        assistant: recap!("assistant.txt"),
        omitted: recap!("omitted.txt"),
        excerpted: recap!("excerpted.txt"),
        turns: 8,
        tokens: 8_192,
    }
}

/// 出厂的回报写法（施工 7-2），资源目录里的真文件。
fn job_texts() -> JobTexts {
    macro_rules! job {
        ($name:literal) => {
            include_str!(concat!("../../../../resources/core/jobs/", $name)).to_string()
        };
    }
    let template = |text: String| Template::parse(&text).expect("出厂的模板合写法");
    JobTexts {
        command_open: template(job!("command-open.txt")),
        command_exit: template(job!("command-exit.txt")),
        command_signal: template(job!("command-signal.txt")),
        command_duration: template(job!("command-duration.txt")),
        command_output: template(job!("command-output.txt")),
        command_close: job!("command-close.txt"),
        subagent_open: template(job!("subagent-open.txt")),
        subagent_person: job!("subagent-person.txt"),
        subagent_truncated: job!("subagent-truncated.txt"),
        subagent_silent: job!("subagent-silent.txt"),
        subagent_close: job!("subagent-close.txt"),
        stopped_by_user: job!("stopped-by-user.txt"),
        subagent_message_open: template(job!("subagent-message-open.txt")),
        subagent_message_close: job!("subagent-message-close.txt"),
        command_tail: job!("command-tail.txt"),
        command_tail_cut: template(job!("command-tail-cut.txt")),
        user_message_open: job!("user-message-open.txt"),
        user_message_close: job!("user-message-close.txt"),
        lines_open: template(job!("lines-open.txt")),
        lines_close: job!("lines-close.txt"),
        shell_open: template(job!("shell-open.txt")),
        shell_command: template(job!("shell-command.txt")),
        shell_close: job!("shell-close.txt"),
        subagent_running: template(job!("subagent-running.txt")),
        subagent_running_job: template(job!("subagent-running-job.txt")),
        subagent_none_running: job!("subagent-none-running.txt"),
    }
}

/// 出厂的驱动占位，从资源目录读（3-9 四补时从 `mod.rs` 挪来）。
pub(super) fn driver_texts() -> DriverTexts {
    DriverTexts::new(DriverTextSources {
        image_omitted: include_str!("../../../../resources/core/drivers/image-omitted.txt"),
        file_omitted: include_str!("../../../../resources/core/drivers/file-omitted.txt"),
        no_output: include_str!("../../../../resources/core/drivers/no-output.txt"),
        tool_attachments: include_str!("../../../../resources/core/drivers/tool-attachments.txt"),
        tool_attachments_only: include_str!(
            "../../../../resources/core/drivers/tool-attachments-only.txt"
        ),
        text_file: Some(TextFileSources {
            file_open: include_str!("../../../../resources/core/drivers/file-open.txt"),
            file_cut: include_str!("../../../../resources/core/drivers/file-cut.txt"),
            file_close: include_str!("../../../../resources/core/drivers/file-close.txt"),
        }),
        image_name: Some(ImageNameSources {
            image_open: include_str!("../../../../resources/core/drivers/image-open.txt"),
            image_close: include_str!("../../../../resources/core/drivers/image-close.txt"),
            image_omitted_named: include_str!(
                "../../../../resources/core/drivers/image-omitted-named.txt"
            ),
        }),
        image_description: Some(ImageDescriptionSources {
            image_description_open: include_str!(
                "../../../../resources/core/drivers/image-description-open.txt"
            ),
            image_description_open_named: include_str!(
                "../../../../resources/core/drivers/image-description-open-named.txt"
            ),
            image_description_close: include_str!(
                "../../../../resources/core/drivers/image-description-close.txt"
            ),
        }),
        attached_path: None,
        open_path: None,
        path_only: None,
        hosted_tool: None,
        blob_missing: None,
    })
    .expect("出厂的占位用得了")
}

/// 出厂的空了的通知（施工 C-6），资源目录里的真文件；作废那一句照出厂的 12 小时换好。
pub fn idle_texts() -> IdleTexts {
    let expired = Template::parse(include_str!(
        "../../../../resources/core/peers/idle-expired.txt"
    ))
    .expect("出厂的模板合写法");
    IdleTexts {
        open: Template::parse(include_str!(
            "../../../../resources/core/peers/idle-open.txt"
        ))
        .expect("出厂的模板合写法"),
        silent: include_str!("../../../../resources/core/peers/idle-silent.txt").to_string(),
        expired: expired
            .render(&std::collections::BTreeMap::from([("hours", "12")]))
            .expect("只要 hours"),
        gone: include_str!("../../../../resources/core/peers/idle-gone.txt").to_string(),
        close: include_str!("../../../../resources/core/peers/idle-close.txt").to_string(),
    }
}
