//! 删远端的（施工 SEC-11，2026-12-05 项目主人定：群里有人说 Miyu 把他 GitHub 上的仓库删了，原来只拦本机的 git）：
//!
//! - 代码托管的命令行删仓库：`gh repo delete`、`glab repo delete`、`tea repo(s) delete`（`del`、`rm` 也算），带 `--help`、`-h`
//!   的不算；
//! - 用 DELETE 调接口：`gh api`、`glab api`，`curl`、`wget`、`http`（httpie）、`xh`，PowerShell 的 `Invoke-RestMethod`、
//!   `Invoke-WebRequest`（和它们的别名）。只看方法和接口路径（[`endpoint`]）：删仓库本身的拒成 [`Kind::RemoteRepoDelete`]，别的
//!   DELETE（删分支、标签、评论这些）不拦（施工 HZ-2，2026-12-07 项目主人定：删远端分支、标签不再拦，`git push --delete` 也一样）。
//!
//! 和别的规则一样只防一时糊涂：写在变量里、拼出来的不认。边界和 LiteMiyu 同一天对齐。

use super::Kind;
use super::lex::Word;

/// 代码托管的命令行 `name`（`gh`、`glab`、`tea`）：删仓库的、用 DELETE 删仓库本身的，交回哪一种。
pub(super) fn forge(name: &str, rest: &[Word]) -> Option<Kind> {
    let args: Vec<String> = rest.iter().map(|word| word.text.to_lowercase()).collect();
    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "--help" | "-h"))
    {
        return None;
    }
    let plain: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|arg| !arg.starts_with('-'))
        .collect();
    match (name, plain.as_slice()) {
        ("gh" | "glab", ["repo", "delete" | "del" | "rm", ..])
        | ("tea", ["repo" | "repos", "delete" | "del" | "rm", ..]) => Some(Kind::RemoteRepoDelete),
        ("gh" | "glab", ["api", tail @ ..]) if method_delete(&args) => {
            tail.iter().find_map(|word| endpoint(word))
        }
        _ => None,
    }
}

/// 发 HTTP 请求的 `name`（`curl`、`wget`、httpie 的 `http`、`https`，`xh`，PowerShell 的几个）：方法是 DELETE、地址是删仓库的接口的，交回哪一种。
pub(super) fn http(name: &str, rest: &[Word]) -> Option<Kind> {
    let args: Vec<String> = rest.iter().map(|word| word.text.to_lowercase()).collect();
    // httpie、xh 的方法是头一个不是选项的词：`http DELETE <地址>`。
    let positional = matches!(name, "http" | "https" | "xh" | "xhs")
        && args
            .iter()
            .find(|arg| !arg.starts_with('-'))
            .is_some_and(|arg| arg == "delete");
    if !positional && !method_delete(&args) {
        return None;
    }
    rest.iter()
        .filter(|word| word.text.contains("://"))
        .find_map(|word| endpoint(&word.text))
}

/// 选项里把方法写成 DELETE 的（已经换成小写）：`-X DELETE`、`-XDELETE`、`--request DELETE`、`--request=DELETE`、
/// `--method DELETE`、`--method=DELETE`，PowerShell 的 `-Method Delete`、`-Method:Delete`。
fn method_delete(args: &[String]) -> bool {
    args.iter().enumerate().any(|(at, arg)| {
        let next = || args.get(at + 1).is_some_and(|value| value == "delete");
        match arg.as_str() {
            "-x" | "--request" | "--method" | "-method" => next(),
            text => [
                "-xdelete",
                "--request=delete",
                "--method=delete",
                "-method:delete",
            ]
            .contains(&text),
        }
    })
}

/// 接口路径（整个地址也行：去掉协议、主机、`?`、`#` 以后的那一段；自建的 GitHub、GitLab 前面的 `api/v3/`、`api/v4/`
/// 去掉，Gitea 的 `api/v1/` 也去掉）：GitHub、Gitea 的 `repos/<主>/<名>`、GitLab 的 `projects/<编号>` 是仓库本身。别的没有。
fn endpoint(text: &str) -> Option<Kind> {
    let path = match text.split_once("://") {
        Some((_, after)) => after.split_once('/').map_or("", |(_, path)| path),
        None => text,
    };
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let segments: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let segments = match segments.as_slice() {
        ["api", "v1" | "v3" | "v4", tail @ ..] => tail,
        all => all,
    };
    matches!(segments, ["repos", _, _] | ["projects", _]).then_some(Kind::RemoteRepoDelete)
}
