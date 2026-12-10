//! 只并进一个包的说法（施工 PK-H1，`internal/blueprint/extensions.md`「工具结果里给人看的那一句」）：扩展的工具结果带的 `human`
//! 指向那个包自己的 `human/<语言>.json` 里 `said` 的一句，核心照这里并进来的换成字。

use std::path::Path;
use std::sync::Arc;

use super::{Human, HumanError, read_file, said_of};

impl Human {
    /// 从包文件夹 `dir` 补读 `language` 那一份（`dir/human/<语言>.json`，没有的照英文）里的说法，编号前面加上 `prefix`
    /// （`software/<包>`），再补一遍单数（`X/one`）。只并 `said`：工具的样子、配置项的字是第三方写的，不能改掉核心自带工具的
    /// 样子、配置项的名字；已经有的编号也不盖（出厂的字先读，同名的照出厂的）。两种语言都没有的不算错。
    ///
    /// # Errors
    ///
    /// 那一份读得到、却读不懂（不是 JSON、写法不对、模板坏了），说是哪一份。
    pub fn with_phrases(
        mut self,
        dir: &Path,
        prefix: &str,
        language: &str,
    ) -> Result<Human, HumanError> {
        let Some((file, parsed)) = read_file(dir, language)? else {
            return Ok(self);
        };
        let fresh: Vec<_> = said_of(&file, parsed.said, prefix)?
            .into_iter()
            .filter(|(key, _)| !self.said.contains_key(key))
            .collect();
        if !fresh.is_empty() {
            Arc::make_mut(&mut self.said).extend(fresh);
            self.fill_singular();
        }
        Ok(self)
    }
}
