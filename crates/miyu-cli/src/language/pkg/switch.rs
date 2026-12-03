//! `miyu pkg enable`、`miyu pkg disable` 的字（施工 PK-12，`internal/blueprint/cli/pkg.md`「给人看的字」）：停用了的一行、启用时
//! 要批能力问的那一句。启用了的那一行同装好以后打开的（[`Language::opened`]）。

use super::super::Language;

impl Language {
    /// `disable` 停用了 `id`。
    pub(crate) fn closed(&self, id: &str) -> String {
        match self {
            Language::Chinese => format!("已停用 {id}"),
            Language::English => format!("disabled {id}"),
        }
    }

    /// `enable` 时包要的能力还有没批的：问的那一句，后面不换行（施工 PK-12）。
    pub(crate) fn enable_approving(&self, id: &str) -> String {
        match self {
            Language::Chinese => format!("启用 '{id}' 并批准它需要的能力？[Y/n] "),
            Language::English => {
                format!("Enable '{id}' and approve the capabilities it needs? [Y/n] ")
            }
        }
    }
}
