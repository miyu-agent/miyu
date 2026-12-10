//! 她做的每一步（`internal/blueprint/cli/ask.md`「每一步」）：记下她调了什么，结果来了写成给人看的标题，例如
//! `→ 读取 src/lib.rs · 37 行`；没做成的同一行写原因，「出错」「没做」是红的。执行命令、编辑的标题下面还有一块
//! （施工 4-11，[`blocks`]）。工作目录太宽、核心退回数据根的工作区时开头那一句，有几步因为要确认没做时最后那一句
//! （施工 4-9），也在这里写。
//!
//! 只管写成什么样，不管往哪写：一行分几段颜色（[`Line`]，在 `shown.rs` 里）。

mod blocks;

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use miyu_kernel::event::Said;
use miyu_kernel::tool::{Subject, shape};
use miyu_store::human::{Block, Face, clean};

use super::Plan;
use crate::diagnostic::Problem;
use crate::language::{Language, Word};
use crate::shown::{Ink, Line, cut, cut_front, shown, tilde};

/// 参数的值最多印几个字。
const SUBJECT_CHARS: usize = 80;
/// 结果那一句最多印几个字。
const RESULT_CHARS: usize = 120;
/// 没有显示名的工具，工具名最多印几个字。
const NAME_CHARS: usize = 40;

/// 参数叫这两个名字的是路径（`10-自带软件.md` 第十节定的名字）。
const PATHS: [&str; 2] = ["file_path", "path"];

/// 内核在没人能确认时记的那一句（`02-内核.md` 第六节「确认怎么走」第 2 条）。
const UNATTENDED: &str = "core/tool-results/unattended";

/// 没有符号的工具写的符号（施工 4-11）。
const NO_ICON: &str = "⚙";

/// 一步写成的样子：标题，和标题下面的几行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Drawn {
    /// 标题：一行。
    pub(crate) title: Line,
    /// 标题下面的：执行命令的续行和输出、编辑的改动。有东西的是一块，前后空一行。
    pub(crate) below: Vec<Line>,
}

/// 她调过的，照调用编号记着：好在结果来了时知道是哪件工具、给了什么参数。
#[derive(Debug, Default)]
pub(crate) struct Steps {
    calls: BTreeMap<String, Called>,
}

/// 调过的一次。
#[derive(Debug)]
struct Called {
    /// 她写的工具名。
    name: String,
    /// 参数：读不懂的是空的。
    args: Value,
}

impl Steps {
    /// 一次回复（`message.assistant` 的 `body`）：记下里面的工具调用。
    pub(crate) fn reply(&mut self, body: &Value) {
        for block in body["blocks"].as_array().into_iter().flatten() {
            if block["type"] != "tool_call" {
                continue;
            }
            let (Some(id), Some(name)) = (block["call_id"].as_str(), block["name"].as_str()) else {
                continue;
            };
            let args = block["args"]
                .as_str()
                .and_then(|args| serde_json::from_str(args).ok())
                .unwrap_or(Value::Null);
            let name = name.to_string();
            self.calls.insert(id.to_string(), Called { name, args });
        }
    }

    /// 一次结果（`tool.result` 的 `body`）写成的样子。`by_tool` 是这个结果是不是工具自己写的（外壳里 `by` 的
    /// `kind` 是 `tool`）：执行命令的输出只印工具自己写的。路径照会话实际干活的目录 `cwd` 写短。对不上她调过的
    /// 哪一次的没有：掉队重订以后，前面的推送没看到，不猜。
    pub(crate) fn result(
        &self,
        body: &Value,
        by_tool: bool,
        plan: &Plan,
        cwd: &str,
    ) -> Option<Drawn> {
        let called = self.calls.get(body["call_id"].as_str()?)?;
        let face = plan.human.tool(&called.name);
        let args = shaped(face, &called.args);
        let icon = face
            .and_then(|face| face.icon.as_deref())
            .unwrap_or(NO_ICON);
        let outcome = Outcome::of(body, plan);
        let subject = face.and_then(|face| face.subject.as_ref());
        if let Some(Block::Command) = face.and_then(|face| face.block) {
            let command = subject
                .and_then(|subject| subject.pick(&called.args))
                .map_or("", |(_, command)| command);
            // 放到后台的（施工 7-9）：结果里的字是给她看的英文回执，不印；标题后面照说法写「放到后台了：j1」。
            let output = by_tool && !background(body);
            return Some(blocks::command(
                icon,
                command,
                body,
                output,
                &outcome,
                &plan.language,
            ));
        }
        let name = match face {
            Some(face) => face.name.clone(),
            None => cut(&clean(&called.name), NAME_CHARS),
        };
        let mut title = Line::inked(Ink::Plain, format!("{icon} {name}"));
        if let Some(value) =
            subject.and_then(|subject| value_of(&args, subject, cwd, plan.home.as_deref()))
        {
            title.push(Ink::Plain, format!(" {value}"));
        }
        outcome.tell(&mut title, &plan.language);
        let below = match face.and_then(|face| face.block) {
            Some(Block::Edits) if outcome.status == "ok" => blocks::edits(&args),
            _ => Vec::new(),
        };
        Some(Drawn { title, below })
    }
}

impl Steps {
    /// 一步开始时给事件流的（施工 AP-3）：调用 `id` 是哪件工具（她写的名字），标题是显示名加参数的值，同每一步那一行去掉
    /// 符号和结果那一句；没有显示名的照工具名。对不上她调过的哪一次的没有。
    pub(crate) fn opened(&self, id: &str, plan: &Plan, cwd: &str) -> Option<(String, String)> {
        let called = self.calls.get(id)?;
        let face = plan.human.tool(&called.name);
        let name = match face {
            Some(face) => face.name.clone(),
            None => cut(&clean(&called.name), NAME_CHARS),
        };
        let subject = face.and_then(|face| face.subject.as_ref());
        let args = shaped(face, &called.args);
        let title =
            match subject.and_then(|subject| value_of(&args, subject, cwd, plan.home.as_deref())) {
                Some(value) => format!("{name} {value}"),
                None => name,
            };
        Some((called.name.clone(), title))
    }
}

/// 一次结果（`tool.result` 的 `body`）给人看的那一句（施工 AP-3：事件流的 `summary`）：换不成字的没有。
pub(crate) fn summary(body: &Value, plan: &Plan) -> Option<String> {
    Outcome::of(body, plan).said
}

/// 一次结果怎么样了：状态、给人看的那一句。
#[derive(Debug)]
struct Outcome {
    /// `ok`、`error`、`denied`……
    status: String,
    /// 结果里记的说法换成的字，截过的；换不成的没有。
    said: Option<String>,
}

impl Outcome {
    /// 照结果（`tool.result` 的 `body`）和给人看的字读出来。
    fn of(body: &Value, plan: &Plan) -> Outcome {
        let said = body
            .get("human")
            .and_then(|human| serde_json::from_value::<Said>(human.clone()).ok())
            .and_then(|said| plan.human.say(&said))
            .map(|text| cut(&text, RESULT_CHARS));
        let status = body["status"].as_str().unwrap_or_default().to_string();
        Outcome { status, said }
    }

    /// 在标题后面写 ` · <结果那一句>`：没做成的写红的那个词，有原因的跟上原因；被拒的、说法自己写着没执行的只写说法（红的，
    /// 施工 SEC-8）；打断了、跳过了没有说法的照状态写；做成了、又没有说法的，什么都不写。
    fn tell(&self, title: &mut Line, language: &Language) {
        let failed = match self.status.as_str() {
            "error" => Some(Word::Failed),
            "denied" => Some(Word::Denied),
            _ => None,
        };
        let plain = match self.status.as_str() {
            "cancelled" => Some(Word::Cancelled),
            "skipped" => Some(Word::Skipped),
            _ => None,
        };
        match (failed, &self.said) {
            (Some(Word::Denied), Some(said)) if language.says_not_run(said) => {
                title.push(Ink::Gray, " · ");
                title.push(Ink::Red, said.as_str());
            }
            (Some(word), said) => {
                title.push(Ink::Gray, " · ");
                title.push(Ink::Red, language.word(word));
                if let Some(said) = said {
                    title.push(Ink::Gray, format!("{}{said}", language.colon()));
                }
            }
            (None, Some(said)) => title.push(Ink::Gray, format!(" · {said}")),
            (None, None) => {
                if let Some(word) = plain {
                    title.push(Ink::Gray, format!(" · {}", language.word(word)));
                }
            }
        }
    }
}

/// 一次结果（`tool.result` 的 `body`）把一条命令放到了后台（施工 7-9）：效果里有 `job.started`。
fn background(body: &Value) -> bool {
    body["effects"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|effect| effect["kind"] == "job.started")
}

/// 一次结果（`tool.result` 的 `body`）是不是因为要确认、这里没人能确认被拒的：状态是 `denied`，说法是内核的那一句。
/// 别的拒绝不算：只读时要写的、碰到数据根的，都不是要确认（施工 4-9）。
pub(crate) fn unattended(body: &Value) -> bool {
    body["status"] == "denied" && body["human"]["key"] == UNATTENDED
}

/// 有 `steps` 步因为要确认没做时，最后的告警（`22-命令行.md` O3，施工 4-9，设计 47）。
pub(crate) fn unattended_warning(plan: &Plan, steps: u64) -> Problem {
    plan.language.unattended(steps)
}

/// 沙盒用不了时的告警（施工 5-4 下）：原因照协议上的写法 `reason` 和这台机器的系统写。
pub(crate) fn unsandboxed(plan: &Plan, reason: &str) -> Problem {
    plan.language
        .unsandboxed(reason, miyu_sandbox::Platform::current())
}

/// 工作目录太宽、核心退回了数据根的工作区时的告警：敲命令时在 `plan.cwd`，实际在 `used` 里干活。
pub(crate) fn moved(plan: &Plan, used: &str) -> Problem {
    let home = plan.home.as_deref();
    let (given, used) = (clean(&tilde(&plan.cwd, home)), clean(&tilde(used, home)));
    plan.language.moved(&given, &used)
}

/// 接着说的会话在别处干活时的那一句（施工 9-7 上）：工作区是会话的，在 `used` 里。
pub(crate) fn elsewhere(plan: &Plan, used: &str) -> Line {
    let used = clean(&tilde(used, plan.home.as_deref()));
    Line::gray(plan.language.elsewhere(&used))
}

/// 参数（施工 ED-3）：对象是 `file_path` 的（读、写、改文件），照标准写法规整过的（`path` 这些别名、顶层直接写一处、
/// `edits` 写成一个对象的都认，[`shape::standard_value`]）；别的照原样。
fn shaped<'a>(face: Option<&Face>, args: &'a Value) -> Cow<'a, Value> {
    let mut args = Cow::Borrowed(args);
    if face
        .and_then(|face| face.subject.as_ref())
        .map(Subject::first)
        == Some(PATHS[0])
    {
        shape::standard_value(args.to_mut());
    }
    args
}

/// 对象（`subject` 里第一个有值的参数，施工 PK-H1：[`Subject::pick`]）的值，写成给人看的：只取第一行，有第二行的加 `…`；
/// 路径写短；控制字符换掉；太长的截断，路径留后面（文件名在后面），别的留前面。一个有值的都没有的，没有。
fn value_of(args: &Value, subject: &Subject, cwd: &str, home: Option<&Path>) -> Option<String> {
    let (subject, value) = subject.pick(args)?;
    let mut lines = value.lines();
    let first = lines.next()?;
    let more = lines.next().is_some();
    if PATHS.contains(&subject) {
        let path = cut_front(&clean(&shown(first, cwd, home)), SUBJECT_CHARS);
        return Some(if more { format!("{path}…") } else { path });
    }
    Some(one_line(value))
}

/// 模型写的一段字写成一行给人看（施工 7-9 从 [`value_of`] 拆出来，子代理报回来了那一行的编号、标题也用）：只取第一行，有
/// 第二行的加 `…`；控制字符换掉；超过 80 个字的留前面 80 个，后面加 `…`。
pub(crate) fn one_line(value: &str) -> String {
    let mut lines = value.lines();
    let first = lines.next().unwrap_or_default();
    let mut text = cut(&clean(first), SUBJECT_CHARS);
    if lines.next().is_some() && !text.ends_with('…') {
        text.push('…');
    }
    text
}

#[cfg(test)]
mod tests;
