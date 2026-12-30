//! 下一次请求会发的工具（施工 S-T，`session.tools`）：照回合开始换快照那一套（[`super::look`]）看一遍，人格、预设、目录、
//! 知识库换了的照换了以后的算，没换的照现在的快照。只看不换：换不换照旧等回合开始。看的这一遍在阻塞线程里，不挡收件箱。

use tokio::sync::oneshot;

use miyu_policy::Snapshot;

use super::recast::Wanted;
use super::{Actor, Seen, look};
use crate::blocking::blocking;

impl Actor {
    /// 交回下一次请求会发的工具。没有人格快照的（测试里造的）是空的；裸的（整理会话）照现在的快照。
    pub(in crate::actor) fn next_tools(&self, reply: oneshot::Sender<Vec<String>>) {
        let Some(refresh) = self.persona.clone() else {
            super::super::answer(reply, Vec::new());
            return;
        };
        if !super::follows_files(&refresh) {
            super::super::answer(reply, offered(&refresh.snapshot));
            return;
        }
        let values = self.config.current().resolved.values();
        let now = refresh.tools.edition();
        let asked = self
            .tools
            .hooks()
            .map(|(port, session)| port.appended(session.as_str()))
            .unwrap_or_default();
        let project = self.session.project().map(str::to_string);
        let wanted = Wanted::of(&self.session, &refresh.snapshot, refresh.child);
        // 文件改过的照改过的算（施工 OV-1 下）。
        let edited = refresh
            .presets
            .as_ref()
            .map_or(0, crate::open::PresetPlaces::edits)
            > refresh.prefix.seen();
        // 装箱再交给 tokio（施工 LW-21）：没装箱的 future 在交进任务的路上要在栈上拷好几份。
        tokio::spawn(Box::pin(async move {
            let tools = blocking(move || {
                let mut snapshot = match look(
                    &refresh,
                    &values,
                    &now,
                    (asked, project, wanted, edited, false),
                    None,
                ) {
                    Seen::Swapped(snapshot, ..) => snapshot,
                    _ => refresh.snapshot.clone(),
                };
                if let Some(watch) = &refresh.skills
                    && let Some(pin) = &snapshot.preset
                    && let Some(places) = &refresh.presets
                    && let Some(file) = places.file(
                        &pin.id, (refresh.images, refresh.venue.as_str()),
                        (crate::switches::of(&values), places.switched_off()),
                    )
                {
                    if file.search_skills() {
                        match watch.look(&refresh.resources, &snapshot.tools, Some(&file), &watch.external(&values), snapshot.layout) {
                            Ok(looked) => snapshot.skill_search = looked.listing.search,
                            Err(error) => tracing::warn!(target: crate::TARGET, error = %error, "skills not looked at"),
                        }
                    } else {
                        snapshot.skill_search = None;
                    }
                }
                offered(&snapshot)
            })
            .await;
            super::super::answer(reply, tools);
        }));
    }
}

fn offered(snapshot: &Snapshot) -> Vec<String> {
    snapshot.sent_names()
}
