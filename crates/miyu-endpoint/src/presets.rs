//! 预设（施工 P-2 上，`internal/blueprint/presets.md`）：造会话时照「开会话时指定、配置」找预设、几层叠好；
//! `preset.list`、`preset.get`。找哪几层、怎么叠在 `miyu_store::presets`。

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use miyu_config::Words;
use miyu_policy::preset::{Chosen, Problem};
use miyu_session::PresetPlaces;
use miyu_store::human::Human;
use miyu_store::presets::{Found, PresetError, Presets};
use miyu_store::skills::Skill;
use miyu_store::slash::Command as Template;

use crate::Core;
use crate::config::methods::words;
use crate::hello::Peer;
use crate::personas::{label, remove};
use crate::refusal::Refusal;
use crate::settings::PresetSettings;

pub(crate) mod edits;
mod entry;
mod features;
pub(crate) mod overrides;
mod sections;
mod tokens;
pub(crate) mod write;

const TARGET: &str = "miyu::endpoint";

/// 看得到的几层预设：出厂、装着的软件包带的（施工 P-11 上）、你的（施工 SU-3 下）。
pub(crate) fn presets(core: &Core) -> Presets {
    Presets::new(&core.resources, &core.root)
        .with_packages(&crate::packages::folders(core))
        .with_groups(crate::packages::groups(&core.system_packages()))
        .with_homes(crate::packages::homes(&core.system_packages()))
}

/// 找新会话的预设：指定了的是它，不然照这时的 `preset.default`（系统配置，都没写的是出厂的 `full`）。指着没有
/// 的不悄悄换成别的（Y12）。在阻塞线程里读盘。
pub(crate) async fn resolve(core: &Core, wanted: Option<&str>) -> Result<Found, Refusal> {
    let id = match wanted {
        Some(id) => id.to_string(),
        None => default_of(core),
    };
    let presets = presets(core);
    let found = tokio::task::spawn_blocking(move || presets.find(&id)).await;
    match found {
        Ok(Ok(found)) => Ok(found),
        Ok(Err(error)) => Err(refusal(&error)),
        Err(_) => Err(Refusal::INTERNAL),
    }
}

/// 这时的 `preset.default`：配置里没写的是出厂的 `full`（施工 CC-1 从 [`resolve`] 挪出来，不写会话的
/// 命令菜单照它筛）。
pub(crate) fn default_of(core: &Core) -> String {
    PresetSettings::from(&core.config().resolved().values()).default
}

/// 交给会话的预设的几层和装了的功能（施工 P-2 下；施工 F-3 上起是功能）：改了预设的
/// 文件，开着的会话下一个回合换上。
pub(crate) fn places(core: &std::sync::Arc<Core>) -> PresetPlaces {
    // 扩展这时交的功能（施工 IM-6）每回合开始取一次：拿着核心的弱引用，会话活在核心里面。
    let weak = std::sync::Arc::downgrade(core);
    // 你写的工具说明的覆盖（施工 OV-1 上）：拼工具面时读一次盘。
    let weak_written = std::sync::Arc::downgrade(core);
    // 文件改动的版本（施工 OV-1 下）：盯上你那一层，会话回合开始比号。
    core.watch_edits();
    let weak_edits = std::sync::Arc::downgrade(core);
    // 关着的包（施工 UX-1 补）每回合开始照开关读一次。
    let weak_off = std::sync::Arc::downgrade(core);
    PresetPlaces {
        presets: presets(core),
        features: crate::scripts::features(core),
        offers: Some(miyu_session::OfferedFeatures(std::sync::Arc::new(
            move || {
                weak.upgrade()
                    .map(|core| core.extensions.offers.features_of())
                    .unwrap_or_default()
            },
        ))),
        off: Some(miyu_session::SwitchedOff(std::sync::Arc::new(move || {
            weak_off
                .upgrade()
                .map(|core| core.packages_off())
                .unwrap_or_default()
        }))),
        edits: Some(miyu_session::prefix::EditsVersion(std::sync::Arc::new(
            move || weak_edits.upgrade().map_or(0, |core| core.edits.version()),
        ))),
        overrides: Some(miyu_session::ToolOverrides(std::sync::Arc::new(
            move || {
                weak_written
                    .upgrade()
                    .map(|core| std::sync::Arc::new(overrides::of(&core).merged))
                    .unwrap_or_default()
            },
        ))),
    }
}

/// 找好的预设换成造会话要的：带上这时的全局开关（施工 X-27），算好装了、没开的功能（施工 F-3 上）。
pub(crate) fn chosen(core: &Core, found: Found) -> Chosen {
    let features = crate::scripts::features(core);
    // 关着的包扣下（施工 U23 末上；UX-1 补起照包的开关）。
    let file = found
        .file
        .following(switches(core))
        .switching_off(core.packages_off());
    Chosen::new(found.id, file, &features)
}

/// 预设 `preset` 开没开包 `package`（施工 J-1 上：她建的定时任务到点时照会话现在的预设判）：包的功能里装着、
/// 没被关掉的有一个就算开。没有预设的（以前的会话）都开着；无工具（空的编号）、找不到的预设、没装的包算关。
pub(crate) fn package_on(core: &Core, preset: Option<&str>, package: &str) -> bool {
    let Some(preset) = preset else {
        return true;
    };
    let Ok(found) = presets(core).find(preset) else {
        return false;
    };
    let chosen = chosen(core, found);
    crate::scripts::features(core)
        .iter()
        .filter(|feature| feature.package == package)
        .any(|feature| !chosen.off.contains(&feature.id))
}

/// 这时配置里写了的全局开关（施工 X-27，`miyu_session::switches`）：照配置服务最近换上的
/// 那一份读，不拿配置服务的锁。
pub(crate) fn switches(core: &Core) -> std::collections::BTreeMap<String, bool> {
    let now = core.hub.current();
    miyu_session::switches::of(&now.borrow().resolved().values())
}

/// 找预设出的错照协议说：编号不合写法的参数不对，哪一层都没有的 `unknown_preset`，写错了的 `preset_invalid`（`data.problem`
/// 写明哪一层、哪个文件第几行），读不了的是内部出错。
fn refusal(error: &PresetError) -> Refusal {
    match error {
        PresetError::BadId(_) => Refusal::BAD_PARAMS,
        PresetError::NotFound(_) => Refusal::UNKNOWN_PRESET,
        PresetError::Invalid(..) => Refusal::preset_invalid(error.to_string()),
        PresetError::Unreadable(..) => {
            tracing::warn!(target: TARGET, error = %error, "preset unreadable");
            Refusal::INTERNAL
        }
    }
}

/// 同 [`refusal`]，写错了的多带一句照 `words` 的语言的 `message` 和第几行（施工 P-3 补）：`preset.get`、`preset.set` 用。
pub(crate) fn told(error: &PresetError, words: Option<&Human>) -> Refusal {
    let refused = refusal(error);
    match (error, words) {
        (PresetError::Invalid(_, _, problem), Some(words)) => {
            refused.telling(sentence(problem, words), problem.line)
        }
        _ => refused,
    }
}

/// 写错了的那一处照 `words` 的语言说（施工 P-3 补；再补起 `preset.list` 也用）。
fn sentence(problem: &Problem, words: &Human) -> Option<String> {
    let key = format!("preset-problems/{}", problem.code.as_str());
    Words::sentence(words, &key, &[("detail", problem.detail.as_str())])
}

/// 列表里写错了的一项（施工 P-3 再补）：`problem` 照 `words` 的语言说，知道第几行的带 `line`，同 `data.message`、`data.line`；
/// 没有字的、读不了的照原话。
fn listed_problem(id: &str, error: &PresetError, words: Option<&Human>) -> Value {
    let mut item = json!({"preset": id, "problem": error.to_string()});
    if let (PresetError::Invalid(_, _, problem), Some(words)) = (error, words) {
        if let Some(message) = sentence(problem, words) {
            item["problem"] = json!(message);
        }
        if let Some(line) = problem.line {
            item["line"] = json!(line);
        }
    }
    item
}

/// `preset.list`：几层里所有的预设，定死的（全部功能、无功能，施工 FP-1）排在最前面，其余照编号排；定死的之间也照编号，
/// `full` 在 `none` 前面。每个带名字、说明（照这个连接的语言挑）；写错了的带 `problem`（照这个连接的
/// 语言说，知道第几行的带 `line`，施工 P-3 再补）、不带名字和说明。来自哪几层不往外给（施工 P-3 补）。读得出的带 `tokens`
/// （施工 DM-4，[`tokens`]），备不出来的、一个列表里一共估了一秒还没估完的不带（施工 PR-12）。
pub(crate) async fn list(core: &Arc<Core>, peer: Peer) -> Result<Value, Refusal> {
    let said = words(core, peer.language).ok();
    let presets = presets(core);
    let mut read = tokio::task::spawn_blocking(move || {
        presets
            .ids()
            .into_iter()
            .map(|id| {
                let found = presets.find(&id);
                (id, found)
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|_| Refusal::INTERNAL)?;
    // 排序是稳的：定死的挪到前面，各自照原来的编号先后。
    read.sort_by_key(|(_, found)| !found.as_ref().is_ok_and(|found| found.file.fixed));
    // 先估、有时限（施工 PR-12）：写错了的不估。
    let readable: Vec<String> = read
        .iter()
        .filter(|(_, found)| found.is_ok())
        .map(|(id, _)| id.clone())
        .collect();
    let tokens = tokens::of_all(core, peer, &readable).await;
    let mut listed = Vec::with_capacity(read.len());
    for (id, found) in read {
        listed.push(match found {
            Ok(found) => {
                let mut item = json!({
                    "preset": id,
                    "name": label(found.file.name.as_ref(), peer.language),
                    "summary": label(found.file.summary.as_ref(), peer.language),
                    "icon": found.file.icon,
                });
                fixed(&mut item, &found);
                if let Some(tokens) = tokens.get(&id) {
                    item["tokens"] = json!(tokens);
                }
                item
            }
            Err(error) => listed_problem(&id, &error, said.as_ref()),
        });
    }
    Ok(json!({"presets": listed}))
}

/// 定死的预设多一格 `fixed: true`（施工 FP-1，`preset.list`、`preset.get`）：头照它不给改、不给删；别的不带这一格。
fn fixed(item: &mut Value, found: &Found) {
    if found.file.fixed {
        item["fixed"] = json!(true);
    }
}

/// 开会话的 `preset`（施工 P-16 下）：没写的照默认（没有），写 `null` 的是无工具，内部记成空的编号（同换预设时内核记的）。
///
/// # Errors
///
/// 写了空字：`bad_params`（空的编号留给无工具）。
pub(crate) fn opening(preset: Option<Option<String>>) -> Result<Option<String>, Refusal> {
    match preset {
        Some(Some(id)) if id.is_empty() => Err(Refusal::BAD_PARAMS),
        Some(id) => Ok(Some(id.unwrap_or_default())),
        None => Ok(None),
    }
}

/// 会话信息里写预设（施工 P-16 下）：无工具的（内部是空的编号）写 `preset: null`、`no_tools: true`，别的照编号。
pub(crate) fn shown(reply: &mut Value, preset: &str) {
    if preset.is_empty() {
        reply["preset"] = Value::Null;
        reply["no_tools"] = json!(true);
    } else {
        reply["preset"] = json!(preset);
    }
}

/// `preset.get` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GetParams {
    preset: String,
}

/// `preset.get`：叠好的样子（施工 P-3 补：只给人要看的）。名字、说明照这个连接的语言挑；`unlisted` 是叠好以后的（几层都没写的
/// 是 `on`）；`unattended_steps` 是叠好以后 `[limits]` 写的数，几层都没写的是 `null`（照出厂的 500，施工 AE-1）；`features` 是一个个功能，各带下面的工具（施工 F-3 下，`features.rs`）；删了会怎样（`remove`，同人格）。来自哪几层
/// 不往外给。
pub(crate) async fn get(core: &Core, peer: Peer, params: GetParams) -> Result<Value, Refusal> {
    let said = words(core, peer.language).ok();
    let presets = presets(core);
    let found = tokio::task::spawn_blocking(move || presets.find(&params.preset))
        .await
        .map_err(|_| Refusal::INTERNAL)?
        .map_err(|error| told(&error, said.as_ref()))?;
    let carried = carried(core).await;
    Ok(describe(core, &found, peer.language, &carried))
}

/// 用得上的技能（施工 X-11 上）、模板命令（施工 X-14 上）：功能表照它们一个列一个功能。
pub(super) struct Carried {
    pub(super) skills: Vec<Skill>,
    pub(super) commands: Vec<Template>,
    /// 扩展声明的命令（施工 X-14 下）。
    pub(super) declared: Vec<crate::commands::Declared>,
}

/// 找 [`Carried`]：碰磁盘，在阻塞线程里找；找不成的当没有。
pub(super) async fn carried(core: &Core) -> Carried {
    let (packages, root) = (core.packages_of(), core.root.clone());
    let external = crate::skills::external(core);
    let skills = tokio::task::spawn_blocking(move || {
        miyu_store::skills::find(&packages, &root, &external).0
    })
    .await
    .unwrap_or_default();
    Carried {
        skills,
        commands: crate::commands::template_commands(core).await,
        declared: crate::commands::declared_commands(core),
    }
}

/// 叠好的一个预设照 `preset.get` 写（`preset.set` 的回应也是它，施工 P-3 中），名字、说明照语言 `language` 挑。`sections` 是同一些
/// 功能分好组、排好先后（施工 FG-1，`sections.rs`），原来的格一个不动。
fn describe(core: &Core, found: &Found, language: &str, carried: &Carried) -> Value {
    let entries = features::listed(core, found, language, carried);
    let sections = sections::sections(&entries, &sections::Shelf::of(core, language));
    let features: Vec<Value> = entries.iter().map(entry::Entry::listed).collect();
    let mut described = json!({
        "preset": found.id,
        "name": label(found.file.name.as_ref(), language),
        "summary": label(found.file.summary.as_ref(), language),
        "icon": found.file.icon,
        "unlisted": found.file.unlisted().as_str(),
        "unattended_steps": found.file.unattended_steps,
        "features": features,
        "sections": sections,
        "remove": remove(&found.layers),
    });
    fixed(&mut described, found);
    described
}
