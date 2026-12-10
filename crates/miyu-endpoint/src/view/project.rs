//! 把一页日志算成条目（施工 9-8 中，`internal/blueprint/view.md`「`view.page`」）：投影要的字、改了多少行的端口，在这里照
//! 资源目录和 blob 接上。投影本身是纯逻辑，在 `miyu-view`。

use std::sync::Arc;

use miyu_kernel::event::{Event, FileChanged, Said};
use miyu_store::blob::Blobs;
use miyu_store::human::Human;
use miyu_store::resources::ResourceRoot;
use miyu_view::{Face, Kinds, Lines, Projector, Texts, Words};

use crate::diffs;
use crate::human::extensions::Extensions;

/// 工具的分类：资源目录里的 `core/view.json`。
const KINDS: &str = "core/view.json";

/// 读不成投影要的字：哪一份、为什么，记进运行日志。
#[derive(Debug)]
pub(super) struct Unreadable(pub(super) String);

/// 一种语言的字：照 [`Human`] 交给投影。
struct HumanWords(Human);

impl Words for HumanWords {
    fn face(&self, name: &str) -> Option<Face> {
        self.0.tool(name).map(|face| Face {
            name: face.name.clone(),
            subject: face.subject.clone(),
        })
    }

    fn say(&self, said: &Said) -> Option<String> {
        self.0.say(said)
    }
}

/// 改了多少行：照效果里的原文、blob 算，和 `view.detail` 的差异同一个算法。
struct BlobLines(Blobs);

impl Lines for BlobLines {
    fn count(&self, changed: &FileChanged) -> Option<(u64, u64)> {
        let (then, now) = diffs::sides(&self.0, changed).ok()?;
        let whole = diffs::unified(&then, &now).ok()?;
        Some((
            u64::try_from(whole.added).ok()?,
            u64::try_from(whole.removed).ok()?,
        ))
    }
}

/// 照资源目录 `resources` 读投影要的字：`language` 一份、英文一份（后面都并进 `extensions` 自己的说法，施工 PK-H1），工具的
/// 分类，这台机器的家目录。
pub(super) fn texts(
    resources: &ResourceRoot,
    language: &str,
    extensions: &Extensions,
) -> Result<Texts, Unreadable> {
    let load = |language: &str| {
        Human::load(resources, language)
            .map(|human| HumanWords(extensions.add_to(human, language)))
            .map_err(|error| Unreadable(error.to_string()))
    };
    let path = resources.path().join(KINDS);
    let kinds: Kinds = std::fs::read_to_string(&path)
        .map_err(|error| Unreadable(format!("{}: {error}", path.display())))
        .and_then(|text| {
            serde_json::from_str(&text)
                .map_err(|error| Unreadable(format!("{}: {error}", path.display())))
        })?;
    Ok(Texts {
        local: Box::new(load(language)?),
        english: Box::new(load("en")?),
        kinds,
        home: std::env::home_dir().map(|home| home.to_string_lossy().into_owned()),
        skills: std::collections::BTreeMap::new(),
        tools: std::collections::BTreeMap::new(),
        subjects: std::collections::BTreeMap::new(),
        packages: std::collections::BTreeMap::new(),
        language: language.to_string(),
        providers: std::collections::BTreeMap::new(),
    })
}

/// 喂过这一页的投影：照 `earlier`（切点前的日志，照序号）学派出去的任务和人格、预设、权限级别，把这一页的事件 `page` 喂一遍
/// （[`Projector::feed_page`]）。
pub(super) fn fed(
    texts: Arc<Texts>,
    blobs: Blobs,
    earlier: &[Event],
    page: &[&Event],
) -> Projector {
    let mut projector = fresh(texts, blobs);
    projector.feed_page(earlier, page);
    projector
}

/// 还没喂过的投影：字照 `texts`，改了多少行照 `blobs` 算（导出整份喂的也用它，`view/whole.rs`）。
pub(super) fn fresh(texts: Arc<Texts>, blobs: Blobs) -> Projector {
    Projector::new(texts, Some(Arc::new(BlobLines(blobs))))
}
