//! 启用、停用（施工 PK-12，`internal/blueprint/cli/pkg.md`）：`miyu pkg enable <编号>…`、`miyu pkg disable <编号>…` 照写的先后一个
//! 一个发 `package.enable`、`package.disable`（同网页「软件包」页上的开关），做成一个印一行「已启用 <编号>」「已停用 <编号>」，
//! `--format json` 的一个印一行回应（同 `package.list` 的一项）。被拒的照核心的话说（没有这个包的说「未找到软件包」），退出码
//! 1，后面的不做。出厂的包能不能停、停了是什么样，照核心。
//!
//! 启用时要的能力还有没批的（核心拒 `needs_approval`，`data.capabilities` 是没批的那几样），照装好以后问「打开？」那一套
//! （`open.rs`）：列出这几样（名字、说明照 `package.info` 的 `capabilities`），空一行问「启用 '<编号>' 并批准它需要的能力？」，答是的
//! 带上 `approve` 再发一次，印批了哪些；`--yes` 当是，不列不问。答不、标准输入关着的不批，照核心那一次的回应报。

use std::io::{BufRead, Write};

use serde_json::{Value, json};

use super::{PkgPlan, approve, confirm, lines, open, refused};
use crate::ask::Format;
use crate::config::columns;
use crate::diagnostic;
use crate::exit;
use crate::language::{Language, PlanLabel};
use crate::link;
use crate::rpc::Rpc;
use crate::shown::say;

/// `miyu pkg enable <编号>…`。
pub(super) async fn enable(
    rpc: &mut Rpc,
    plan: &PkgPlan,
    ids: &[String],
    (input, out, err): (&mut dyn BufRead, &mut dyn Write, &mut dyn Write),
) -> Result<(), u8> {
    let language = &plan.language;
    for id in ids {
        let params = json!({"package": id});
        let first = match link::answer(rpc, "package.enable", params, language, err).await? {
            Ok(result) => {
                done(out, plan, &result, language.opened(id));
                continue;
            }
            Err(error) => error,
        };
        let Some(missing) = needs_approval(&first) else {
            return Err(report(&first, id, language, err));
        };
        let params = json!({"package": id, "source": false});
        let info = super::ask(rpc, "package.info", params, language, err).await?;
        let item = json!({"package": id, "capabilities": needing(&info, &missing)});
        if !plan.args.yes {
            lines(out, asking(&item, language));
            let question = format!("\n{}", language.enable_approving(id));
            if !confirm::agreed((input, out), &question) {
                return Err(report(&first, id, language, err));
            }
        }
        let result = open::open(rpc, id, &missing, language, err).await?;
        done(out, plan, &result, language.opened(id));
        if plan.args.format == Format::Text {
            lines(out, approve::said(&[&item], language));
        }
    }
    Ok(())
}

/// `miyu pkg disable <编号>…`。
pub(super) async fn disable(
    rpc: &mut Rpc,
    plan: &PkgPlan,
    ids: &[String],
    (out, err): (&mut dyn Write, &mut dyn Write),
) -> Result<(), u8> {
    let language = &plan.language;
    for id in ids {
        let params = json!({"package": id});
        match link::answer(rpc, "package.disable", params, language, err).await? {
            Ok(result) => done(out, plan, &result, language.closed(id)),
            Err(error) => return Err(report(&error, id, language, err)),
        }
    }
    Ok(())
}

/// `miyu pkg reset <编号>`（施工 IR-2）：移除 `home` 层受管覆盖副本，恢复出厂版。
pub(super) async fn reset(
    rpc: &mut Rpc,
    plan: &PkgPlan,
    id: &str,
    (out, err): (&mut dyn Write, &mut dyn Write),
) -> Result<(), u8> {
    let language = &plan.language;
    let params = json!({"package": id});
    match link::answer(rpc, "package.reset", params, language, err).await? {
        Ok(result) => {
            let line = match language {
                Language::Chinese => format!("已恢复 {id} 到出厂版本"),
                Language::English => format!("reset {id} to shipped version"),
            };
            done(out, plan, &result, line);
            Ok(())
        }
        Err(error) => Err(report(&error, id, language, err)),
    }
}

/// 做成了一个：`text` 的印 `line`，`json` 的印回应 `result`。
fn done(out: &mut dyn Write, plan: &PkgPlan, result: &Value, line: String) {
    match plan.args.format {
        Format::Json => say(out, &result.to_string()),
        Format::Text => say(out, &line),
    }
}

/// 被拒的 `error` 是要的能力还没批：交回没批的那几样的编号；别的原因没有。
pub(super) fn needs_approval(error: &Value) -> Option<Vec<String>> {
    let data = &error["data"];
    if data["reason"] != "needs_approval" {
        return None;
    }
    let ids = data["capabilities"].as_array()?;
    Some(
        ids.iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
    )
}

/// 没批的那几样 `missing` 照核心拒的先后，名字、说明照 `package.info` 的回应 `info`；那里没有的名字就是编号。
pub(super) fn needing(info: &Value, missing: &[String]) -> Value {
    let listed = info["capabilities"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let needed: Vec<Value> = missing
        .iter()
        .map(|id| {
            listed
                .iter()
                .find(|one| one["id"] == id.as_str())
                .cloned()
                .unwrap_or_else(|| json!({"id": id, "name": id}))
        })
        .collect();
    json!(needed)
}

/// 问之前列的：「需要：」接一项一行，后面几行缩进到「需要：」后面那一列（同装之前那一份，`confirm.rs`）。
pub(super) fn asking(item: &Value, language: &Language) -> Vec<String> {
    let label = language.plan_label(PlanLabel::Needs);
    approve::needs(item, false, language)
        .into_iter()
        .enumerate()
        .map(|(index, need)| match index {
            0 => format!("{label}{need}"),
            _ => format!("{}{need}", " ".repeat(columns(label))),
        })
        .collect()
}

/// 报被拒的 `error`：没有这个包的照 `info` 说「未找到软件包 '<编号>'」，别的照核心的话（[`refused`]）。交回退出码 1。
fn report(error: &Value, id: &str, language: &Language, err: &mut dyn Write) -> u8 {
    let problems = match error["data"]["reason"].as_str() {
        Some("unknown_package") => vec![language.package_not_found(id)],
        _ => refused(error, None, language),
    };
    for problem in problems {
        diagnostic::error(err, *language, &problem);
    }
    exit::ERROR
}

#[cfg(test)]
mod tests;
