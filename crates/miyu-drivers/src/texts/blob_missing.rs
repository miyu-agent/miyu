//! blob 没了的图片、文件换成的那一句（施工 BL-1，`internal/blueprint/session/actor.md`「8. 经路由请求」第 8 款）：历史里引用
//! 的 blob 存处里没有了，执行器发请求前把那一块换成这一句（[`crate::replace_missing`]），驱动照字编。
//!
//! 两份模板：图片的没有字段（图片块不一定有名字），文件的带 `name`。以前造的快照里没有这两句，交回空的：不换，照旧由编码
//! 报缺了哪一个。

use std::collections::BTreeMap;

use miyu_kernel::template::{Template, TemplateError};

use super::{DriverTexts, named, render};

/// blob 没了的两句（施工 BL-1）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BlobMissing {
    /// 图片：没有字段。
    image: Template,
    /// 文件：字段是 `name`。
    file: Template,
}

/// blob 没了的两句的原文（施工 BL-1）。
#[derive(Debug, Clone, Copy)]
pub struct BlobMissingSources<'a> {
    /// `image-missing.txt`。
    pub image_missing: &'a str,
    /// `file-missing.txt`。
    pub file_missing: &'a str,
}

impl BlobMissing {
    /// 读两份模板，拿字段试着换一次：图片的不能要字段，文件的只能要 `name`。
    pub(super) fn new(sources: BlobMissingSources<'_>) -> Result<BlobMissing, TemplateError> {
        let texts = BlobMissing {
            image: Template::parse(sources.image_missing)?,
            file: Template::parse(sources.file_missing)?,
        };
        texts.image.render(&BTreeMap::new())?;
        texts.file.render(&named(""))?;
        Ok(texts)
    }
}

impl DriverTexts {
    /// 图片的 blob 没了（施工 BL-1），那一块换成的这一句。快照里没有这两句的（以前造的）交回空的：不换。
    pub fn image_missing(&self) -> Option<String> {
        let texts = self.blob_missing.as_ref()?;
        Some(render(&texts.image, &BTreeMap::new()))
    }

    /// 文件 `name` 的 blob 没了（施工 BL-1），那一块换成的这一句。快照里没有这两句的（以前造的）交回空的：不换。
    pub fn file_missing(&self, name: &str) -> Option<String> {
        let texts = self.blob_missing.as_ref()?;
        Some(render(&texts.file, &named(name)))
    }

    /// 快照里没有 blob 没了的两句的（以前造的会话），换上 `sources` 那两句（施工 BL-1，`session/actor.md`「8. 经路由请求」第 8 款
    /// 第 3 点：执行器照现在的资源目录读的）；有的照旧，新会话照快照冻住。驱动编码不用这两句，别的字节不变。
    ///
    /// # Errors
    ///
    /// 那两句的模板坏了，或者要了不该有的字段。
    pub fn or_missing(
        mut self,
        sources: BlobMissingSources<'_>,
    ) -> Result<DriverTexts, TemplateError> {
        if self.blob_missing.is_none() {
            self.blob_missing = Some(BlobMissing::new(sources)?);
        }
        Ok(self)
    }

    /// 快照里有没有 blob 没了的两句（施工 BL-1）：没有的不用去存处里问。
    pub fn knows_missing(&self) -> bool {
        self.blob_missing.is_some()
    }
}
