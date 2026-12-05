//! PowerShell 的毁灭性命令（施工 WN-1，2026-11-14 项目主人定发版前补）：Windows 上她的命令走 PowerShell（`shell` 的
//! `program.rs`），照 bash 那一路的口径认同样的几种，认出来的都拒（施工 SEC-8）。cmd 的写法只在 `cmd /c "…"` 里出现，拆出来照
//! 同一套规则认（`cmd.rs`）。
//!
//! 认的（同 bash 那一路的哪一种）：
//! - 删除：`Remove-Item` 和别名、cmd 的 `rd`、`del`（`delete.rs`），目标照 Windows 的写法判（`paths.rs`）：删盘符根、家目录、
//!   盘符下一级（`C:\Windows`、`C:\Users`）、数据根；挪走的 `Move-Item`、`Rename-Item` 和 cmd 的 `move`、`ren` 只管数据根
//!   （施工 RO-4、RO-4补）；
//! - git、容器：和 bash 那一路同一份规则（`git.exe`、`docker.exe` 照名字认）；
//! - 格式化：`Format-Volume`、`Clear-Disk`、`Remove-Partition`、cmd 的 `format <盘符>:`；
//! - 外壳：`Invoke-Expression`（`iex`）、`powershell -Command`、`pwsh -c`、`cmd /c`、`$( )`、括号、脚本块里的另认，套得太深的
//!   不再往里看；单独成句的 `cd`、`Set-Location` 跟着换当前目录。
//!
//! 不认的：变量里存的路径（bash 那一路的 `vars.rs` 没有对应）、`-EncodedCommand`、往裸设备写（`\\.\PhysicalDrive0`）。删工作目录、
//! 目标说不清的删除、关机重启、下载下来直接执行施工 SEC-8 起不拦，认它们的规则删了。

mod cmd;
mod delete;
mod lex;
mod paths;

use super::container::container;
use super::lex::{Simple, Word};
use super::rules::{DEPTH, git};
use super::{Kind, Places};
use paths::{Tidy, Where, absolute};

/// 一段原文照哪种 shell 拆。
#[derive(Clone, Copy)]
enum Shell {
    PowerShell,
    Cmd,
}

/// 认一条 PowerShell 命令 `command`：认出来的那一种（最先认出的）；什么都没认出来的是空的。`places` 照这台机器的写法
/// （`C:\Users\me`）。
pub fn assess_powershell(command: &str, places: &Places<'_>) -> Option<Kind> {
    let tidy = Tidy::of(places);
    let mut found = Vec::new();
    look(command, Shell::PowerShell, &tidy, 0, &mut found);
    found.first().copied()
}

fn look(text: &str, shell: Shell, tidy: &Tidy, depth: usize, found: &mut Vec<Kind>) {
    if depth > DEPTH {
        return;
    }
    let parsed = match shell {
        Shell::PowerShell => lex::parse(text),
        Shell::Cmd => cmd::parse(text),
    };
    let mut cwd = Some(tidy.cwd.clone());
    for pipeline in &parsed.pipelines {
        for (at, simple) in pipeline.iter().enumerate() {
            one(simple, &pipeline[..at], tidy, cwd.as_deref(), depth, found);
        }
        if let Some(next) = moved(pipeline, tidy, cwd.as_deref()) {
            cwd = next;
        }
    }
    for inner in &parsed.inner {
        look(inner, Shell::PowerShell, tidy, depth + 1, found);
    }
}

/// 一个简单命令：`fed` 是管道里排在它前面的那几个。
fn one(
    simple: &Simple,
    fed: &[Simple],
    tidy: &Tidy,
    cwd: Option<&str>,
    depth: usize,
    found: &mut Vec<Kind>,
) {
    let Some((first, rest)) = words(&simple.words).split_first() else {
        return;
    };
    let name = base(&first.text);
    let lower: Vec<String> = rest.iter().map(|word| word.text.to_lowercase()).collect();
    let after = |at: usize| -> String {
        let script: Vec<&str> = rest[at + 1..]
            .iter()
            .map(|word| word.text.as_str())
            .collect();
        script.join(" ")
    };
    match name.as_str() {
        "cmd" => {
            if let Some(at) = lower
                .iter()
                .position(|arg| matches!(arg.as_str(), "/c" | "/k" | "/r"))
            {
                look(&after(at), Shell::Cmd, tidy, depth + 1, found);
            }
        }
        "powershell" | "pwsh" => {
            if let Some(at) = lower.iter().position(|arg| {
                arg.strip_prefix('-')
                    .is_some_and(|name| !name.is_empty() && "command".starts_with(name))
            }) {
                look(&after(at), Shell::PowerShell, tidy, depth + 1, found);
            }
        }
        "invoke-expression" | "iex" => {
            let script: Vec<&str> = rest.iter().map(|word| word.text.as_str()).collect();
            look(&script.join(" "), Shell::PowerShell, tidy, depth + 1, found);
        }
        name if delete::deletes(name) => delete::deleting(rest, fed, tidy, cwd, found),
        name if delete::moves(name) => delete::moving(rest, tidy, cwd, found),
        "git" => git(rest, found),
        // 删远端的（施工 SEC-11）：同 bash 那一路，另认 PowerShell 发请求的几个（`curl`、`wget` 在 Windows PowerShell 5 里是
        // `Invoke-WebRequest` 的别名，照同一套认）。
        "gh" | "glab" | "tea" => found.extend(super::remote::forge(&name, rest)),
        "curl" | "wget" | "http" | "xh" | "invoke-restmethod" | "irm" | "invoke-webrequest"
        | "iwr" => found.extend(super::remote::http(&name, rest)),
        "format-volume" | "clear-disk" | "remove-partition" => found.push(Kind::DiskFormat),
        "format" if lower.iter().any(|arg| drive_letter(arg)) => found.push(Kind::DiskFormat),
        name => found.extend(container(name, rest)),
    }
}

/// 只有盘符的参数：`C:`、`C:\`、`D:/`。
fn drive_letter(arg: &str) -> bool {
    let mut chars = arg.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.next() == Some(':')
        && matches!(chars.next(), None | Some('\\' | '/'))
        && chars.next().is_none()
}

/// 剥掉开头的：调用运算符 `.`、赋值（`$x =`）、Windows 自带的 `sudo`。
pub(super) fn words(words: &[Word]) -> &[Word] {
    let mut at = 0;
    loop {
        match words.get(at).map(|word| word.text.as_str()) {
            Some("." | "sudo") => at += 1,
            Some(text)
                if text.starts_with('$')
                    && words
                        .get(at + 1)
                        .is_some_and(|next| matches!(next.text.as_str(), "=" | "+=")) =>
            {
                at += 2;
            }
            _ => return words.get(at..).unwrap_or_default(),
        }
    }
}

/// 程序名：路径的最后一段，小写，去掉 `.exe`（`C:\Windows\System32\shutdown.exe` 是 `shutdown`）。
pub(super) fn base(text: &str) -> String {
    let last = text
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(text)
        .to_lowercase();
    match last.strip_suffix(".exe") {
        Some(name) => name.to_string(),
        None => last,
    }
}

/// 单独成句的 `cd`、`Set-Location`、`Push-Location`：换到哪（`-`、说不清的、不写的是空的）；`popd` 照说不清；不是的交回空的。
fn moved(pipeline: &[Simple], tidy: &Tidy, cwd: Option<&str>) -> Option<Option<String>> {
    let [simple] = pipeline else {
        return None;
    };
    let (first, rest) = words(&simple.words).split_first()?;
    match base(&first.text).as_str() {
        "cd" | "chdir" | "set-location" | "sl" | "pushd" | "push-location" => {}
        "popd" | "pop-location" => return Some(None),
        _ => return None,
    }
    let dir = rest
        .iter()
        .find(|word| !word.text.starts_with('-') && !word.text.eq_ignore_ascii_case("/d"));
    Some(match dir {
        Some(word) if word.text != "-" => match absolute(word, tidy, cwd) {
            Where::Path(path) => Some(path),
            Where::Unknown | Where::Elsewhere => None,
        },
        _ => None,
    })
}
