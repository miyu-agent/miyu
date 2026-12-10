//! 找会话（`internal/designs/07-存储.md` 第七节「会话按需载入」）：在跑的直接交回，没在跑的从磁盘载入（施工 7-8 从
//! `sessions.rs` 挪来：删会话要拿着表的锁找父会话）。载入以后在后台收掉派到一半的空子会话（`orphans.rs`）。整份日志只在
//! 载入时读一遍（施工 V-2 三补）：在哪干活交给载入顺手认，收空子会话不挡着载入；要不要收、哪些子会话记下了，也是载入
//! 顺手记下交回的（施工 V-37 上），收的时候不再另读一遍父会话的日志。

use std::sync::Arc;

use miyu_kernel::id::SessionId;
use miyu_session::{ForkedBase, Load, LoadError, Workplace, load_placed};
use miyu_store::log::OpenError;

use super::{Found, Open, Running, offset};
use crate::Core;
use crate::list::NO_CWD;
use crate::refusal::Refusal;
use crate::spawn;

impl Open {
    /// 找会话 `id`，表的锁在调的一方手里（[`super::Sessions::get`]）：在跑的直接交回；没在跑的从磁盘载入，载入以后在后台
    /// 收掉它派到一半的空子会话（施工 7-8，V-2 三补起不挡着载入；V-37 上起日志里派子代理的调用都记下了的不起这一趟）。
    /// 刚分叉出来的支线带着分叉读好的底子（`forked`，施工 V-39 下）交给载入；在跑的用不上，跟着放掉。
    pub(super) async fn found(
        &mut self,
        core: &Arc<Core>,
        id: &SessionId,
        forked: Option<ForkedBase>,
    ) -> Result<Found, Refusal> {
        if let Some(running) = self.running.get(id) {
            return Ok(Found {
                handle: running.handle.clone(),
                cwd: running.workspace.clone(),
            });
        }
        // 数据根下没有的是没有这个会话（施工 O-4 上）。
        if !super::stored(core, id).await {
            return Err(Refusal::NOT_FOUND);
        };
        // 照日志里最后一次记下的工作目录，都没有才退回 `~`（施工 4-9 再补三上）；加进来的目录照最后一次记下的（施工 5-10
        // 上）。施工 9-7 上起换工作区的事件也算。记下的是当时挑好的：太宽的照用（施工 9-7 补、5-14），落在数据根里的退回这个
        // 会话的默认工作区；什么都没记下的照 `~` 判。施工 V-2 三补起载入读日志时顺手认，不另读一遍。
        let picking = Arc::clone(core);
        let fallback = core.root.session_workspace(id);
        let pick = Box::new(move |last: Option<&str>| {
            super::pick(&picking, last.unwrap_or(NO_CWD), &fallback).cwd
        });
        // 关没关在沙盒里照日志第一条（施工 SU-4 中），软件包的端口照它裁（施工 SU-4 下）。
        let confined = super::confined_of(core, id).await;
        // 你写的提示词覆盖（施工 OV-1 中）。
        let resources = crate::presets::overrides::resources(core);
        // 装箱再等（施工 LW-21）：载入的 future 有二十几 KB，不装箱的话凡是等「找会话」的（几乎每个带会话的方法）都多装这么大。
        // 只在要从磁盘载入时装，在跑的会话照旧直接交回。
        let loaded = Box::pin(load_placed(Load {
            root: &core.root,
            personas: crate::personas::personas(core),
            resources: &resources,
            id: id.clone(),
            place: Workplace::Remembered {
                offset: offset(),
                pick,
            },
            models: &*core.models,
            tools: core.tools.clone(),
            home: core.home.as_deref(),
            sandbox: core.sandbox.helper(),
            sessions: Some(spawn::port(core)),
            packages: Some(crate::packages::port::port(core, confined)),
            schedules: Some(crate::schedules::port::port(core)),
            hooks: Some(crate::hooks::port(core)),
            jobs: &core.jobs,
            index: Some(core.index()),
            usage: core.ledger(),
            knowledge: Some(Arc::clone(&core.knowledge)),
            vectors: core.memory.vectors().cloned(),
            installed: Some(crate::packages::installed(core)),
            plugins: core.plugins.clone(),
            memory: Some(Arc::clone(&core.memory)),
            presets: Some(crate::presets::places(core)),
            configs: core.configs_of(),
            reread: Some(crate::config::handout::reread(core)),
            forked,
        }))
        .await;
        let (handle, placed) = match loaded {
            Ok(loaded) => loaded,
            Err(LoadError::Log(OpenError::Missing(_))) => return Err(Refusal::NOT_FOUND),
            Err(error) => {
                tracing::warn!(target: "miyu::endpoint", session = id.as_str(), error = %error, "load failed");
                // 读写出错的（打开文件数用光这类）不说成损坏（施工 YC-2）。
                return Err(Refusal::of_load(&error));
            }
        };
        // 表里记的照载入挑定的：载入交回来，不拿着表的锁去问 actor（它头一批要做的事可能也要表的锁）。
        let workspace = placed.environment.cwd;
        self.running.insert(
            id.clone(),
            Running {
                handle: handle.clone(),
                workspace: workspace.clone(),
                dirs: placed.environment.dirs,
            },
        );
        // 载入也是在内存里多开一个会话：内存紧的话先腾地方（施工 MEM-2），只叫一声，不拒。
        core.sessions.opened();
        if let Some(recorded) = placed.recorded {
            super::orphans::sweep_later(core, id.clone(), recorded);
        }
        Ok(Found {
            handle,
            cwd: workspace,
        })
    }
}
