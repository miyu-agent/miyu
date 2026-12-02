//! 输入的清单（`internal/designs/02-内核.md` 第九节「不变量怎么查」）：会话的每一种输入一个名字。
//!
//! 从一条输入认出它是哪一种（[`InputKind::of`]），照输入和命令的每一种写，不用通配：以后加一种输入，
//! 这里编译不过，逼着把它加进清单；随机测试再查三百例里清单上的每一种都喂过，逼着把它加进生成器。

use super::*;

/// 名字和清单由这一张表生成，改不岔。
macro_rules! kinds {
    ($($(#[$doc:meta])* $kind:ident,)+) => {
        /// 输入的一种。
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub(super) enum InputKind {
            $($(#[$doc])* $kind,)+
        }

        impl InputKind {
            /// 清单上的每一种，照表里的先后。
            pub(super) const ALL: &'static [InputKind] = &[$(InputKind::$kind,)+];
        }
    };
}

kinds! {
    /// 发一条消息。
    Send,
    /// 急着插话。
    Urgent,
    /// 场所里旁听的（施工 O-13 上）。
    Overheard,
    /// 桥记的一条（施工 O-13 上）。
    Appended,
    /// 照记下的几条开一轮（施工 O-14 上）。
    Respond,
    /// 记几块事实，不开回合（施工 O-14 补）。
    Note,
    /// 打断，排着的接着发。
    Interrupt,
    /// 打断，排着的退回。
    TakeBack,
    /// 打断，排着的留着（施工 O-6）。
    Keep,
    /// 不打断，退回一条排着的（施工 Q-W）。
    Withdraw,
    /// 切权限级别。
    SetPermission,
    /// 改标题、置顶（施工 3-8 三补）。
    SetMeta,
    /// 换工作区（施工 9-7 上）。
    SetWorkspace,
    /// 改长期目标（施工 X-7）。
    Goal,
    /// 记下用了一个斜杠命令（施工 O-6）。
    Ran,
    /// 换模型（施工 8-10）。
    Configure,
    /// 回答确认。
    Decide,
    /// 回答一组题。
    Reply,
    /// 撤销。
    Revert,
    /// 恢复。
    Unrevert,
    /// 重做（施工 4-7 再补）。
    Redo,
    /// 手动压缩（施工 6-8）。
    Compact,
    /// 清空上下文（施工 6-8 补）。
    Clear,
    /// 清掉待办（施工 D-3 再补）。
    ClearTodos,
    EndDream,
    /// 子会话交来的回报（施工 7-2）。
    Report,
    /// 等的会话交来的「空了」（施工 C-6）。
    PeerIdle,
    /// 要一句回顾（施工 3-8 四补）。
    Recap,
    /// 辅助请求（回顾，施工 3-8 四补）发出去了、一段增量、说完了。
    AsideSent,
    AsideDelta,
    AsideEnded,
    /// 后台命令结束了（施工 7-2）。
    JobEnded,
    /// 有没有头订阅着（施工 7-2）。
    Watched,
    /// 等不到了：作废、不在了（施工 C-6）。
    WatchEnded,
    /// 替它看图回来了（施工 8-17）。
    Described,
    /// 落盘了。
    Stored,
    /// 环境变了。
    Environment,
    /// 模型的限额（施工 6-2 上）。
    Limits,
    /// 回合开始的挂接点跑完了。
    HooksDone,
    /// 请求发出去了。
    RequestSent,
    /// 模型的一段增量。
    ModelDelta,
    /// 模型说完了。
    ModelEnded,
    /// 工具执行完了。
    ToolDone,
    /// 工具执行中的输出。
    ToolProgress,
    /// 执行前的链判完了。
    ToolGuarded,
    /// 工具问人。
    ToolAsks,
    /// 要重启了。
    Restarting,
    /// 读回的日志（施工 6-9）。
    ReadBack,
    Reread,
    Recalled,
    /// 到点了：重试前等的那一会儿到了（施工 3-5 下）。
    Woke,
    /// 等确认到时了（施工 CD-1）。
    Expired,
    /// 脚本里的 `miyu call`：来了、链判完了、跑完了（施工 M-1）。
    Nested,
}

impl InputKind {
    /// 这条输入是哪一种。
    pub(super) fn of(input: &Input) -> InputKind {
        match input {
            Input::Command(received) => match &received.command {
                Command::Send {
                    venue: Some(venue), ..
                } if venue.ambient => InputKind::Overheard,
                Command::Send { urgent: false, .. } => InputKind::Send,
                // 随机测试不造人打的命令（施工 SH-1 上，场景测试测）、人敲 `/loop` 的第一次（施工 FX-14，`scenario/kickoff.rs`）：
                // 照发消息算。
                Command::Typed { .. } | Command::Shell { .. } | Command::Kickoff { .. } => {
                    InputKind::Send
                }
                Command::Send { urgent: true, .. } => InputKind::Urgent,
                Command::Interrupt {
                    queued: Queued::Send,
                } => InputKind::Interrupt,
                Command::Interrupt {
                    queued: Queued::Return,
                } => InputKind::TakeBack,
                Command::Interrupt {
                    queued: Queued::Keep,
                } => InputKind::Keep,
                Command::Withdraw { .. } => InputKind::Withdraw,
                Command::Respond { .. } => InputKind::Respond,
                Command::Note { .. } => InputKind::Note,
                Command::SetPermission { .. } => InputKind::SetPermission,
                // 人要求重起标题（施工 TT-1）不单列一种：随机测试的策略不起标题，它只会被拒，整轮怎么走在
                // `scenario/retitle.rs`。
                Command::SetMeta { .. } | Command::Retitle => InputKind::SetMeta,
                Command::SetWorkspace { .. } => InputKind::SetWorkspace,
                Command::Goal(_) => InputKind::Goal,
                Command::Ran { .. } => InputKind::Ran,
                Command::Append { .. } => InputKind::Appended,
                Command::Configure { .. }
                | Command::Recast { .. }
                | Command::SetEffort { .. }
                | Command::SetContext { .. }
                | Command::SetVision { .. }
                | Command::SetCompactionLine { .. }
                | Command::SetVoiceLimit { .. }
                | Command::SetSandbox { .. } => InputKind::Configure,
                Command::Answer {
                    answer: Answer::Approval { .. },
                    ..
                } => InputKind::Decide,
                Command::Answer {
                    answer: Answer::Questions(_),
                    ..
                } => InputKind::Reply,
                Command::Revert { .. } => InputKind::Revert,
                Command::Unrevert => InputKind::Unrevert,
                Command::Redo { .. } => InputKind::Redo,
                Command::Compact { .. } => InputKind::Compact,
                Command::Clear => InputKind::Clear,
                Command::ClearTodos => InputKind::ClearTodos,
                // 随机测试不造（施工 TW-1）：同清待办，不开回合、记一条。
                Command::SetState(_) => InputKind::ClearTodos,
                Command::Report(_) => InputKind::Report,
                Command::PeerIdle { .. } => InputKind::PeerIdle,
                Command::Recap => InputKind::Recap,
                Command::EndDream(_) => InputKind::EndDream,
            },
            Input::Nested(_) => InputKind::Nested,
            Input::Stored { .. } => InputKind::Stored,
            Input::Environment(_) => InputKind::Environment,
            Input::Limits(_) => InputKind::Limits,
            Input::TurnStartHooksDone { .. } => InputKind::HooksDone,
            Input::RequestSent { .. } => InputKind::RequestSent,
            Input::ModelDelta { .. } => InputKind::ModelDelta,
            Input::ModelEnded { .. } => InputKind::ModelEnded,
            Input::ToolDone { .. } | Input::ShellRan { .. } => InputKind::ToolDone,
            Input::ToolProgress { .. } => InputKind::ToolProgress,
            Input::ToolGuarded { .. } => InputKind::ToolGuarded,
            Input::ToolAsks { .. } => InputKind::ToolAsks,
            Input::Restarting { .. } => InputKind::Restarting,
            Input::ReadBack { .. } => InputKind::ReadBack,
            Input::Reread { .. } => InputKind::Reread,
            Input::Recalled { .. } => InputKind::Recalled,
            Input::Woke { .. } => InputKind::Woke,
            Input::ApprovalExpired { .. } => InputKind::Expired,
            // 随机测试不造驱动问的确认（施工 ACP-8，`tests/driver_ask.rs` 测）：照到时算。
            Input::DriverAsked(_) => InputKind::Expired,
            Input::JobEnded { .. } | Input::JobLines { .. } => InputKind::JobEnded,
            Input::Watched { .. } => InputKind::Watched,
            Input::WatchEnded { .. } => InputKind::WatchEnded,
            Input::AsideSent { .. } => InputKind::AsideSent,
            Input::AsideDelta { .. } => InputKind::AsideDelta,
            Input::AsideEnded { .. } => InputKind::AsideEnded,
            Input::Described { .. } => InputKind::Described,
        }
    }
}
