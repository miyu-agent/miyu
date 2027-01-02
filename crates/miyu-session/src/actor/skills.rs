//! 回合开始再找一遍技能（施工 X-11 下，`crate::skills::Watch`）：放开只读的文件夹换成这一刻的，列表变了的交一份新的。

use std::future::Future;
use std::path::PathBuf;

use miyu_config::Values;
use miyu_kernel::facts::Present;
use miyu_kernel::id::ContentHash;
use miyu_kernel::session::Injection;
use miyu_store::resources::SourceError;

use super::Actor;
use crate::TARGET;
use crate::blocking::blocking;
use crate::skills;

/// 阻塞线程里找到的：开着的技能文件夹、认用过的技能的名字、要交的那一份（[`Listed`]）。
pub(super) type Looked = Result<(Vec<PathBuf>, skills::Names, Listed), SourceError>;

/// 技能目录这一轮怎么交给她。
pub(super) enum Listed {
    /// 旧摆法（快照 `layout` 0）：system 里钉着初版，变了的从尾巴交一份（模块 `skills`）。
    Tail(Option<Injection>),
    /// 施工 SF-1 起：这一刻列出来的那一块（一个都没有、关了的没有）；和快照里的不一样就换快照，由内核比着注入。
    Now(skills::Listing),
}

impl Actor {
    /// 照会话现在的快照（工具面、预设的编号、system 里那一块）和预设的几层再找一遍，全局开关照这一轮的配置 `values`（施工
    /// X-27）：交回在阻塞线程里找的那一件，不借 actor，和刷新人格并着等（施工 PERF-2：原来排在人格后面干等；人格真换了的照新快照再找一次）；
    /// 找回来的交给 [`Actor::skills_take`]。没交装了的软件包的、没有人格刷新那一份的什么都不找。
    pub(super) fn skills_turn(
        &self,
        present: &[Present],
        values: &Values,
    ) -> impl Future<Output = Option<Looked>> + Send + 'static {
        let asking = self.persona.as_ref().and_then(|refresh| {
            let watch = refresh.skills.clone()?;
            let wanted = refresh.snapshot.preset.as_ref().map(|pin| pin.id.clone());
            // 别的目录照这一轮的配置（施工 PT-2 外）：关着的不碰。
            let external = watch.external(values);
            Some((
                watch,
                external,
                refresh.resources.clone(),
                refresh.snapshot.tools.clone(),
                refresh.snapshot.skills.clone(),
                wanted.zip(refresh.presets.clone()),
                (refresh.images, refresh.venue.clone()),
                refresh.snapshot.layout,
            ))
        });
        let present = present.to_vec();
        let switches = crate::switches::of(values);
        // 关着的包（施工 UX-1 补）：它带的技能下一个回合就不列。
        let off = self
            .persona
            .as_ref()
            .and_then(|refresh| refresh.presets.as_ref())
            .map(crate::PresetPlaces::switched_off)
            .unwrap_or_default();
        async move {
            let (watch, external, resources, face, pinned, preset, (images, venue), layout) =
                asking?;
            let looked = blocking(move || {
                // 预设暂时读不出来时保留上一次的可见范围，不能把它当成全开。
                let file = match preset {
                    Some((id, places)) => {
                        let Some(file) =
                            places.file(&id, (images, venue.as_str()), (switches, off))
                        else {
                            return Ok(None);
                        };
                        Some(file)
                    }
                    None => None,
                };
                let looked = watch.look(&resources, &face, file.as_ref(), &external, layout)?;
                let listed = match layout {
                    0 => Listed::Tail(skills::tail(
                        &resources,
                        looked.listing.block.as_deref(),
                        pinned.as_deref(),
                        &present,
                    )?),
                    _ => Listed::Now(looked.listing),
                };
                Ok(Some((looked.shelves, looked.names, listed)))
            })
            .await;
            looked.transpose()
        }
    }

    /// 找回来的换上：权限策略、执行器（认用过的技能、沙盒）换上这一刻开着的技能文件夹；交回这一轮怎么交给她（[`Listed`]）。
    /// 读不了字的照旧，记一行。
    pub(super) fn skills_take(&mut self, looked: Option<Looked>) -> Option<Listed> {
        match looked? {
            Ok((shelves, names, listed)) => {
                self.guard.set_shelves(shelves.clone());
                self.tools.set_shelves(shelves, names);
                Some(listed)
            }
            Err(error) => {
                tracing::warn!(target: TARGET, error = %error, "skills not looked at");
                None
            }
        }
    }

    /// 技能目录变了的换快照（施工 SF-1，同压缩线那一步 `reline`）：这一刻列出来的 `now` 和快照里的不一样，拿现在的快照（这一轮
    /// 已经换过的就是换上的那一份）换掉技能那一格，造策略、存 blob、交给内核放着，交回新快照的哈希；内核换上时比着注入新的完整
    /// 目录，从有变无的说一句关闭。一样的、冻住的、换不成的照旧交回 `swapped`。
    pub(super) async fn reskill(
        &mut self,
        now: skills::Listing,
        swapped: Option<ContentHash>,
    ) -> Option<ContentHash> {
        let Some(refresh) = self.persona.as_ref().filter(|refresh| !refresh.frozen) else {
            return swapped;
        };
        if refresh.snapshot.skills == now.block && refresh.snapshot.skill_search == now.search {
            return swapped;
        }
        let mut new = refresh.snapshot.clone();
        new.skills = now.block;
        new.skill_search = now.search;
        let blobs = refresh.blobs.clone();
        let built = blocking(move || -> Result<_, String> {
            let policy = Box::new(new.policy().map_err(|error| error.to_string())?);
            let hash = blobs
                .put_durable(&new.to_bytes())
                .map_err(|error| error.to_string())?;
            Ok((new, policy, hash))
        })
        .await;
        match built {
            Ok((new, policy, hash)) => {
                tracing::info!(target: TARGET, "skills listing changed");
                self.session.stage_policy(*policy);
                if let Some(refresh) = self.persona.as_mut() {
                    refresh.snapshot = new;
                }
                Some(hash)
            }
            Err(error) => {
                tracing::warn!(target: TARGET, error = error.as_str(), "skills listing not changed");
                swapped
            }
        }
    }
}
