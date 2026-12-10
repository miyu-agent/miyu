//! 扩展包自己的说法（施工 PK-H1，`internal/blueprint/providers.md`「怎么走」第 3 条）：扩展的工具结果带的 `human` 指向那个包
//! 文件夹里 `human/<语言>.json` 的 `said`，编号是 `software/<包>/<名字>`。`human.get` 交给头的、视图投影换字用的，都在出厂的字
//! 后面并进这几份（[`Human::with_phrases`]：只并说法，同名的照出厂的）。
//!
//! 只读扩展（清单有 `[process]`）的：只有它们答得了 `tool.call`。照装着的全部（[`Core::system_packages`]），关掉的包以前记下的
//! 那一句照样换得出字。每次现读，同 `human.get`（开发时改了包的字不用重启）。

use std::path::PathBuf;

use miyu_store::human::Human;

use crate::Core;
use crate::provide::said::prefix;

/// 装着的扩展：包编号和包文件夹。
#[derive(Debug, Clone, Default)]
pub(crate) struct Extensions(Vec<(String, PathBuf)>);

impl Extensions {
    /// 这一刻装着的扩展。
    pub(crate) fn of(core: &Core) -> Extensions {
        Extensions(
            core.system_packages()
                .iter()
                .filter(|found| {
                    found
                        .read
                        .as_ref()
                        .is_ok_and(|manifest| manifest.process.is_some())
                })
                .map(|found| (found.id.clone(), found.files_dir()))
                .collect(),
        )
    }

    /// 在 `human` 后面并进每个扩展 `language` 那一份的说法。读不懂的那一份记一行、跳过，别的照并。碰磁盘。
    pub(crate) fn add_to(&self, human: Human, language: &str) -> Human {
        self.0.iter().fold(human, |human, (id, dir)| {
            match human.clone().with_phrases(dir, &prefix(id), language) {
                Ok(added) => added,
                Err(_) => {
                    tracing::warn!(target: "miyu::endpoint", package = id.as_str(), "package words not read");
                    human
                }
            }
        })
    }
}
