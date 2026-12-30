//! 拼策略快照（施工 3-6 上起在 `open.rs`，施工 P-1 再补挪出来：换快照也照它拼）：人格的字照几层叠好的，接上随核心附带的
//! 字、工具面、记忆的范围；子会话接场所说明，群会话接格式说明（施工 O-13 中）；再接「关于你」（施工 P-9）；最后是核心的几行和风格锁
//! （`internal/designs/26-提示词.md` 第四节）。核心的几行里本机是什么系统照 [`miyu_store::env::os_name`] 写（施工 2-7 再补）。

use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use miyu_drivers::{BlobMissingSources, DriverTexts};
use miyu_policy::steps::StepLimits;
use miyu_policy::{BuildError, PersonaTexts, PresetPin, SearchPin, Snapshot, ToolEntry, compose};
use miyu_store::resources::{ResourceRoot, SourceError};

use crate::{SystemPart, TARGET};

/// system 一块块在哪（施工 CX-1 下）：照拼的先后，每块是它在 system 里的字节范围，连着它前面那个空行；连起来正好是整段。
pub(crate) type Layout = Vec<(SystemPart, Range<usize>)>;

/// 拼一份快照的料：人格的编号和叠好的字、有没有人能确认、工具面、记忆的范围（快照里那一格的原样，没有的是没有），是不是
/// 子会话，预设（施工 P-2 中，快照里那一格的原样；工具面、记忆的范围已经照它筛过），人设遵循提醒装了没有（施工 F-3 上：没装的不带提醒短语、
/// 风格锁），群会话钉下的时区（施工 O-13 中：比 UTC 早多少分钟；不是群会话的没有）。
pub(crate) struct Parts {
    pub(crate) name: Option<String>,
    pub(crate) texts: PersonaTexts,
    pub(crate) attended: bool,
    pub(crate) face: Vec<ToolEntry>,
    pub(crate) memory: Option<String>,
    pub(crate) child: bool,
    pub(crate) preset: Option<PresetPin>,
    pub(crate) roleplay: bool,
    /// 群会话：造会话时的时区（比 UTC 早多少分钟）、群聊近况最多带几条（施工 O-13 再补，没有的只照字节预算）。
    pub(crate) group: Option<(i32, Option<u64>)>,
    /// 后台运行关着（施工 T-1 上，[`crate::agents::Agents::foreground`]）。
    pub(crate) foreground: bool,
    /// show 的那一句开着（施工 D-5 补二，配置 `show.system_hint`）：造会话时照配置，重拼照旧快照钉下的。
    pub(crate) show_hint: bool,
    /// 她查得到的知识库那一块（施工 K-1 补，[`crate::knowledge::listing`]）：工具面上有知识库那两件的才有。
    pub(crate) knowledge: Option<String>,
    /// 她用得上的技能那一块（施工 X-10 上，[`crate::skills::catalog`]）：工具面上有 `read` 的才有；换人格时照旧快照的。
    pub(crate) skills: crate::skills::Listing,
    /// 「关于你」那一块（施工 P-9，`miyu_policy::Profile::block`）：开会话时照这个人写的拼；换人格时照旧快照的。
    pub(crate) profile: Option<String>,
    /// 项目的附加提示词那一块（施工 H-3，`miyu_policy::project_block`）：开会话时没有，回合开始照会话现在在哪个项目拼。
    pub(crate) project: Option<String>,
    /// 扩展放在 system 尾部的那几段（施工 X-20，[`crate::appended::resolve`]）：包的编号到原文。
    pub(crate) appended: std::collections::BTreeMap<String, String>,
    /// 裸的（施工 D-1 上，整理会话，`miyu_policy::Snapshot::bare`）：拼好以后去掉 system、工具和几样开关。
    pub(crate) bare: bool,
    /// 给了的场所插件工具（施工 O-60，`miyu_policy::Snapshot::plugin_tools`）。
    pub(crate) plugin_tools: Vec<String>,
    /// 本机会话（施工 VN-1）：事实里带「这一轮的话从哪来」那几句；场所会话的桥自己写了场所，去掉。换快照时照旧快照有没有。
    pub(crate) local: bool,
    /// 步数上限（施工 AE-1，`miyu_policy::steps`）：造会话时照会话的种类、预设算好；换快照时照它重算或者照旧。
    pub(crate) steps: StepLimits,
    /// 供应商自己的联网工具的判断结果（设计 72，快照里那一格的原样）：换成的那几件有说明的，说明拼进 system（施工
    /// DSR-4补）。造会话时没有，第一轮开始才判断。
    pub(crate) search: Option<SearchPin>,
    /// 核心的字摆在哪（施工 SF-1，`miyu_policy::Snapshot::layout`）：造会话时是 [`miyu_policy::LAYOUT`]，换快照照旧快照的。
    pub(crate) layout: u8,
}

/// 照 `parts` 拼一份快照，随核心附带的字从 `resources` 读这一刻的。
///
/// # Errors
///
/// 资源目录里哪一份读不了。
pub(crate) fn build(resources: &ResourceRoot, parts: Parts) -> Result<Snapshot, SourceError> {
    laid(resources, parts).map(|(snapshot, _)| snapshot)
}

/// 同 [`build`]，连同 system 一块块在哪（施工 CX-1 下）：拼出来的字一个不变，只在每一步前后量一下多了哪一截。裸的没有。
///
/// # Errors
///
/// 同 [`build`]。
pub(crate) fn laid(
    resources: &ResourceRoot,
    parts: Parts,
) -> Result<(Snapshot, Option<Layout>), SourceError> {
    let sources = resources.sources_with(parts.texts)?;
    let tells = crate::agents::clicall::tells(&parts.face);
    let shows = parts.show_hint && parts.face.iter().any(|tool| tool.name == "show");
    let mut ruler = Ruler::default();
    let mut snapshot = compose(parts.name.as_deref(), sources, parts.attended)
        .with_tools(parts.face)
        .with_steps(parts.steps);
    ruler.mark(SystemPart::Persona, "", &snapshot.system);
    snapshot.memory = parts.memory;
    snapshot.foreground = parts.foreground;
    snapshot.no_show_hint = !parts.show_hint;
    snapshot.plugin_tools = parts.plugin_tools;
    snapshot.layout = parts.layout;
    if !parts.local {
        snapshot.core.facts.channel = None;
    }
    if !parts.roleplay {
        snapshot.reminder = None;
    }
    if parts.child {
        let venue = resources.subagent_venue()?;
        snapshot = ruler.step(SystemPart::Venue, snapshot, |it| it.with_venue(&venue));
    }
    if let Some((offset, recent)) = parts.group {
        let mut chat = resources.group_chat(offset)?;
        if let Some(words) = chat.recent.as_mut() {
            words.limit = recent;
        }
        let note = resources.group_note()?;
        snapshot = ruler.step(SystemPart::Group, snapshot, |it| it.with_group(&note, chat));
    }
    snapshot = ruler.step(SystemPart::Profile, snapshot, |it| {
        it.with_profile(parts.profile)
    });
    snapshot = ruler.step(SystemPart::Project, snapshot, |it| {
        it.with_project(parts.project)
    });
    let lines = resources.core_lines()?;
    let os = miyu_store::env::os_name();
    let shown = miyu_policy::shown::Shown::of(parts.preset.as_ref());
    let note = search_note(resources, parts.search.as_ref())?;
    snapshot = ruler.step(SystemPart::Core, snapshot, |it| {
        it.with_core_lines(&lines, os, shown)
            .with_provider_search(parts.search, note.as_deref())
    });
    snapshot = ruler.step(SystemPart::Clicall, snapshot, |it| {
        it.with_clicall(&lines, tells)
    });
    snapshot = ruler.step(SystemPart::Show, snapshot, |it| it.with_show(&lines, shows));
    snapshot = ruler.step(SystemPart::Skills, snapshot, |it| {
        it.with_skills(parts.skills.block)
    });
    snapshot.skill_search = parts.skills.search;
    snapshot = ruler.step(SystemPart::Knowledge, snapshot, |it| {
        it.with_knowledge(parts.knowledge)
    });
    snapshot = snapshot.with_preset(parts.preset);
    snapshot = ruler.step(SystemPart::StyleLock, snapshot, |it| {
        it.with_style_lock(&lines.style_lock)
    });
    let before = snapshot.system.len();
    // 施工 SF-2：`layout` 2 起 MCP 服务的说明不进 system（`Snapshot::with_appended`），不量。
    let appended: Vec<(String, String)> = parts
        .appended
        .iter()
        .filter(|(id, _)| parts.layout < 2 || !miyu_policy::is_mcp(id))
        .map(|(id, text)| (id.clone(), text.clone()))
        .collect();
    snapshot = snapshot.with_appended(parts.appended);
    ruler.appended(before, &appended, snapshot.system.len());
    Ok(if parts.bare {
        (snapshot.bare(), None)
    } else {
        let layout = ruler.layout();
        (snapshot, layout)
    })
}

/// `pin` 换成的那几件供应商侧工具的说明（施工 DSR-4补，`core/hosted/<工具名>.txt`），一件一行、照声明的先后；没钉的、
/// 一件都没换的、换成的工具都没有说明的没有。
fn search_note(
    resources: &ResourceRoot,
    pin: Option<&SearchPin>,
) -> Result<Option<String>, SourceError> {
    let mut notes = Vec::new();
    for name in pin.map(SearchPin::names).unwrap_or_default() {
        if let Some(note) = resources.hosted_note(&name)? {
            notes.push(note.trim_end().to_string());
        }
    }
    Ok((!notes.is_empty()).then(|| notes.join("\n")))
}

/// 量拼的每一步多了哪一截（施工 CX-1 下）。拼 system 只往后接：哪一步不是往后接的（以后改了拼法），整份不交。
#[derive(Default)]
struct Ruler {
    layout: Layout,
    broken: bool,
}

impl Ruler {
    /// 做一步 `step`，多出来的那一截记成 `part`；没多的不记。
    fn step(
        &mut self,
        part: SystemPart,
        snapshot: Snapshot,
        step: impl FnOnce(Snapshot) -> Snapshot,
    ) -> Snapshot {
        let before = snapshot.system.clone();
        let after = step(snapshot);
        self.mark(part, &before, &after.system);
        after
    }

    fn mark(&mut self, part: SystemPart, before: &str, after: &str) {
        if after == before {
            return;
        }
        if !after.starts_with(before) {
            self.broken = true;
            return;
        }
        self.layout.push((part, before.len()..after.len()));
    }

    /// 扩展追加的几段一步接上（`with_appended`）：照包的先后、拼 system 的规矩（去掉末尾空白、空的不接、前面空一行）
    /// 一段段量。对不上从 `before` 到 `after` 的，整份不交。
    fn appended(&mut self, before: usize, appended: &[(String, String)], after: usize) {
        let mut at = before;
        for (id, text) in appended {
            let text = text.trim_end();
            if text.is_empty() {
                continue;
            }
            let end = at + if at == 0 { 0 } else { 2 } + text.len();
            self.layout
                .push((SystemPart::Appended(id.clone()), at..end));
            at = end;
        }
        if at != after {
            self.broken = true;
        }
    }

    fn layout(self) -> Option<Layout> {
        (!self.broken).then_some(self.layout)
    }
}

/// 限额里模型那一块补上快照的预设（施工 E-M、E-M 修）：路由不知道预设，交给内核之前补上，不用预设的 `none`。造会话、载入
/// 时第一次交的那一份也要补：子代理一造好就开第一轮，没补的话第一块模型事实写成空的预设，等 actor 补上以后又注入一块。
pub(crate) fn stamp_preset(limits: &mut miyu_kernel::session::Limits, pin: Option<&PresetPin>) {
    if let Some(identity) = limits.identity.as_mut() {
        identity.preset = pin.map_or_else(|| "none".to_string(), |pin| pin.id.clone());
    }
}

/// 照一块块在哪拆（施工 CX-1 下）：每块照它那一截的字节估，逐块取整的零头（和整段估的差）并进最大的那块，加起来正好是
/// `total`；是 0 的不列。没有「其余」：全拆得开。
pub(crate) fn pieces(layout: &Layout, total: u64) -> Vec<(SystemPart, u64)> {
    // 同一类的几截（逐块认剩下的其余，施工 CX-2）并成一块，照第一次出现的先后。
    let mut parts: Vec<(SystemPart, u64)> = Vec::new();
    for (part, range) in layout {
        let tokens = (range.len() / 4) as u64;
        match parts.iter_mut().find(|(known, _)| known == part) {
            Some((_, sum)) => *sum = sum.saturating_add(tokens),
            None => parts.push((part.clone(), tokens)),
        }
    }
    let known: u64 = parts.iter().map(|(_, tokens)| tokens).sum();
    if let Some(largest) = parts.iter_mut().max_by_key(|(_, tokens)| *tokens) {
        largest.1 = largest.1.saturating_add(total.saturating_sub(known));
    }
    parts.retain(|(_, tokens)| *tokens > 0);
    parts
}

/// 快照 `snapshot` 的驱动占位（造会话、载入、换快照都照它）：快照里没有 blob 没了那两句的（施工 BL-1 以前造的会话），退回资源
/// 目录 `resources` 里现在的那两句（`internal/blueprint/session/actor.md`「8. 经路由请求」第 8 款第 3 点）。这是「以前造的快照
/// 里没有，读成没有」的例外：不换的话那种请求每次都失败，没有能断的缓存；代价是以后改了那两份文件，这种老会话那个位置的
/// 字节跟着变。快照里有的照快照的，新会话照旧冻住。资源目录里读不了、写坏了的照快照的（照旧报错），一个进程只记一行
/// `WARN blob missing texts not read`。
///
/// # Errors
///
/// 快照里的占位模板坏了。
pub(crate) fn driver_texts(
    snapshot: &Snapshot,
    resources: &ResourceRoot,
) -> Result<DriverTexts, BuildError> {
    let texts = snapshot.driver_texts()?;
    if texts.knows_missing() {
        return Ok(texts);
    }
    let Ok(shipped) = resources.blob_missing() else {
        unread("unreadable");
        return Ok(texts);
    };
    let sources = BlobMissingSources {
        image_missing: &shipped.image_missing,
        file_missing: &shipped.file_missing,
    };
    match texts.clone().or_missing(sources) {
        Ok(filled) => Ok(filled),
        Err(_) => {
            unread("bad template");
            Ok(texts)
        }
    }
}

/// 资源目录里那两句用不了：一个进程只记一行（路径、原话不写，`log.md` 第 7 条第 6 款）。
fn unread(why: &str) {
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Ordering::Relaxed) {
        tracing::warn!(target: TARGET, error = why, "blob missing texts not read");
    }
}

#[cfg(test)]
mod tests;
