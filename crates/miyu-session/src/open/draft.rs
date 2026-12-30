//! 造会话时拼快照的料（施工 CX-1 下从 `create` 挪出来）：造会话和 `session.context` 预览新会话（[`preview_context`]）走同一条
//! 路，预览的就是造出来的那一份。找技能、读知识库、读资源这些只读，不写盘。

use std::path::PathBuf;

use miyu_kernel::session::{Input, Session};
use miyu_models::provider::chat;
use miyu_policy::preset::{Chosen, ROLEPLAY};
use miyu_policy::steps::{StepLimits, Watched};
use miyu_store::blob::Blobs;

use super::face::{self, Opened};
use super::{Create, CreateError};
use crate::agents::Agents;
use crate::blocking::blocking;
use crate::config::Turning;
use crate::knowledge::listing;
use crate::port::ForSession;
use crate::snapshot::{Parts, driver_texts, laid};
use crate::{Context, SystemPart, skills};

/// 拼好的料，和造会话还要的几样：技能的文件夹（放开只读）、名字，回合开始再找技能用的。
pub(super) struct Drafted {
    pub(super) parts: Parts,
    pub(super) shelves: Vec<PathBuf>,
    pub(super) names: skills::Names,
    pub(super) watch: Option<skills::Watch>,
}

/// 照 `setup` 和拼好的工具面 `opened` 备料：工具面挪进料里，知识库查得到的那几个 `listed` 用来列那一块。
///
/// # Errors
///
/// 随核心附带的字读不出来。
pub(super) async fn draft(
    setup: &Create<'_>,
    opened: &Opened,
    (face, listed): (Vec<miyu_policy::ToolEntry>, Vec<crate::knowledge::Listed>),
    external: Vec<miyu_store::skills::External>,
) -> Result<Drafted, CreateError> {
    // 装了的功能（施工 F-3 上）：没交预设几层的（测试里造的）当都装着。
    let features = setup.presets.as_ref().map(|places| &places.features);
    let roleplay = features.is_none_or(|features| features.installed(ROLEPLAY));
    let preset = opened.preset.as_ref();
    // 技能照这一刻装了的软件包、数据根里的找（施工 X-10 上），配置开着时加别的目录 `external`（施工 PT-2 外），只要预设
    // 开着的（施工 X-11 上）：列进 system，文件夹放开只读。
    let watch = setup.installed.clone().map(|installed| skills::Watch {
        installed,
        root: setup.root.clone(),
        home: setup.home.map(std::path::Path::to_path_buf),
    });
    let (found, shelves, names) = match setup.installed.clone() {
        Some(installed) => {
            let root = setup.root.clone();
            let file = preset.map(|chosen| chosen.file.clone());
            blocking(move || {
                let found = skills::find(&installed(), &root, &external);
                let found = skills::opened(found, file.as_ref());
                let shelves = skills::shelves(&found);
                let names = skills::names(&found);
                (found, shelves, names)
            })
            .await
        }
        None => (Vec::new(), Vec::new(), skills::Names::new()),
    };
    // 扩展这时说过要放在 system 尾部的（施工 X-20），MCP 服务这时的说明（施工 X-39）。
    let asked = setup
        .hooks
        .as_ref()
        .map(|port| port.appended(setup.id.as_str()))
        .unwrap_or_default();
    let appended = crate::appended::resolve(
        &opened.edition.catalog,
        &face,
        (&Default::default(), &asked),
        true,
    );
    // 工具面上有知识库那两件的，system 里列出她查得到的库（施工 K-1 补）。
    let shelved = face.iter().any(|tool| tool.name == miyu_tool::KB_SEARCH);
    let resources = setup.resources.clone();
    let profile = setup.profile.clone();
    let parts = Parts {
        name: setup.persona.map(str::to_string),
        texts: setup.persona_texts.clone(),
        attended: setup.attended,
        face,
        memory: Some(opened.scope.as_str().to_string()),
        child: setup.lineage.is_some(),
        preset: preset.map(Chosen::pin),
        roleplay,
        group: setup
            .group
            .as_ref()
            .map(|group| (setup.environment.offset.minutes(), group.recent)),
        foreground: Agents::foreground(preset.map(|chosen| &chosen.file)),
        show_hint: opened.show_hint,
        knowledge: None,
        skills: Default::default(),
        profile: None,
        project: None,
        appended,
        // 顾问会话也是裸的（施工 ADV-1），system 造好以后换成顾问那一份（`open.rs`）。
        bare: setup.dream.is_some() || crate::advising(setup.origin.as_deref()),
        plugin_tools: Vec::new(),
        // 这一轮的话从哪来只给本机会话（施工 VN-1）：场所会话的桥自己写了场所。
        local: setup.venue.as_str() == crate::agents::LOCAL,
        // 子代理照出厂的，主会话照有没有人看着、预设写的（施工 AE-1）。
        steps: StepLimits::of(
            match setup.lineage {
                Some(_) => Watched::Subagent,
                None => Watched::of(setup.attended),
            },
            preset.and_then(|chosen| chosen.file.unattended_steps),
        ),
        search: None,
        // 新会话用现在的摆法（施工 SF-1）。
        layout: miyu_policy::LAYOUT,
    };
    let search = preset.is_some_and(|chosen| chosen.file.search_skills());
    let parts = blocking(move || -> Result<Parts, CreateError> {
        let skills = skills::catalog(&resources, &parts.face, &found, search)
            .map_err(CreateError::Shipped)?;
        let knowledge = shelved
            .then(|| listing(&resources, &listed))
            .transpose()
            .map_err(CreateError::Shipped)?
            .flatten();
        // 「用户身份」（施工 ENV-1，`env-profile`）关了、`env` 包没装的不拼「关于你」那一块。
        let profile = match miyu_policy::shown::Shown::of(parts.preset.as_ref()).profile {
            true => profile.block(&resources.profile().map_err(CreateError::Shipped)?),
            false => None,
        };
        Ok(Parts {
            skills,
            knowledge,
            profile,
            ..parts
        })
    })
    .await?;
    Ok(Drafted {
        parts,
        shelves,
        names,
        watch,
    })
}

/// 照 `setup` 造出来的会话这时的上下文一块块的（施工 CX-1 下，`session.context` 不写会话的）：只拼不造，什么都不写。窗口、
/// 压缩线照它会用的模型，先等模型目录读完；没有对话，用量全是估的。
///
/// # Errors
///
/// 同造会话：人格、随核心附带的字读不出来，策略造不出来。
pub async fn preview_context(setup: Create<'_>) -> Result<Context, CreateError> {
    previewed(setup, true).await
}

/// 同 [`preview_context`]，只是不接模型（施工 PR-12，列预设时估 token 用）：不等模型目录读完，没有限额，窗口、压缩线都是空的。
/// system、工具照字估、不看模型，这几块和 [`preview_context`] 的一样。核心刚起来、目录还在后台读（忙的机器上要一两分钟）的
/// 时候，原来列预设要等它读完。
///
/// # Errors
///
/// 同 [`preview_context`]。
pub async fn preview_parts(setup: Create<'_>) -> Result<Context, CreateError> {
    previewed(setup, false).await
}

/// [`preview_context`]、[`preview_parts`] 的身子：`modeled` 是接不接模型。
async fn previewed(setup: Create<'_>, modeled: bool) -> Result<Context, CreateError> {
    let config = Turning::start(
        setup.configs.clone(),
        setup.reread.clone(),
        setup.environment.cwd.clone(),
    )
    .await;
    let values = config.current().resolved.values();
    let mut opened = face::open(&setup, &values).await;
    let taken = (
        std::mem::take(&mut opened.face),
        std::mem::take(&mut opened.listed),
    );
    let external = miyu_store::skills::external::of(&values, setup.home);
    let drafted = draft(&setup, &opened, taken, external).await?;
    let resources = setup.resources.clone();
    let no_tools = setup.no_tools;
    // 压缩线照造会话时的配置（施工 CT-1，同 `open.rs`）。
    let line = crate::settings::CompactionSettings::from(&values).line_for(None);
    let (snapshot, layout, policy, texts) = blocking(move || {
        let (snapshot, layout) = laid(&resources, drafted.parts).map_err(CreateError::Persona)?;
        let mut snapshot = snapshot.with_line(Some(line));
        snapshot.no_tools = no_tools;
        let policy = snapshot.policy().map_err(CreateError::Policy)?;
        let texts = driver_texts(&snapshot, &resources).map_err(CreateError::Policy)?;
        Ok::<_, CreateError>((snapshot, layout, policy, texts))
    })
    .await?;
    let reference = setup.model.clone().or_else(|| chat(&values));
    // 窗口、压缩线照会用的模型；只要各块的不接，不等目录（施工 PR-12）。
    let limits = match modeled {
        true => {
            setup.models.ready().await;
            let model = setup.models.port(ForSession {
                id: setup.id.clone(),
                seed: setup.id.clone(),
                config: std::sync::Arc::clone(config.current()),
                texts,
                blobs: Blobs::new(setup.root.blobs()),
                reference: reference.clone(),
                sent: None,
                effort: None,
                context: None,
                vision: None,
            });
            let mut limits = model.limits();
            crate::snapshot::stamp_preset(&mut limits, snapshot.preset.as_ref());
            Some(limits)
        }
        false => None,
    };
    let created = miyu_kernel::event::SessionCreated {
        model: reference,
        ..snapshot.session_created(setup.venue.clone(), setup.permission)
    };
    // 新会话第一个边界上会带的常量事实（施工 SF-1）：核心的几行、几段说明原来在 system 里，挪成事实以后照样算进来，
    // 列预设时估的、上下文明细里的不因为挪了位置变少。
    let statics: Vec<_> = policy
        .facts
        .statics()
        .into_iter()
        .map(|fact| {
            let said = miyu_kernel::session::Said::Fact {
                module: None,
                kind: fact.kind,
            };
            (said, miyu_kernel::estimate::text(&fact.text))
        })
        .collect();
    let (mut session, _) = Session::create(
        setup.id.clone(),
        setup.command.clone(),
        setup.by.clone(),
        crate::clock::Clock::default().now(),
        created,
        policy,
        setup.environment.clone(),
    );
    if let Some(limits) = limits {
        session.handle(Input::Limits(limits));
    }
    let mut breakdown = session.breakdown();
    // 用量也照带上它们算：不然各块照「用量 / 估的和」摊的时候整体缩了，和真会话第一轮开头对不上。
    let extra: u64 = statics.iter().map(|(_, tokens)| tokens).sum();
    breakdown.used = breakdown.used.map(|used| used.saturating_add(extra));
    breakdown.said.extend(statics);
    let system = match layout {
        Some(layout) => crate::snapshot::pieces(&layout, breakdown.system),
        None => vec![(SystemPart::Other, breakdown.system)],
    };
    let offered = snapshot.sent_names();
    Ok(Context {
        breakdown,
        system,
        offered,
    })
}
