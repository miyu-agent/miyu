//! 索引里的一行（施工 3-8 七补，`internal/blueprint/store/index.md`「一行记什么」）：一个会话照日志算出来的几样，和它照到日志的
//! 哪里。会话写日志时一批批往上盖（[`super::SessionIndex::advance`]），列会话时照日志补（`miyu-endpoint` 的 `list.rs`）：两处
//! 照同一个 [`Row::see`] 算，结果才和从头读整份日志的一字不差。

use rusqlite::Row as SqlRow;

use miyu_kernel::block::Block;
use miyu_kernel::event::{Body, Dream, DreamEnded, Event, MessageUser};
use miyu_kernel::id::SessionId;
use miyu_kernel::origin::By;
use miyu_kernel::time::Timestamp;

use super::IndexError;
use crate::log::Mark;

/// 一行里认父子的两格（施工 YC-13，[`super::SessionIndex::links`]）：列会话算连同子孙的 token、追默认工作区只要它们。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// 父会话：子会话才有。
    pub parent: Option<SessionId>,
    /// 这个会话自己用了多少 token（[`Row::tokens`]）。
    pub tokens: u64,
}

impl Link {
    /// 从表里读出来：`id, parent, tokens` 三格。读不懂的说法同 [`Row::from_sql`]。
    pub(super) fn from_sql(row: &SqlRow<'_>) -> Result<(SessionId, Link), IndexError> {
        let id: String = row.get(0)?;
        let bad = |what: &str| IndexError::Bad(format!("row {id}: {what}"));
        let parent = row
            .get::<_, Option<String>>(1)?
            .map(|parent| SessionId::parse(&parent).map_err(|_| bad("parent")))
            .transpose()?;
        let tokens = u64::try_from(row.get::<_, i64>(2)?).map_err(|_| bad("tokens"))?;
        let id = SessionId::parse(&id).map_err(|_| bad("id"))?;
        Ok((id, Link { parent, tokens }))
    }
}

/// 一个会话在索引里的一行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// 会话编号。
    pub id: SessionId,
    /// 父会话：子会话才有。
    pub parent: Option<SessionId>,
    /// 一次性的：`miyu ask` 开的。
    pub oneshot: bool,
    /// 标题：空的是没有。
    pub title: String,
    /// 标题是人起的（施工 3-8 八补，终端要的）：最后一条写了标题的 `session.meta_changed` 的 `by` 是人。内核起的、没有标题的是
    /// `false`。
    pub named: bool,
    /// 置顶。
    pub pinned: bool,
    /// 工作目录：日志里最后一条带 `cwd` 的（[`cwd`]），很早以前的日志一条都没有。
    pub cwd: Option<String>,
    /// 造的时刻：`session.created` 的 `at`。
    pub created: Timestamp,
    /// 最近一次动静：照到的最后一条事件的 `at`。
    pub last_active: Timestamp,
    /// 照到日志的哪里。
    pub mark: Mark,
    /// 第一句话的第一行（施工 9-5）：第一条 `message.user` 的文字，去掉前后空白，最多 50 个字（`PREVIEW_CHARS`），截过的末尾是
    /// 「…」（施工 PV-5，`clipped`）；还没人说过话、第一句没有字的是空的。没有标题的会话，头照它显示。
    pub preview: String,
    /// 场所（施工 O-3）：`session.created` 的 `venue`。本机的是 `local`；通讯平台的场所会话照它找回，列会话时跳过。
    pub venue: String,
    /// 人格（施工 P-1 下）：`session.created` 的 `persona`。以前的日志没有的是空的。
    pub persona: Option<String>,
    /// 预设（施工 P-2 上）：`session.created` 的 `preset`。以前的日志没有的是空的。
    pub preset: Option<String>,
    /// 在哪个项目（施工 H-2）：最后一条写了 `project` 的 `session.meta_changed`，移出来了、没进过的是空的。
    pub project: Option<String>,
    /// 这个会话自己的模型调用一共用了多少 token：每条带用量的 `model.called`（主请求、起标题、压缩这些都算）的输入（没命中、
    /// 缓存读、缓存写）加输出。终端底栏的 `Σ` 同一个算法；子代理的另算在它们自己的行里，列会话时加上去。
    pub tokens: u64,
    /// 上下文用了多少 token（施工 9-5 再补，网页的会话列表要的）：最近一次带用量的主请求（不是压缩、起标题这些）的输入，同
    /// 终端底栏、会话状态的 `used`；压缩以后、还没有请求的没有。
    pub context: Option<u64>,
    /// 那一次请求的模型：`<供应商>/<模型>`。列会话时照它查窗口。
    pub context_model: Option<String>,
    /// 整理会话的（施工 D-1 下，设计 41）：`session.created` 的 `dream`，哪一间、怎么来的。别的会话没有。表里存成它的 JSON。
    pub dream: Option<Dream>,
    /// 从哪开的（施工 8-33 四补）：`session.created` 的 `origin`，终端集成开的是 `terminal`。别的会话没有。
    pub origin: Option<String>,
    /// fork 子代理（施工 A-F 补）：`session.created` 的 `forked` 写了 `within` 的。头照它换图标。
    pub forked: bool,
    /// 整理会话这一趟做了什么（施工 DR-1）：最后一条 `dream.ended`。没跑完、崩了没记上的、别的会话没有。表里存成它的 JSON。
    pub dream_result: Option<DreamEnded>,
    /// 人最后一次发话（施工 SX-1）：最后一条 `by` 是人（[`By::is_person`]）的 `message.user` 的 `at`。主人在本机的头上说的、
    /// 通讯平台上的人说的都算；定时、循环、回报叫醒、续跑、子代理回报开的那一轮不算。一次都没有的是空的。头照它
    /// 排会话列表。
    pub last_spoken: Option<Timestamp>,
    /// 关起来的会话（施工 VL-4）：`session.created` 的 `confined`。会话列表照它和 [`Row::unsandboxed`] 写 `operable`，不另读日志的
    /// 第一条。
    pub confined: bool,
    /// 沙盒开关这一刻关着（施工 VL-4，`venues.md`「主人的头在场所会话里」）：`session.created` 的 `sandbox` 写了 `false`，被后来带
    /// `sandbox` 的 `session.policy_changed` 盖掉，同内核的 `Reference`（撤掉的回合里的也算）。没写过的是 `false`（开着）。
    pub unsandboxed: bool,
    /// 封存了（施工 VL-5，`protocol.md`「`session.fork`」的封存）：日志里有 `session.sealed`。封存了的什么都发不进，会话列表照它
    /// 不写 `operable`，不另读日志。
    pub sealed: bool,
}

/// `preview` 最多几个字（按 Unicode 的字数），截过的连末尾的「…」在内（施工 PV-5）。
const PREVIEW_CHARS: usize = 50;

impl Row {
    /// 照日志的第一条起一行：`session.created` 的父会话、是不是一次性的、工作目录，时刻既是造的时刻也是最近一次
    /// 动静。照到哪里先记成第一段的开头，调的一方读完再换。第一条不是 `session.created` 的没有。
    pub fn new(id: SessionId, first: &Event) -> Option<Row> {
        let Body::SessionCreated(created) = &first.body else {
            return None;
        };
        Some(Row {
            id,
            parent: created.parent.clone(),
            oneshot: created.oneshot,
            title: String::new(),
            named: false,
            pinned: false,
            cwd: created.cwd.clone(),
            created: first.at,
            last_active: first.at,
            mark: Mark {
                segment: 1,
                bytes: 0,
                next: first.seq,
            },
            preview: String::new(),
            venue: created.venue.as_str().to_string(),
            persona: created.persona.clone(),
            // 明着无工具的记成空的编号，同换预设时内核记的（施工 P-16 下）。
            preset: match created.no_tools {
                true => Some(String::new()),
                false => created.preset.clone(),
            },
            project: None,
            tokens: 0,
            context: None,
            context_model: None,
            dream: created.dream.clone(),
            origin: created.origin.clone(),
            forked: created
                .forked
                .as_ref()
                .is_some_and(|forked| forked.within.is_some()),
            dream_result: None,
            last_spoken: None,
            confined: created.confined,
            unsandboxed: !created.sandbox,
            sealed: false,
        })
    }

    /// 照先后看一条（`protocol.md` 的 `session.list` 第 3、4 条）：它的时刻是最近一次动静；带 `cwd` 的盖上工作目录；
    /// `session.meta_changed` 写了 `title` 的换成它（空的是去掉），`by` 是人、又不是去掉的算人起的；写了 `pinned` 的换成它；写了 `project` 的换成它（空的是移出来，施工 H-2）。
    /// 撤掉的回合里改的也算：改名不是对话的一部分。`policy.changed` 写了 `persona`、`preset` 的换成它（中途换人格、预设，施工
    /// P-13；空的人格是无人格）：人换了就算，不等下一个回合真换上；写了 `sandbox` 的换沙盒开关（施工 VL-4）；`session.sealed` 记成封存了（施工 VL-5）。人说的 `message.user` 记成人最后一次发话（施工 SX-1）。
    pub fn see(&mut self, event: &Event) {
        // 脚本里调的工具（施工 M-1）不算动静：不是人和她的对话，后台任务的会在回合外落盘，会把终端会话的闲置往后推。
        if !matches!(event.body, Body::ToolNested(_)) {
            self.last_active = event.at;
        }
        if let Some(cwd) = cwd(event) {
            self.cwd = Some(cwd.to_string());
        }
        if let Body::MessageUser(message) = &event.body
            && self.preview.is_empty()
        {
            self.preview = clipped(said(message, PREVIEW_CHARS + 1));
        }
        // 人最后一次发话（施工 SX-1）：只认人说的，场所里旁听的也算；撤掉的回合里说的照样算，人说过就是说过。
        if let Body::MessageUser(_) = &event.body
            && event.by.is_person()
        {
            self.last_spoken = Some(event.at);
        }
        if let Body::ModelCalled(called) = &event.body
            && let Some(usage) = &called.usage
        {
            self.tokens = self.tokens.saturating_add(usage.total());
            if !called.aside() && called.compaction.is_none() {
                self.context = Some(usage.input());
                self.context_model = match (&called.endpoint, &called.model) {
                    (Some(endpoint), Some(model)) => Some(format!("{endpoint}/{model}")),
                    _ => None,
                };
            }
        }
        if let Body::SessionSealed(_) = &event.body {
            self.sealed = true;
        }
        if let Body::DreamEnded(ended) = &event.body {
            self.dream_result = Some(*ended);
        }
        if let Body::ContextCompacted(_) = &event.body {
            self.context = None;
        }
        if let Body::PolicyChanged(changed) = &event.body {
            if let Some(persona) = &changed.persona {
                self.persona = Some(persona.clone()).filter(|persona| !persona.is_empty());
            }
            if let Some(preset) = &changed.preset {
                self.preset = Some(preset.clone());
            }
            // 沙盒开关（施工 VL-4）：来回都能换，后来的盖前面的。
            if let Some(on) = changed.sandbox {
                self.unsandboxed = !on;
            }
        }
        if let Body::MetaChanged(changed) = &event.body {
            if let Some(title) = &changed.title {
                self.title.clone_from(title);
                self.named = !title.is_empty() && matches!(event.by, By::Person(_));
            }
            self.pinned = changed.pinned.unwrap_or(self.pinned);
            if let Some(project) = &changed.project {
                self.project = Some(project.clone()).filter(|project| !project.is_empty());
            }
        }
    }

    /// 从表里读出来的一行，列的先后照 [`super::COLUMNS`]。
    pub(super) fn from_sql(row: &SqlRow<'_>) -> Result<Row, IndexError> {
        let id: String = row.get(0)?;
        let bad = |what: &str| IndexError::Bad(format!("row {id}: {what}"));
        let parent: Option<String> = row.get(1)?;
        let parent = match parent {
            Some(parent) => Some(SessionId::parse(&parent).map_err(|_| bad("parent"))?),
            None => None,
        };
        let millis = |at: i64| Timestamp::from_unix_millis(at).ok_or_else(|| bad("time"));
        let number = |n: i64| u64::try_from(n).map_err(|_| bad("mark"));
        let next: i64 = row.get(10)?;
        Ok(Row {
            id: SessionId::parse(&id).map_err(|_| bad("id"))?,
            parent,
            oneshot: row.get(2)?,
            title: row.get(3)?,
            pinned: row.get(4)?,
            cwd: row.get(5)?,
            created: millis(row.get(6)?)?,
            last_active: millis(row.get(7)?)?,
            mark: Mark {
                segment: number(row.get(8)?)?,
                bytes: number(row.get(9)?)?,
                next: miyu_kernel::id::Seq::new(number(next)?).ok_or_else(|| bad("mark"))?,
            },
            preview: row.get(11)?,
            venue: row.get(12)?,
            persona: row.get(13)?,
            preset: row.get(14)?,
            named: row.get(15)?,
            project: row.get(16)?,
            tokens: u64::try_from(row.get::<_, i64>(17)?).map_err(|_| bad("tokens"))?,
            context: row
                .get::<_, Option<i64>>(18)?
                .map(|n| u64::try_from(n).map_err(|_| bad("context")))
                .transpose()?,
            context_model: row.get(19)?,
            dream: row
                .get::<_, Option<String>>(20)?
                .map(|text| serde_json::from_str(&text).map_err(|_| bad("dream")))
                .transpose()?,
            origin: row.get(21)?,
            forked: row.get::<_, i64>(22)? != 0,
            dream_result: row
                .get::<_, Option<String>>(23)?
                .map(|text| serde_json::from_str(&text).map_err(|_| bad("dream_result")))
                .transpose()?,
            last_spoken: row.get::<_, Option<i64>>(24)?.map(millis).transpose()?,
            confined: row.get(25)?,
            unsandboxed: row.get(26)?,
            sealed: row.get(27)?,
        })
    }

    /// 写进表里的几格，先后照 [`super::COLUMNS`]。数字超过 SQLite 的整数（`i64`）的报错：一段不会有那么长。
    pub(super) fn to_sql(&self) -> Result<[rusqlite::types::Value; 28], IndexError> {
        use rusqlite::types::Value;
        let number = |n: u64| {
            i64::try_from(n)
                .map(Value::Integer)
                .map_err(|_| IndexError::Bad(format!("row {}: mark too large", self.id.as_str())))
        };
        let text = |s: &str| Value::Text(s.to_string());
        let optional = |s: Option<&str>| s.map_or(Value::Null, text);
        Ok([
            text(self.id.as_str()),
            optional(self.parent.as_ref().map(SessionId::as_str)),
            Value::Integer(i64::from(self.oneshot)),
            text(&self.title),
            Value::Integer(i64::from(self.pinned)),
            optional(self.cwd.as_deref()),
            Value::Integer(self.created.unix_millis()),
            Value::Integer(self.last_active.unix_millis()),
            number(self.mark.segment)?,
            number(self.mark.bytes)?,
            number(self.mark.next.get())?,
            text(&self.preview),
            text(&self.venue),
            optional(self.persona.as_deref()),
            optional(self.preset.as_deref()),
            Value::Integer(i64::from(self.named)),
            optional(self.project.as_deref()),
            number(self.tokens)?,
            self.context.map_or(Ok(Value::Null), number)?,
            optional(self.context_model.as_deref()),
            match &self.dream {
                Some(dream) => text(&serde_json::to_string(dream).map_err(|error| {
                    IndexError::Bad(format!("row {}: dream: {error}", self.id.as_str()))
                })?),
                None => Value::Null,
            },
            optional(self.origin.as_deref()),
            Value::Integer(i64::from(self.forked)),
            match &self.dream_result {
                Some(result) => text(&serde_json::to_string(result).map_err(|error| {
                    IndexError::Bad(format!("row {}: dream_result: {error}", self.id.as_str()))
                })?),
                None => Value::Null,
            },
            self.last_spoken
                .map_or(Value::Null, |at| Value::Integer(at.unix_millis())),
            Value::Integer(i64::from(self.confined)),
            Value::Integer(i64::from(self.unsandboxed)),
            Value::Integer(i64::from(self.sealed)),
        ])
    }
}

/// 这一条记下的工作目录（`protocol.md`「会话表」第 5 条）：带 `cwd` 的 `turn.started`、`session.created`，换工作区的
/// `session.workspace_changed`（施工 9-7 上）。会话表载入时、列会话时
/// 都照日志里最后一条带它的算，同一个认法。
pub fn cwd(event: &Event) -> Option<&str> {
    match &event.body {
        Body::TurnStarted(started) => started.cwd.as_deref(),
        Body::SessionCreated(created) => created.cwd.as_deref(),
        Body::WorkspaceChanged(changed) => Some(changed.cwd.as_str()),
        _ => None,
    }
}

/// 一句话给人看的那一行（施工 9-5；施工 SP-2 公开出来，`session.prompts` 照它取，两处一个取法）：斜杠命令模板展开成的照人敲的
/// 那一行（施工 X-14 上），别的照头一块文字；第一行不是空白的那一行，去掉前后空白，最多 `most` 个字（按 Unicode 的字数）。
/// 没有文字的是空的。
#[must_use]
pub fn said(message: &MessageUser, most: usize) -> String {
    match message.typed() {
        Some(typed) => first_line(typed, most),
        None => message
            .blocks
            .iter()
            .find_map(|block| match block {
                Block::Text(text) => Some(first_line(&text.text, most)),
                _ => None,
            })
            .unwrap_or_default(),
    }
}

/// `preview` 的收尾（施工 PV-5）：调的一方多取一个字，超过 [`PREVIEW_CHARS`] 个字的就是截过的，留 49 个字、去掉末尾空白、
/// 加「…」，总数仍不超过 [`PREVIEW_CHARS`]；没截的原样。以前不加，网页照写整句，看着像话说了一半。
fn clipped(line: String) -> String {
    if line.chars().count() <= PREVIEW_CHARS {
        return line;
    }
    let kept: String = line.chars().take(PREVIEW_CHARS - 1).collect();
    format!("{}…", kept.trim_end())
}

/// `text` 第一行不是空白的，截到 `most` 个字；都是空白的是空的。
fn first_line(text: &str, most: usize) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(|line| line.chars().take(most).collect())
        .unwrap_or_default()
}
