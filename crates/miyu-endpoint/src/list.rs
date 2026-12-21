//! 列出会话（`internal/designs/04-核心协议.md` 第五节「会话列表」的第一小块，施工 3-9 下）：会话从新到旧；`oneshot`
//! 的只要一次性的。标题、置顶（施工 3-8 三补），工作目录、最近一次动静（施工 C-3）照日志算，忙不忙看会话表。
//!
//! 照日志算的几样读会话列表的索引（施工 3-8 七补，`internal/blueprint/store/index.md`）：一个会话一行，记着照到日志的哪里。
//! 照到的就是日志现在的末尾的，直接用；日志比它长的只读多出来的那一截，补好写回去；没有这一行、对不上的（日志比记的
//! 短了、段对不上），这一个会话整份读一遍，和没有索引时一样。所以结果和每次整份读的一字不差，只是快。
//! 带上限的只读走得到的那一截行（施工 YC-13，`list/pages.rs`）：做的事跟着上限走，不跟着会话总数走。
//!
//! 她用 `sessions` 列会话也是这一个函数（[`scan`]，`cross-session.md` 第一条第 2 款），经会话表交给会话的端口
//! （`crate::spawn`）：头和她看到的是同一份。

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};

use miyu_kernel::event::{Dream, DreamEnded};
use miyu_kernel::id::SessionId;
use miyu_kernel::time::Timestamp;
use miyu_store::index::{FILE, Opened, Row, SessionIndex};
use miyu_store::log::{Mark, OpenError, first_event, read_marked};
use miyu_store::root::DataRoot;
use miyu_tool::Stop;

use crate::Core;
use crate::refusal::Refusal;

/// 日志里一条工作目录都没记的（很早以前的日志）照这个算：当头报来的是 `~`（`protocol.md`「会话表」第 5 条）。
pub(crate) const NO_CWD: &str = "~";

/// 本机的场所。通讯平台的场所会话（施工 O-3，`venues.md`「不在本机的头上」）不进 `sessions` 工具；会话列表、会话列表的推送
/// 只列软件包声明了的平台上的（施工 VL-1，[`shown`]）。
pub(crate) const LOCAL: &str = "local";

/// 这一行是不是本机的会话。
pub(crate) fn local(row: &Row) -> bool {
    row.venue == LOCAL
}

/// 会话从新到旧，最多 `limit` 个：`[{busy?, cwd, last_active, oneshot, parent, pinned?, session, title?}]`。`dream`
/// 写了的照它挑整理会话（施工 D-1 下）：`true` 只要整理会话，`false` 不要。本机的会话和软件包声明了的场所会话都列（施工
/// VL-1，[`shown`]）。
pub(crate) async fn list(
    core: &Core,
    oneshot: bool,
    dream: Option<bool>,
    limit: Option<usize>,
) -> Result<Vec<Value>, Refusal> {
    let root = core.root.clone();
    let index = core.index();
    let busy = core.sessions.busy_ids().await;
    let waiting = core.sessions.waiting_ids().await;
    let viewed = core.viewing.ids();
    let window = windows(core);
    let shown = shown::Shown::of(core);
    let shows = shown.clone();
    let pick = move |row: &Row| {
        shows.lists(&row.venue)
            && (!oneshot || row.oneshot)
            && dream.is_none_or(|dream| dream == row.dream.is_some())
    };
    let scanned = tokio::task::spawn_blocking(move || {
        let mut listed = gather(&root, &index, &busy, pick, shown::Shown::heard, limit)?;
        context::fill(&mut listed, &window);
        for one in &mut listed {
            one.waiting = waiting.contains(&one.id);
            one.viewed = viewed.contains(&one.id);
            one.listed_by = shown.by(&one.venue).map(str::to_string);
            one.operable = shown.operable(one);
        }
        Ok::<_, std::io::Error>(listed)
    })
    .await;
    match scanned {
        Ok(Ok(listed)) => Ok(listed.iter().map(Listed::to_json).collect()),
        Ok(Err(error)) => {
            tracing::warn!(target: "miyu::endpoint", error = %error, "sessions not listed");
            Err(Refusal::INTERNAL)
        }
        Err(error) => {
            tracing::error!(target: "miyu::endpoint", panic = error.is_panic(), "list panicked");
            Err(Refusal::INTERNAL)
        }
    }
}

/// 列出来的一个会话：`session.created` 里的几样，照日志算的几样，会话表里忙不忙。
#[derive(Debug)]
pub(crate) struct Listed {
    pub(crate) id: SessionId,
    pub(crate) oneshot: bool,
    /// 父会话（施工 7-5）：子会话才有。
    pub(crate) parent: Option<SessionId>,
    /// 标题：空的是没有。
    pub(crate) title: String,
    /// 标题是人起的（施工 3-8 八补）。
    pub(crate) named: bool,
    pub(crate) pinned: bool,
    /// 工作目录（施工 C-3）：头报来的写法。
    pub(crate) cwd: String,
    /// 这时有回合在进行（施工 C-3）。
    pub(crate) busy: bool,
    /// 这时在等人确认、回答（施工 SL-1）：照会话表填，扫目录的时候不知道。
    pub(crate) waiting: bool,
    /// 这时至少一个头开着它（施工 HV-1）：照连接记的填，扫目录的时候不知道。
    pub(crate) viewed: bool,
    /// 日志最后一条事件的时刻（施工 C-3）。
    pub(crate) last_active: Timestamp,
    /// 人最后一次发话的时刻（施工 SX-1）：一次都没有的没有，不写这一格。
    pub(crate) last_spoken: Option<Timestamp>,
    /// 第一句话的第一行（施工 9-5）：空的是没有。
    pub(crate) preview: String,
    /// 场所（施工 O-3）：本机的是 [`LOCAL`]。
    pub(crate) venue: String,
    /// 人格（施工 P-1 下）：以前的日志没有的是空的。
    pub(crate) persona: Option<String>,
    /// 预设（施工 P-2 上）：以前的日志没有的是空的。
    pub(crate) preset: Option<String>,
    /// 在哪个项目（施工 H-2）。
    pub(crate) project: Option<String>,
    /// 用了多少 token：先是这个会话自己的，列的时候换成连同子孙的（[`tokens::fill`]）。
    pub(crate) tokens: u64,
    /// 上下文用了多少、那一次的模型、照它查到的窗口（施工 9-5 再补，[`context`]）。
    pub(crate) context: Option<u64>,
    pub(crate) context_model: Option<String>,
    pub(crate) window: Option<u64>,
    /// 这个会话的默认工作区（施工 5-14 中，[`defaults::fill`]）：没填的不写。
    pub(crate) default_workspace: Option<String>,
    /// 整理会话的哪一间、怎么来的（施工 D-1 下）：别的会话没有。
    pub(crate) dream: Option<Dream>,
    /// 整理会话这一趟做了什么（施工 DR-1）：最后一条 `dream.ended`，没有的不写。
    pub(crate) dream_result: Option<DreamEnded>,
    /// 从哪开的（施工 8-33 四补）：终端集成开的是 `terminal`，别的会话没有。
    pub(crate) origin: Option<String>,
    /// fork 子代理（施工 A-F 补）：头照它换图标，写 `forked: true`；别的不写。
    pub(crate) forked: bool,
    /// 导进来的只读存档（施工 SE-1 下）：头把它排在单独一段，写 `archived: true`；别的不写。
    pub(crate) archived: bool,
    /// 场所会话由哪个包声明列进来的（施工 VL-1，[`shown`]）：列的时候填，本机的没有。
    pub(crate) listed_by: Option<String>,
    /// 人的头能在这个场所会话里当清单声明的主人说话、说命令（施工 VL-1 补，[`shown`]）：列的时候填。
    pub(crate) operable: bool,
    /// 关起来的会话（施工 VL-4）：索引那一行的。
    pub(crate) confined: bool,
    /// 沙盒开关这一刻关着（施工 VL-4）：索引那一行补到日志末尾的。
    pub(crate) unsandboxed: bool,
    /// 封存了（施工 VL-5）：索引那一行补到日志末尾的。
    pub(crate) sealed: bool,
}

impl Listed {
    /// 照索引的一行、会话表里忙不忙、会话目录在哪（看它是不是存档）。
    fn new(row: Row, busy: bool, dir: &std::path::Path) -> Listed {
        Listed {
            archived: miyu_store::bundle::archived(dir),
            id: row.id,
            oneshot: row.oneshot,
            parent: row.parent,
            title: row.title,
            named: row.named,
            pinned: row.pinned,
            cwd: row.cwd.unwrap_or_else(|| NO_CWD.to_string()),
            busy,
            waiting: false,
            viewed: false,
            last_active: row.last_active,
            last_spoken: row.last_spoken,
            preview: row.preview,
            venue: row.venue,
            persona: row.persona,
            preset: row.preset,
            project: row.project,
            tokens: row.tokens,
            context: row.context,
            context_model: row.context_model,
            window: None,
            default_workspace: None,
            dream: row.dream,
            dream_result: row.dream_result,
            origin: row.origin,
            forked: row.forked,
            listed_by: None,
            operable: false,
            confined: row.confined,
            unsandboxed: row.unsandboxed,
            sealed: row.sealed,
        }
    }

    /// `session.list` 的一项：有标题的才写 `title`，人起的再写 `named`（施工 3-8 八补）；没标题、说过话的写 `preview`（施工 9-5），
    /// 置顶的、忙的才写 `pinned`、`busy`（写 `true`）。
    pub(crate) fn to_json(&self) -> Value {
        let mut item = json!({
            "session": self.id.as_str(),
            "oneshot": self.oneshot,
            "parent": self.parent,
            "cwd": self.cwd,
            "last_active": self.last_active,
        });
        // 人最后一次发话（施工 SX-1）：头照它排会话列表。一次都没有的不写，字节不变。
        if let Some(at) = &self.last_spoken {
            item["last_spoken"] = json!(at);
        }
        if let Some(dir) = &self.default_workspace {
            item["default_workspace"] = json!(dir);
        }
        if !self.title.is_empty() {
            item["title"] = json!(self.title);
            if self.named {
                item["named"] = json!(true);
            }
        } else if !self.preview.is_empty() {
            item["preview"] = json!(self.preview);
        }
        if self.pinned {
            item["pinned"] = json!(true);
        }
        if self.busy {
            item["busy"] = json!(true);
        }
        if self.waiting {
            item["waiting"] = json!(true);
        }
        if self.viewed {
            item["viewed"] = json!(true);
        }
        if let Some(persona) = &self.persona {
            item["persona"] = json!(persona);
        }
        if let Some(preset) = &self.preset {
            crate::presets::shown(&mut item, preset);
        }
        if let Some(project) = &self.project {
            item["project"] = json!(project);
        }
        if self.tokens > 0 {
            item["tokens"] = json!(self.tokens);
        }
        // 整理会话（施工 D-1 下，设计 41 DS7）：头的主列表照 `kind` 不列，记忆页照 `dream` 的那一间列。
        if let Some(dream) = &self.dream {
            item["kind"] = json!("dream");
            item["dream"] = json!(dream);
            // 这一趟做了什么（施工 DR-1）：没跑完、崩了没记上的不写。
            if let Some(result) = &self.dream_result {
                item["dream"]["result"] = json!(result);
            }
        }
        // 终端集成开的（施工 8-33 四补）：头的会话列表照它写「终端集成」。别的不写，字节不变。
        if let Some(origin) = &self.origin {
            item["origin"] = json!(origin);
        }
        // fork 子代理（施工 A-F 补）：头照它换图标。别的不写，字节不变。
        if self.forked {
            item["forked"] = json!(true);
        }
        if self.archived {
            item["archived"] = json!(true);
        }
        // 软件包声明列进来的场所会话（施工 VL-1）：头照它分组、只读地打开。本机的不写，字节不变。
        if let Some(by) = &self.listed_by {
            item["listed_by"] = json!(by);
        }
        // 能当主人操作的（施工 VL-1 补）：头照它放开输入框。只读的不写。
        if self.operable {
            item["operable"] = json!(true);
        }
        context::write(&mut item, self);
        item
    }
}

/// `session.list` 照磁盘、照索引算的那一段：[`scan_kept`] 列出来，再填连同子孙的 token、默认工作区。
///
/// # Errors
///
/// 同 [`scan`]。
pub(crate) fn gather(
    root: &DataRoot,
    index: &SessionIndex,
    busy: &BTreeSet<SessionId>,
    pick: impl Fn(&Row) -> bool,
    keep: impl Fn(&Row) -> bool,
    limit: Option<usize>,
) -> std::io::Result<Vec<Listed>> {
    let mut listed = scan_kept(
        root,
        Some(index),
        busy,
        (pick, keep),
        limit,
        &Stop::default(),
    )?;
    kin(&mut listed, index, root);
    Ok(listed)
}

/// 列出来的每一项填上要认父子的两样：连同子孙的 token（[`tokens::fill`]）、默认工作区（[`defaults::fill`]）。认父子的
/// 两格一次读出来（施工 YC-13，[`SessionIndex::links`]），两样共用；读不了的照各自的 token，默认工作区只认列出来的父会话。
pub(crate) fn kin(listed: &mut [Listed], index: &SessionIndex, root: &DataRoot) {
    let links = index.links().unwrap_or_default();
    tokens::fill(listed, &links);
    defaults::fill(listed, &links, root);
}

/// 在阻塞线程里一个个读：会话从新到旧，合 `pick` 的列进去，最多 `limit` 个；`busy` 里的是忙的。读下一个
/// 会话之前看一眼 `stop`，举起来了交回已经读到的。`index` 是会话列表的索引，没有的每个都整份读；带 `limit` 的，索引的
/// 行一批批读、够数就停（施工 YC-13），列出来的就是不带 `limit` 的头几个。
///
/// # Errors
///
/// 读不了放会话的目录。
pub(crate) fn scan(
    root: &DataRoot,
    index: Option<&SessionIndex>,
    busy: &BTreeSet<SessionId>,
    pick: impl Fn(&Row) -> bool,
    limit: Option<usize>,
    stop: &Stop,
) -> std::io::Result<Vec<Listed>> {
    scan_kept(root, index, busy, (pick, |_: &Row| true), limit, stop)
}

/// 同 [`scan`]，挑法分两道（施工 VL-3）：`pick` 只看造会话时就定了的几格（父会话、场所这些），照索引里旧的那一行就挑、
/// 不合的不补；`keep` 看照日志算的几格，补到日志现在的末尾以后再挑。`limit` 照两道都过了的数。
///
/// # Errors
///
/// 同 [`scan`]。
pub(crate) fn scan_kept(
    root: &DataRoot,
    index: Option<&SessionIndex>,
    busy: &BTreeSet<SessionId>,
    (pick, keep): (impl Fn(&Row) -> bool, impl Fn(&Row) -> bool),
    limit: Option<usize>,
    stop: &Stop,
) -> std::io::Result<Vec<Listed>> {
    let ids = root.sessions()?;
    let mut rows = pages::Pages::new(index, &ids, limit);
    let mut found = Vec::new();
    for (at, id) in ids.iter().enumerate() {
        if stop.stopped() || limit.is_some_and(|limit| found.len() >= limit) {
            break;
        }
        let dir = root.session_dir(id);
        let row = match rows.take(at) {
            // 父会话、是不是一次性的只在 `session.created` 里，不会变：照旧的那一行挑。
            Some(row) if !pick(&row) => continue,
            Some(row) => match caught_up(&dir, &row, index) {
                Some(row) => Some(row),
                None => whole(&dir, id.clone(), Some(&row.mark), index, &pick),
            },
            None => whole(&dir, id.clone(), None, index, &pick),
        };
        if let Some(row) = row.filter(|row| keep(row)) {
            found.push(Listed::new(row, busy.contains(id), &dir));
        }
    }
    Ok(found)
}

/// 只算会话 `id` 的一项（施工 9-5，会话列表的推送）：照索引的那一行补到日志现在的末尾，没有那一行、对不上的整份读，和
/// [`scan`] 里一个会话的算法一样；`busy` 是它这时忙不忙。会话目录没了（删了、挪进回收处）、没有日志、第一条读不出来的交回空。
pub(crate) fn one(
    root: &DataRoot,
    index: &SessionIndex,
    id: &SessionId,
    busy: bool,
) -> Option<Listed> {
    let dir = root.session_dir(id);
    if !dir.is_dir() {
        return None;
    }
    let all = |_: &Row| true;
    let row = match index
        .rows_between(id, id)
        .ok()
        .and_then(|mut rows| rows.remove(id))
    {
        Some(row) => caught_up(&dir, &row, Some(index))
            .or_else(|| whole(&dir, id.clone(), Some(&row.mark), Some(index), &all)),
        None => whole(&dir, id.clone(), None, Some(index), &all),
    }?;
    Some(Listed::new(row, busy, &dir))
}

/// 索引里的一行补到日志现在的末尾（施工 3-8 七补）：只读它照到的地方后面多出来的那一截，一条条盖上去；多出来了的写回去，
/// 只换照到的还是原来那里的（会话自己同时盖过了的，照它的）。对不上的、后面读不下去的交回空的：这一个会话整份重读。
fn caught_up(dir: &Path, row: &Row, index: Option<&SessionIndex>) -> Option<Row> {
    let mut caught = row.clone();
    let end = read_marked(dir, Some(&row.mark), |events| {
        for event in &events {
            caught.see(event);
        }
        true
    });
    match end {
        Ok(Some(end)) => {
            if end != row.mark {
                caught.mark = end;
                put(index, &caught, Some(&row.mark));
            }
            Some(caught)
        }
        Ok(None) | Err(_) => None,
    }
}

/// 整份读一个会话的日志（没有索引时的读法，`protocol.md` 的 `session.list` 第 2 到 4 条）：先读第一条，不是
/// `session.created` 的、没有日志的、读不出来的（记一行）不列，不合 `pick` 的不列；再从头读一遍，一条条盖上去。读完了的
/// 写进索引：`was` 是空的，表里还没有这一行才写；不是空的，照到的还是它才换。后面读不下去的（日志坏了）记一行，照坏的那一段
/// 以前的算，不写进索引：一段查过了才交出来。
fn whole(
    dir: &Path,
    id: SessionId,
    was: Option<&Mark>,
    index: Option<&SessionIndex>,
    pick: &impl Fn(&Row) -> bool,
) -> Option<Row> {
    let mut row = match first_event(dir) {
        Ok(event) => Row::new(id, &event)?,
        Err(OpenError::Missing(_)) => return None,
        Err(error) => {
            tracing::warn!(target: "miyu::endpoint", session = id.as_str(), error = %error, "first event not read");
            return None;
        }
    };
    if !pick(&row) {
        return None;
    }
    let end = read_marked(dir, None, |events| {
        for event in &events {
            row.see(event);
        }
        true
    });
    match end {
        Ok(Some(end)) => {
            row.mark = end;
            put(index, &row, was);
        }
        Ok(None) => {}
        Err(error) => {
            tracing::warn!(target: "miyu::endpoint", session = row.id.as_str(), error = %error, "meta not read");
        }
    }
    Some(row)
}

/// 补好的一行写回索引。写不进的记一行：索引是派生的，下次列的时候再补。
fn put(index: Option<&SessionIndex>, row: &Row, was: Option<&Mark>) {
    if let Some(Err(error)) = index.map(|index| index.put(row, was)) {
        tracing::warn!(target: "miyu::endpoint", session = row.id.as_str(), error = %error, "session index not updated");
    }
}

/// 打开会话列表的索引（施工 3-8 七补）：核心起来时开一次，一直开着。新建的记一行 `INFO`；读不了、坏了、
/// 版本不对，删掉换了一份空的，记一行 `WARN`，列会话时照日志补；删了重建也打不开的记一行 `WARN`，每次列会话都整份读。
pub(crate) fn open_index(root: &DataRoot) -> SessionIndex {
    let (index, opened) = SessionIndex::open(&root.index().join(FILE));
    match opened {
        Opened::Kept => {}
        Opened::Created => tracing::info!(target: "miyu::endpoint", "session index created"),
        Opened::Rebuilt(why) => {
            tracing::warn!(target: "miyu::endpoint", reason = %why, "session index rebuilt");
        }
        Opened::Unusable(error) => {
            tracing::warn!(target: "miyu::endpoint", error = %error, "session index unusable");
        }
    }
    index
}

/// 删掉的会话（挪进回收处的）从索引里拿掉那一行。拿不掉的记一行：列会话照放会话的目录走，那一行不碍事。
pub(crate) fn forget(index: &SessionIndex, id: &SessionId) {
    if let Err(error) = index.remove(id) {
        tracing::warn!(target: "miyu::endpoint", session = id.as_str(), error = %error, "session index row not removed");
    }
}

/// 照这时的配置查窗口（[`context::fill`] 用）：交出去在阻塞线程里调。
pub(crate) fn windows(core: &Core) -> impl Fn(&str, &str) -> Option<u64> + Send + 'static {
    let models = std::sync::Arc::clone(&core.models);
    let resolved = core.config_now().borrow().resolved().clone();
    move |provider: &str, model: &str| models.window(&resolved, provider, model)
}

pub(crate) mod context;
pub(crate) mod defaults;
mod pages;
pub(crate) mod shown;
pub(crate) mod tokens;
pub(crate) mod trashed;

#[cfg(test)]
mod tests;
