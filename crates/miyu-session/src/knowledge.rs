//! 她查知识库（施工 K-1 下，`internal/blueprint/knowledge.md`「怎么走」第六条）：查得到哪几个库、知识库的端口；她的 system 里
//! 列出来的那一块（施工 K-1 补，「列出来的那一块」）；她写知识库在 `knowledge/write.rs`（施工 K-3，第七条）。
//!
//! 查核心一份的全部库，人格的 `persona.toml` 写了
//! `[knowledge] bases` 的只要列着的、在的那几个（19 N11）。照这一刻的目录和人格文件算：建了库、改了人格，下一次就照新的。
//! 一个都查不到的会话工具面上没有两件工具（2026-10-12 项目主人定），回合开始照 [`Shelves::listed`] 再判一次。碰磁盘的在阻塞
//! 线程里做。搜的时候照意思找（施工 K-2，`knowledge.md`「怎么走」第四条）：同记忆，问句照这一轮的配置算向量，搜完在后台补
//! 搜过的几个库缺的向量。搜不等补索引（施工 KB-1）：照现有的索引搜，要补的多的排后台，结果带「还在建」。

pub(crate) mod recall;
mod write;

use std::path::PathBuf;
use std::sync::Arc;

use miyu_policy::preset::KNOWLEDGE;
use miyu_store::knowledge::{Knowledge, KnowledgeError, Meaning, PendingSearch, Skipped};
use miyu_store::personas::{PersonaError, Personas};
use miyu_store::resources::{ResourceRoot, SourceError};
use miyu_tool::load::{self, say};
use miyu_tool::{
    KB_HITS, KbFound, KbHit, KbPage, KbRefused, KbSave, KbTrashed, KbWritten, KnowledgePort,
    Pending,
};

use crate::TARGET;
use crate::agents::Reach;
use crate::blocking::blocking;
use crate::config::TurnConfig;
use crate::memory::{Query, Using, Vectors};

/// system 里最多列几个库（施工 K-1 补）：多的末尾一句说还有几个，`kb_search` 照样搜得到。免得库多了 system 一直涨。
const LISTED: usize = 20;

/// 她查得到的一个库，列出来的样子：编号、名字（没写的照编号）、一句说明（没写的空着）。
pub(crate) struct Listed {
    id: String,
    name: String,
    description: String,
}

/// 造一个会话的 [`Shelves`] 要的（施工 K-2 起放进一格）：核心一份的知识库、人格和它的几层、这台机器的家目录（删的挪进它的回收站，施工 K-3）、核心一份的算向量的（施工 K-2，没有的只走关键词）。
pub(crate) struct Shelving {
    pub(crate) knowledge: Arc<Knowledge>,
    pub(crate) persona: Option<String>,
    pub(crate) personas: Personas,
    pub(crate) home: Option<PathBuf>,
    pub(crate) vectors: Option<Arc<Vectors>>,
    /// 自动想起要的字（施工 K-6 下，`knowledge/recall.rs`）：读不出来的这个会话不自动想起。
    pub(crate) recall: Option<Arc<recall::RecallTexts>>,
}

/// 一个会话查知识库要的：[`Shelving`] 的那几样。
pub(crate) struct Shelves {
    knowledge: Arc<Knowledge>,
    persona: Option<String>,
    personas: Personas,
    home: Option<PathBuf>,
    vectors: Option<Arc<Vectors>>,
    recall: Option<Arc<recall::RecallTexts>>,
}

impl Shelves {
    /// 会话的知识库。
    pub(crate) fn new(shelving: Shelving) -> Shelves {
        let Shelving {
            knowledge,
            persona,
            personas,
            home,
            vectors,
            recall,
        } = shelving;
        Shelves {
            knowledge,
            persona,
            personas,
            home,
            vectors,
            recall,
        }
    }

    /// 照这一轮的配置 `config` 算向量要的（施工 K-2）。
    pub(crate) fn using(&self, config: &TurnConfig) -> Using {
        Using {
            config: Arc::clone(config),
        }
    }

    /// 换了人格（施工 P-13）：同一个会话照人格 `persona` 收窄。碰磁盘，在阻塞线程里调。
    pub(crate) fn recast(&self, persona: Option<String>) -> Shelves {
        Shelves {
            knowledge: Arc::clone(&self.knowledge),
            persona,
            personas: self.personas.clone(),
            home: self.home.clone(),
            vectors: self.vectors.clone(),
            recall: self.recall.clone(),
        }
    }

    /// 载入的会话的知识库：人格照它收窄（碰磁盘，在阻塞线程里）。
    pub(crate) async fn loaded(shelving: Shelving) -> Arc<Shelves> {
        blocking(move || Arc::new(Shelves::new(shelving))).await
    }

    /// 人格收窄成哪几个（`[knowledge] bases`）：没人格的、没写的、人格的文件没了的（会话照快照接着用）都是没有。
    ///
    /// # Errors
    ///
    /// 人格的文件读不了：为什么。
    fn narrowing(&self) -> Result<Option<Vec<String>>, String> {
        let Some(persona) = &self.persona else {
            return Ok(None);
        };
        match self.personas.find(persona) {
            Ok(found) => Ok(found.file.knowledge),
            Err(PersonaError::NotFound(_)) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    /// 她这一刻查得到的库：在的，照编号排；人格收窄的只留列着的、在的那几个，照列的先后。人格的文件没了的（会话照
    /// 快照接着用）当没收窄。
    ///
    /// # Errors
    ///
    /// 知识库的目录、人格的文件读不了：为什么。
    pub(crate) fn bases(&self) -> Result<Vec<String>, String> {
        let ids = self.knowledge.ids().map_err(|error| error.to_string())?;
        Ok(match self.narrowing()? {
            Some(listed) => {
                let mut kept: Vec<String> = Vec::new();
                for id in listed {
                    if ids.contains(&id) && !kept.contains(&id) {
                        kept.push(id);
                    }
                }
                kept
            }
            None => ids,
        })
    }

    /// 知识库的几件给到哪一步（施工 K-3 修）：查得到的 `listed` 不是空的五件都给；空的、人格收窄了的一件都不给（收窄了的建
    /// 不了库）；空的、没收窄的只给 `kb_save`。人格的文件读不了的当没收窄（同 [`Shelves::bases`]）。碰磁盘，在阻塞线程里调。
    pub(crate) fn reach(&self, listed: &[Listed]) -> Reach {
        match (listed.is_empty(), self.narrowing()) {
            (false, _) => Reach::All,
            (true, Ok(Some(_))) => Reach::Nothing,
            (true, _) => Reach::Save,
        }
    }

    /// 她这一刻查得到的库，带着名字、说明（施工 K-1 补），先后同 [`Shelves::bases`]。工具面上给不给两件工具照它是不是空的
    /// （施工 K-1 下）。读不了的当一个都没有、记一行：造会话时用，回合开始换快照前再判（[`Shelves::read_listed`]）。
    pub(crate) fn listed(&self) -> Vec<Listed> {
        self.read_listed().unwrap_or_else(|error| {
            tracing::warn!(target: TARGET, error = error.as_str(), "knowledge unreadable");
            Vec::new()
        })
    }

    /// 同 [`Shelves::listed`]，读不了的交回原话（施工 YC-2）：回合开始换快照照它，读不了的照快照里的不动。原来当一个都没有，
    /// 工具面上两件知识库工具跟着没了、缓存全断，下一轮读得了又换回来。
    ///
    /// # Errors
    ///
    /// 库的目录、人格的收窄、哪个库的名字读不了。
    pub(crate) fn read_listed(&self) -> Result<Vec<Listed>, String> {
        self.bases().and_then(|bases| {
            bases
                .into_iter()
                .map(|id| {
                    let (name, description) = self
                        .knowledge
                        .title(&id)
                        .map_err(|error| error.to_string())?;
                    Ok(Listed {
                        id,
                        name,
                        description,
                    })
                })
                .collect::<Result<Vec<Listed>, String>>()
        })
    }
}

/// 她的 system 里列出来的那一块（施工 K-1 补，`knowledge.md`「列出来的那一块」）：头一行，一个库一行（有说明的
/// `- 编号: 名字 — 说明`，没说明的 `- 编号: 名字`，名字就是编号的 `- 编号`），最多 [`LISTED`] 个，多的末尾一句。字从资源目录
/// 的 `software/knowledge/list/` 读，名字、说明照模板转义。一个都没有的没有这一块。
///
/// # Errors
///
/// 哪一份字读不出来、写法不对：安装坏了，照随核心附带的字读不出来报。
pub(crate) fn listing(
    resources: &ResourceRoot,
    listed: &[Listed],
) -> Result<Option<String>, SourceError> {
    if listed.is_empty() {
        return Ok(None);
    }
    let text = |name: &str, fields: &[&str]| {
        load::text(resources.path(), KNOWLEDGE, "list", name, fields).map_err(|error| {
            SourceError::Read {
                path: error.file,
                error: std::io::Error::new(std::io::ErrorKind::InvalidData, error.why),
            }
        })
    };
    let line = |template: &miyu_kernel::template::Template, fields: &[(&str, &str)]| {
        say(template, fields).trim_end().to_string()
    };
    let (base, named, bare) = (
        text("base", &["id", "name", "description"])?,
        text("named", &["id", "name"])?,
        text("bare", &["id"])?,
    );
    let mut lines = vec![line(&text("open", &[])?, &[])];
    for one in listed.iter().take(LISTED) {
        lines.push(match (one.name == one.id, one.description.is_empty()) {
            (_, false) => line(
                &base,
                &[
                    ("id", &one.id),
                    ("name", &one.name),
                    ("description", &one.description),
                ],
            ),
            (false, true) => line(&named, &[("id", &one.id), ("name", &one.name)]),
            (true, true) => line(&bare, &[("id", &one.id)]),
        });
    }
    if listed.len() > LISTED {
        let count = (listed.len() - LISTED).to_string();
        lines.push(line(&text("more", &["count"])?, &[("count", &count)]));
    }
    Ok(Some(lines.join("\n")))
}

/// 交给几件工具的端口：每次调用造一个，照这一刻算查得到哪几个；照意思找照这一轮的配置 `config`（`models.embedding`，
/// 施工 K-2）。核心没交知识库的会话没有。
pub(crate) fn port(
    shelves: Option<&Arc<Shelves>>,
    config: &TurnConfig,
) -> Option<Arc<dyn KnowledgePort>> {
    let shelves = shelves?;
    Some(Arc::new(Port {
        shelves: Arc::clone(shelves),
        using: shelves.using(config),
    }))
}

struct Port {
    shelves: Arc<Shelves>,
    using: Using,
}

impl KnowledgePort for Port {
    fn search<'a>(
        &'a self,
        query: String,
        kb: Option<String>,
    ) -> Pending<'a, Result<KbFound, KbRefused>> {
        let (shelves, using) = (Arc::clone(&self.shelves), self.using.clone());
        Box::pin(async move {
            let near = match &shelves.vectors {
                Some(vectors) => vectors.query(&using, &query).await,
                None => None,
            };
            let searching = Arc::clone(&shelves);
            let (found, searched) =
                blocking(move || search(&searching, &query, kb, near.as_ref())).await?;
            fill(&shelves, &using, searched);
            Ok(found)
        })
    }

    fn read<'a>(
        &'a self,
        kb: String,
        path: String,
        page: usize,
    ) -> Pending<'a, Result<KbPage, KbRefused>> {
        let shelves = Arc::clone(&self.shelves);
        Box::pin(async move { blocking(move || read(&shelves, kb, path, page)).await })
    }

    fn save<'a>(&'a self, save: KbSave) -> Pending<'a, Result<KbWritten, KbRefused>> {
        let shelves = Arc::clone(&self.shelves);
        Box::pin(async move { blocking(move || write::save(&shelves, save)).await })
    }

    fn edit<'a>(
        &'a self,
        kb: String,
        path: String,
        old: String,
        new: String,
    ) -> Pending<'a, Result<KbWritten, KbRefused>> {
        let shelves = Arc::clone(&self.shelves);
        Box::pin(async move { blocking(move || write::edit(&shelves, kb, path, &old, &new)).await })
    }

    fn delete<'a>(&'a self, kb: String, path: String) -> Pending<'a, Result<KbTrashed, KbRefused>> {
        let shelves = Arc::clone(&self.shelves);
        Box::pin(async move { blocking(move || write::delete(&shelves, kb, path)).await })
    }
}

/// 搜：写了 `kb` 的只搜它（她查不到的当没有），没写的搜她查得到的全部；有问句的向量 `near` 的两路合（施工 K-2）。不等补
/// （施工 KB-1）：要补的多的排后台。交回搜到的和搜过哪几个库。
fn search(
    shelves: &Shelves,
    query: &str,
    kb: Option<String>,
    near: Option<&Query>,
) -> Result<(KbFound, Vec<String>), KbRefused> {
    let bases = shelves.bases().map_err(KbRefused::Failed)?;
    let only = match kb {
        Some(kb) if bases.contains(&kb) => vec![kb],
        Some(kb) => return Err(KbRefused::NoBase(kb)),
        None => bases,
    };
    let meaning = near.map(|near| Meaning {
        model: &near.model,
        vector: &near.vector,
    });
    let PendingSearch {
        hits,
        skipped,
        pending,
        partial,
    } = shelves
        .knowledge
        .search_pending(query, Some(&only), KB_HITS, meaning)
        .map_err(|error| failed(&error))?;
    report(&skipped);
    later(&shelves.knowledge, &pending);
    let hits = hits
        .into_iter()
        .map(|hit| KbHit {
            kb: hit.kb,
            path: hit.path,
            heading: hit.heading,
            page: hit.page,
            text: hit.text,
        })
        .collect();
    Ok((KbFound { hits, partial }, only))
}

/// 要补的 `ids` 排进后台的队列，起一个阻塞线程补（已经有活计在跑的当场退，那一个会看见新排的）；同协议那一头
/// （`miyu-endpoint` 的 `knowledge.rs`）。跳过的记一行，补不了的记原因码：库名、路径不进日志。
fn later(knowledge: &Arc<Knowledge>, ids: &[String]) {
    if ids.is_empty() {
        return;
    }
    knowledge.schedule(ids);
    let running = Arc::clone(knowledge);
    tokio::task::spawn_blocking(move || {
        let (skipped, problems) = running.run_running();
        report(&skipped);
        for reason in problems {
            tracing::warn!(target: TARGET, reason, "knowledge background catch-up failed");
        }
    });
}

/// 几个库在后台补缺的向量：搜过的（施工 K-2，同记忆的「搜的时候补」）、自动想起的（K-6 下）。一个库同一时刻只有一个在补，
/// `off` 的不补。
fn fill(shelves: &Shelves, using: &Using, searched: Vec<String>) {
    let Some(vectors) = &shelves.vectors else {
        return;
    };
    for id in searched {
        let index = shelves.knowledge.index_of(&id);
        vectors.fill_knowledge(using, format!("kb {id}"), index);
    }
}

/// 读一页：库得是她查得到的。
fn read(shelves: &Shelves, kb: String, path: String, page: usize) -> Result<KbPage, KbRefused> {
    let bases = shelves.bases().map_err(KbRefused::Failed)?;
    if !bases.contains(&kb) {
        return Err(KbRefused::NoBase(kb));
    }
    match shelves.knowledge.read(&kb, &path, page) {
        Ok(found) => Ok(KbPage {
            text: found.text,
            page: found.page,
            pages: found.pages,
        }),
        Err(KnowledgeError::BadPage) => Err(KbRefused::NoPage(page)),
        Err(error) => Err(refused(error, kb, path)),
    }
}

/// 知识库那一层的错写成她看的拒绝：库 `kb` 里的 `path` 那一篇。读不了、写不进的照实说，记一行。
fn refused(error: KnowledgeError, kb: String, path: String) -> KbRefused {
    match error {
        KnowledgeError::UnknownBase => KbRefused::NoBase(kb),
        KnowledgeError::UnknownDocument => KbRefused::NoDocument(kb, path),
        KnowledgeError::Exists => KbRefused::Exists(kb, path),
        KnowledgeError::TooLarge => KbRefused::TooLarge(path),
        KnowledgeError::NoMatch => KbRefused::NoMatch(path),
        KnowledgeError::Ambiguous(count) => KbRefused::Ambiguous(path, count),
        KnowledgeError::Trash(why) => KbRefused::Trash(path, why),
        KnowledgeError::ReadOnly => KbRefused::ReadOnly(kb),
        KnowledgeError::Packaged => KbRefused::Packaged(kb),
        KnowledgeError::NotText => KbRefused::NotText(path),
        error => failed(&error),
    }
}

/// 读不了：照实说，记一行。
fn failed(error: &KnowledgeError) -> KbRefused {
    tracing::warn!(target: TARGET, error = %error, "knowledge failed");
    KbRefused::Failed(error.to_string())
}

/// 跳过的文档记一行（`knowledge.md`「怎么走」第三条第 4 款）。
pub(crate) fn report(skipped: &[Skipped]) {
    for one in skipped {
        tracing::warn!(target: TARGET, kb = one.kb.as_str(), reason = one.reason.code(), "knowledge document skipped");
    }
}
