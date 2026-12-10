//! 造会话交给 `miyu_session` 的那一份（施工 S-T 从 `Sessions::create` 挪出来）：造会话和 `session.tools` 预览新会话照同一份
//! 拼，预览的就是造出来会拿到的。先找好预设、人格（[`Setup::resolve`]），再借着它拼 [`Create`]（[`Setup::create`]）。

use std::sync::Arc;

use miyu_kernel::event::{Level, Permission};
use miyu_kernel::id::{CommandId, SessionId};
use miyu_policy::Profile;
use miyu_policy::memory::MemoryScope;
use miyu_session::Create;
use miyu_session::settings::ProfileSettings;

use super::opening::{Opening, profile_for};
use super::{environment, local};
use crate::Core;
use crate::personas;
use crate::presets;
use crate::refusal::Refusal;
use crate::settings::PermissionSettings;
use crate::spawn;

/// 找好了的几样。
pub(crate) struct Setup {
    pub(crate) id: SessionId,
    command: CommandId,
    workspace: String,
    dirs: Vec<String>,
    who: Opening,
    permission: Permission,
    profile: Profile,
    preset: Option<miyu_store::presets::Found>,
    persona: Option<miyu_store::personas::Found>,
    /// 资源目录：压着你写的提示词覆盖（施工 OV-1 中）。
    resources: miyu_store::resources::ResourceRoot,
}

impl Setup {
    /// 找预设（`who.preset`，没写的照默认预设，施工 P-2 上），再找人格（`persona` 照 [`personas::resolve`]），开局的级别、
    /// 「关于你」照会话实际干活的目录 `workspace` 的配置（带上信任着的项目配置）。
    pub(crate) async fn resolve(
        core: &Core,
        (id, command): (SessionId, CommandId),
        persona: Option<Option<&str>>,
        (workspace, dirs): (String, Vec<String>),
        who: Opening,
    ) -> Result<Setup, Refusal> {
        // 先对盘（施工 CR-1）：刚手改、监视还没交出去的，开局的级别、「关于你」也照新的。
        core.reread_config();
        let (resolved, _) = core.config().with_project(&workspace);
        let permission = PermissionSettings::from(&resolved.values());
        let profile = profile_for(
            ProfileSettings::from(&resolved.values()),
            who.venue.as_ref(),
            who.profile,
            !who.confined,
        );
        // 空的编号是明着无工具（施工 P-16 下，`presets::opening`）：不找预设。
        let preset = match who.preset.as_deref() {
            Some("") => None,
            wanted => Some(presets::resolve(core, wanted).await?),
        };
        let persona = personas::resolve(core, persona).await?;
        let resources = crate::presets::overrides::resources(core);
        Ok(Setup {
            resources,
            id,
            command,
            workspace,
            dirs,
            who,
            // A16 起本机、场所的新会话都从完全放开开局（施工 LV-1）；外部身份另关进自己的工作区（`confined`），不看级别。
            permission: Permission {
                level: Level::Full,
                read_only: permission.start_read_only,
            },
            profile,
            preset,
            persona,
        })
    }

    /// 交给 `miyu_session` 的那一份。预设只交一次：再拼一次的没有预设。
    pub(crate) fn create<'a>(&'a mut self, core: &'a Arc<Core>) -> Create<'a> {
        let who = &self.who;
        let persona = self.persona.as_ref();
        Create {
            root: &core.root,
            resources: &self.resources,
            id: self.id.clone(),
            persona: persona.map(|found| found.id.as_str()),
            persona_texts: persona.map(|found| found.texts.clone()).unwrap_or_default(),
            profile: self.profile.clone(),
            personas: personas::personas(core),
            memory_scope: who.memory.unwrap_or(MemoryScope::Persona),
            venue: who.venue.clone().unwrap_or_else(local),
            permission: self.permission.clone(),
            attended: who.attended,
            oneshot: who.oneshot,
            environment: environment(self.workspace.clone(), self.dirs.clone()),
            command: self.command.clone(),
            by: super::person(),
            models: &*core.models,
            tools: core.tools.clone(),
            home: core.home.as_deref(),
            sandbox: core.sandbox.helper(),
            lineage: None,
            sessions: Some(spawn::port(core)),
            packages: Some(crate::packages::port::port(core, who.confined)),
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
            configs: core.configs_of(),
            reread: Some(crate::config::handout::reread(core)),
            model: who.model.clone(),
            preset: self.preset.take().map(|found| presets::chosen(core, found)),
            no_tools: who.preset.as_deref() == Some(""),
            presets: Some(presets::places(core)),
            group: who.group,
            confined: who.confined,
            images: who.images,
            titles: who.titles,
            dream: None,
            origin: who.origin.clone(),
            voice_max_ms: who.voice_max_ms,
            unsandboxed: who.unsandboxed,
        }
    }
}
