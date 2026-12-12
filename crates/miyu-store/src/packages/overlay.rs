//! 受管覆盖（施工 IR-2，设计 `74-组件独立发版.md` IR3）：经官方软件源升级出厂组件时，在 `home` 层写下的副本会在本地库
//! `desc` 里标记 `managed_overlay = true`。它只在「没有 `distro` 层、清单和自身程序/页面完整、且版本严格高于 `shipped`」时
//! 胜出；否则自动退让给 `distro` 或 `shipped`，不遮蔽更新的出厂版或系统包。用户主动安装的普通 `home` 包不标此格，照旧无条件覆盖。

use std::cmp::Ordering;
use std::path::Path;

use miyu_config::package::{Manifest, version_cmp};

use super::{BIN, Found, Layer, first_line, launcher, local};

/// 在 `covered` 之前调整同一编号的顺序：已按 `(id, Reverse(layer))` 排好，若某编号的 `home` 是受管覆盖副本，按规则决定它
/// 留在最前还是退到 `distro`/`shipped` 之后。
pub(super) fn settle(local_root: &Path, found: &mut [Found]) {
    if local_root.as_os_str().is_empty() {
        return;
    }
    let mut start = 0;
    while start < found.len() {
        let mut end = start + 1;
        while end < found.len() && found[end].id == found[start].id {
            end += 1;
        }
        settle_group(local_root, &mut found[start..end]);
        start = end;
    }
}

/// 调整单个编号的一组候选（按 `Home > Distro > Shipped` 排好）。
fn settle_group(local_root: &Path, group: &mut [Found]) {
    if group.len() < 2 || group[0].layer != Layer::Home {
        return;
    }
    let managed = local::desc(local_root, &group[0].id).is_some_and(|desc| desc.managed_overlay);
    if !managed {
        return;
    }
    // 只要存在 `distro` 层，系统包管理优先，受管覆盖不参与竞争。
    if group[1..].iter().any(|one| one.layer == Layer::Distro) {
        group.rotate_left(1);
        return;
    }
    let Some(shipped) = group[1..].iter().find(|one| one.layer == Layer::Shipped) else {
        return;
    };
    if !overlay_wins(&group[0], shipped) {
        group.rotate_left(1);
    }
}

/// 受管覆盖 `home` 能否胜过出厂版 `shipped`：清单可读且兼容、自身声明的程序与页面目录齐全、且版本严格高于 `shipped`。
fn overlay_wins(home: &Found, shipped: &Found) -> bool {
    let Ok(home_manifest) = &home.read else {
        return false;
    };
    if !unit_complete(&home.files_dir(), home_manifest) {
        return false;
    }
    let Ok(shipped_manifest) = &shipped.read else {
        return true;
    };
    match (
        home_manifest.version.as_deref(),
        shipped_manifest.version.as_deref(),
    ) {
        (Some(home_ver), Some(shipped_ver)) => {
            version_cmp(home_ver, shipped_ver) == Some(Ordering::Greater)
        }
        _ => false,
    }
}

/// 包目录 `dir` 是否自包含清单声明的全部程序和页面目录（不向 `miyu` 旁边的旧程序回退）。
fn unit_complete(dir: &Path, manifest: &Manifest) -> bool {
    let programs = manifest
        .commands
        .iter()
        .map(|cmd| cmd.program.as_str())
        .chain(manifest.worker.iter().map(|worker| worker.program.as_str()));
    for program in programs {
        if !own_binary_exists(dir, program, cfg!(windows)) {
            return false;
        }
    }
    if let Some(pages_dir) = manifest.ui.as_ref().and_then(|ui| ui.pages_dir.as_deref())
        && !dir.join(pages_dir).is_dir()
    {
        return false;
    }
    true
}

/// 包自己的 `bin/` 下有没有 `program`（不查主程序旁边）。
fn own_binary_exists(dir: &Path, program: &str, windows: bool) -> bool {
    if !dir.is_absolute() {
        return false;
    }
    let suffix = if windows { ".exe" } else { "" };
    let own = dir.join(BIN).join(format!("{program}{suffix}"));
    if own.is_file() {
        return true;
    }
    let script = dir.join(BIN).join(program);
    if !windows || !script.is_file() {
        return false;
    }
    first_line(&script).ok().is_some_and(|first| {
        first.starts_with("#!") && launcher(&script, &first, true).program != script
    })
}
