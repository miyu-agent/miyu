//! 量尺建的人格（施工 PE-9，从 `head.rs` 分出来）：出厂不带人格，配着真的终端界面录的第三段起以前写进沙盒你那一层
//! （`head.rs`），逛一圈（`tour.rs`）、重场景（`heavy/`）都用它。

use crate::sandbox::Sandbox;

/// 量尺建的人格（出厂不带人格）：第三段起以前写进沙盒你那一层，逛一圈进设置页的「人格」时列表里有它；重场景用的也是它
/// （`heavy/steps.rs` 原生先起的那一遍照 `persona.set` 再写一遍）。
pub(crate) const PERSONA: &str = "perf-persona";

/// [`PERSONA`] 的简单描述（中文）：逛一圈进「人格」那一页等的字（`order/tour.rs`）。
pub(super) const PERSONA_SUMMARY: &str = "量尺录清单用的人格";

/// 在沙盒你那一层写 [`PERSONA`]：名字、简单描述、一段人设。
///
/// # Errors
///
/// 写不进。
pub(super) fn make_persona(sandbox: &Sandbox) -> Result<(), String> {
    let dir = sandbox.root.personas().join(PERSONA);
    let toml = format!(
        "[persona]\nname = {{ en = \"Perf persona\", zh = \"量尺人格\" }}\nsummary = {{ en = \"Used by the meters\", zh = \"{PERSONA_SUMMARY}\" }}\nsubagent = true\n"
    );
    let files = [
        (dir.join("persona.toml"), toml),
        (
            dir.join("prompts").join("persona.md"),
            "You are a careful engineer. Keep answers short.\n".to_string(),
        ),
    ];
    for (path, text) in files {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("建不了 {}：{e}", parent.display()))?;
        }
        std::fs::write(&path, text).map_err(|e| format!("写不进 {}：{e}", path.display()))?;
    }
    Ok(())
}
