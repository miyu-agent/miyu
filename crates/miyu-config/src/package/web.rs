//! 包带的网页部分（施工 WB-2，`internal/blueprint/packages.md`「网页部分」，2026-11-30 项目主人定）：`[web] dir` 是包目录里的
//! 一个目录，里面是一个普通的网页包（`manifest.json`、`index.js` 等，可以带脚本、不设限，同外观包的 `[theme.web]`），网页界面
//! 照它往任意位置挂东西。外观包以外的种类都能写，外观包写网页主题用 `[theme.web]`。

use toml_edit::{Item, TableLike};

use super::reader::{Reader, relative_dir};
use super::{Code, Problem, fields};

/// 读 `[web]`：只有 `dir`，必写，包目录里的相对目录（写法同 `[page] dir`、`[theme.web] dir`），写错报 `bad_web_dir`。表是
/// `table`，表头在 `at`。
pub(super) fn read(
    reader: &Reader<'_>,
    table: &dyn TableLike,
    at: &Item,
) -> Result<String, Problem> {
    reader.only(table, "web", fields::WEB)?;
    let item = reader.required(table, at, "web", "dir")?;
    item.as_str()
        .filter(|dir| relative_dir(dir))
        .map(str::to_string)
        .ok_or_else(|| {
            reader.problem(
                Some(item),
                Code::BadWebDir,
                "web.dir",
                "web.dir must be a relative directory inside the package directory".to_string(),
            )
        })
}

#[cfg(test)]
mod tests;
