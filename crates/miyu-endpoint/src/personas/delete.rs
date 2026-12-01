//! 删人格（施工 P-3 下，`internal/blueprint/personas.md`「改」；施工 PE-1 从 `write.rs` 挪出来）：你那一层有的，整个目录挪进回收处
//! （`miyu_store::trash::personas`），回到下面那一层。你那一层没有的删不掉：包带的卸包才没了（施工 PE-9 撤掉了「只带它的出厂包
//! 连包卸掉」）。
//!
//! 记忆（设计 55 第三节第 6 条）：删的是你那一层、删完三层里都没有这个编号了的，记忆跟着进回收处
//! （`trash::personas::take_memory`），登记里开着的那一份放下；删的只是盖在下面一层上的，记忆不动。

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value as Json, json};

use miyu_store::layers::valid;
use miyu_store::recall::Room;
use miyu_store::trash;

use super::{TARGET, personas};
use crate::Core;
use crate::refusal::Refusal;
use crate::sessions::now;

/// `persona.delete` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DeleteParams {
    persona: String,
}

/// `persona.delete`：交回 `{"remains"}`：删完下面几层还有没有。你那一层没有的 `nothing_to_delete`。
pub(crate) async fn delete(core: &Arc<Core>, params: DeleteParams) -> Result<Json, Refusal> {
    if !valid(&params.persona) {
        return Err(Refusal::BAD_PARAMS);
    }
    let layers = personas(core);
    let (root, at) = (core.root.clone(), now());
    let logs = std::sync::Arc::clone(&core.memory.logs);
    let id = params.persona;
    tokio::task::spawn_blocking({
        let id = id.clone();
        move || {
            let dir = layers.home_dir(&id);
            if !dir.is_dir() {
                return Err(Refusal::NOTHING_TO_DELETE);
            }
            if let Err(error) = trash::personas::discard(&root, &dir, &id, at) {
                tracing::warn!(target: TARGET, kind = ?error.kind(), "persona not deleted");
                return Err(Refusal::INTERNAL);
            }
            if !layers.exists(&id) {
                logs.forget(&Room::Persona {
                    persona: id.clone(),
                });
                // 挪不成的记忆留在原处，人格照删：同编号再建时接着用。
                if let Err(error) = trash::personas::take_memory(&root, &id, at) {
                    tracing::warn!(target: TARGET, kind = ?error.kind(), "persona memory kept in place");
                }
            }
            Ok(())
        }
    })
    .await
    .map_err(|_| Refusal::INTERNAL)??;
    // 人起的编号不进运行日志（LG-1）。
    tracing::info!(target: TARGET, "persona deleted");
    let layers = personas(core);
    let remains = tokio::task::spawn_blocking(move || layers.exists(&id))
        .await
        .map_err(|_| Refusal::INTERNAL)?;
    Ok(json!({"remains": remains}))
}
