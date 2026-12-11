//! `notice.post {key, fields?}`（施工 VL-1，`internal/blueprint/extensions.md`「给人的通知」）：扩展给人发一条通知。那一句写在
//! 这个包自己的 `human/<语言>.json` 的 `said` 里，编号 `software/<包>/<名字>`，查法同工具结果里给人看的那一句（`provide/said.rs`
//! 的 `vet`）。要能力 `notify`（`connection/rights.rs`）。同一句 10 分钟内只推一次（[`super::Notices::package`]）。

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};

use miyu_kernel::event::Said;

use crate::Core;
use crate::hello::Caller;
use crate::refusal::Refusal;

/// `notice.post` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PostParams {
    key: String,
    #[serde(default)]
    fields: BTreeMap<String, String>,
}

/// `notice.post`：查过这一句、没被限流的推给订了 `notices` 的连接，回 `{"posted": true}`；同一句 10 分钟内推过的回
/// `{"posted": false}`，不算出错。
///
/// # Errors
///
/// 不是核心拉起的扩展的连接 `not_an_extension`；编号不是自己包的、包的英文那一份里没有这一句的 `bad_params`（`data.field` 是
/// `key`），字段和占位对不上的同样（`fields`）；读包的字的那个阻塞任务崩了的 `internal_error`。
pub(crate) async fn post(
    core: &Core,
    caller: &Caller,
    params: PostParams,
) -> Result<Value, Refusal> {
    let Some(package) = caller.package.clone() else {
        return Err(Refusal::NOT_AN_EXTENSION);
    };
    let said = Said {
        key: params.key,
        fields: params.fields,
    };
    let dir = core
        .system_packages()
        .iter()
        .find(|found| found.id == package)
        .map(miyu_store::packages::Found::files_dir);
    let (package, said, vetted) = tokio::task::spawn_blocking(move || {
        let vetted = crate::provide::said::vet(&package, dir, &said);
        (package, said, vetted)
    })
    .await
    .map_err(|_| Refusal::INTERNAL)?;
    match vetted {
        Ok(()) => {}
        Err("fields") => return Err(Refusal::bad_field("fields")),
        Err(_) => return Err(Refusal::bad_field("key")),
    }
    let posted = core.notices.package(&package, said, core.schedules().now());
    Ok(json!({"posted": posted}))
}
