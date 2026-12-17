//! 驱动写给模型的几句占位（`resources/core/drivers/`，`internal/designs/26-提示词.md` 第八节）：英文
//! 短句，只说发生了什么（26 J3）。
//!
//! - 图片发不了：模型不能看图，没有字段；
//! - 文件发不了：模型不能读这种文件，字段是 `name`、`media_type`、`size`（字节数，施工 3-9 三补）；
//! - 工具一个字都没回，没有字段；
//! - 工具结果里的图片、文件挪到了后面：后面那条消息开头的一句，和只有图片、文件，没有字的那条
//!   结果里写的一句，都没有字段；
//! - 文本文件照字放进消息（施工 3-9 三补）：开头带文件名 `name`，截过的写明给了 `shown`、一共 `total` 个字节，
//!   收尾没有字段。以前造的快照里没有这三句，文本文件照别的文件写占位。
//! - 带名字的图片（施工 3-9 四补）：能看图的前后各一段标签，开头带文件名 `name`、收尾没有字段；不能看图的占位写上
//!   `name`。以前造的快照里没有这三句，带名字的图片照不带名字的写。
//! - 替它看的图（施工 8-17）：不能看图、这张图有转述的，转述前后各一段标签：开头不带字段，带名字的图另用一份开头、字段
//!   是 `name`；收尾没有字段。转述原文不转义。以前造的快照里没有这三句，照旧写占位。
//! - 看不了的附件带上原来的路径（施工 3-9 五补）：图片的占位字段是 `name`、`path`，文件的是 `name`、`media_type`、`size`、
//!   `path`。以前造的快照里没有这两句，照旧不带路径。
//! - 看得了的附件带上路径（施工 3-9 六补）：能看图的图片开头、照字放进消息的文本文件开头，各一份带路径的，字段是 `name`、
//!   `path`；附件都落成了文件，路径是那个文件的。以前造的快照里没有这两句，照旧只带名字。
//! - 只有路径的附件（施工 AT-1，`path_only.rs`）：写成一句，字段是 `name`、`path`，头写了大小的另一份多 `size`。以前造的
//!   快照里没有这两句，只写路径本身。
//! - 供应商侧工具（施工 HT-2，`hosted.rs`）：写成一段字，有结果的、失败的、没结果的各一份，字段是 `name`、`args`、`text`；
//!   截过的结果另接一句。以前造的快照里没有这四份，不写它。
//! - blob 没了的图片、文件（施工 BL-1，`blob_missing.rs`）：图片的没有字段，文件的字段是 `name`。以前造的快照里没有这两句，
//!   不换，照旧由编码报缺了哪一个。
//!
//! 字段照模板的规矩转义（`08-上下文投影.md` 第五节「模板与转义怎么写」）。由执行器从资源目录读好
//! 交进来，造会话时读一次，冻结在会话上。

use std::collections::BTreeMap;

use miyu_kernel::template::{Template, TemplateError};

use crate::text_file;

mod blob_missing;
mod hosted;
mod path_only;
pub use blob_missing::BlobMissingSources;
pub use hosted::{HOSTED_TEXT_BYTES, HostedToolSources};
pub use path_only::PathOnlySources;

/// 那几句，各是一份读好的模板。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverTexts {
    /// 图片发不了。
    image_omitted: Template,
    /// 文件发不了。
    file_omitted: Template,
    /// 工具一个字都没回。
    no_output: Template,
    /// 挪到后面的图片、文件前面的那一句。
    tool_attachments: Template,
    /// 只有图片、文件，没有字的那条结果里写的。
    tool_attachments_only: Template,
    /// 文本文件的三句；以前造的快照里没有。
    text_file: Option<TextFile>,
    /// 带名字的图片的三句；以前造的快照里没有。
    image_name: Option<ImageName>,
    /// 替它看的图的三句（施工 8-17）；以前造的快照里没有。
    image_description: Option<ImageDescription>,
    /// 看不了的附件带路径的两句（施工 3-9 五补）；以前造的快照里没有。
    attached_path: Option<AttachedPath>,
    /// 看得了的附件开头带路径的两句（施工 3-9 六补）；以前造的快照里没有。
    open_path: Option<OpenPath>,
    /// 只有路径的附件的两句（施工 AT-1）；以前造的快照里没有。
    path_only: Option<path_only::PathOnly>,
    /// 供应商侧工具写成的字的四份（施工 HT-2）；以前造的快照里没有。
    hosted: Option<hosted::Hosted>,
    /// blob 没了的两句（施工 BL-1）；以前造的快照里没有。
    blob_missing: Option<blob_missing::BlobMissing>,
}

/// 看得了的附件开头带路径的两句（施工 3-9 六补）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct OpenPath {
    /// 能看图时图片前面：字段是 `name`、`path`。
    image: Template,
    /// 照字放进消息的文本文件开头：字段是 `name`、`path`。
    file: Template,
}

/// 看不了的附件带路径的两句（施工 3-9 五补）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct AttachedPath {
    /// 图片：字段是 `name`、`path`。
    image: Template,
    /// 文件：字段是 `name`、`media_type`、`size`、`path`。
    file: Template,
}

/// 替它看的图的三句（施工 8-17）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct ImageDescription {
    /// 转述前面，不带名字的图。
    open: Template,
    /// 转述前面，带名字的图：字段是 `name`。
    open_named: Template,
    /// 转述后面。
    close: Template,
}

/// 文本文件的三句（施工 3-9 三补）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct TextFile {
    /// 开头，带文件名。
    open: Template,
    /// 截过的：给了多少、一共多少字节。
    cut: Template,
    /// 收尾。
    close: Template,
}

/// 带名字的图片的三句（施工 3-9 四补）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct ImageName {
    /// 图片前面，带文件名。
    open: Template,
    /// 图片后面。
    close: Template,
    /// 不能看图时的占位，带文件名。
    omitted: Template,
}

/// 那几句的原文，照资源目录里的文件名。
#[derive(Debug, Clone, Copy)]
pub struct DriverTextSources<'a> {
    /// `image-omitted.txt`。
    pub image_omitted: &'a str,
    /// `file-omitted.txt`。
    pub file_omitted: &'a str,
    /// `no-output.txt`。
    pub no_output: &'a str,
    /// `tool-attachments.txt`。
    pub tool_attachments: &'a str,
    /// `tool-attachments-only.txt`。
    pub tool_attachments_only: &'a str,
    /// 文本文件的三句（施工 3-9 三补）；以前造的快照里没有的是 `None`。
    pub text_file: Option<TextFileSources<'a>>,
    /// 带名字的图片的三句（施工 3-9 四补）；以前造的快照里没有的是 `None`。
    pub image_name: Option<ImageNameSources<'a>>,
    /// 替它看的图的三句（施工 8-17）；以前造的快照里没有的是 `None`。
    pub image_description: Option<ImageDescriptionSources<'a>>,
    /// 看不了的附件带路径的两句（施工 3-9 五补）；以前造的快照里没有的是 `None`。
    pub attached_path: Option<AttachedPathSources<'a>>,
    /// 看得了的附件开头带路径的两句（施工 3-9 六补）；以前造的快照里没有的是 `None`。
    pub open_path: Option<OpenPathSources<'a>>,
    /// 只有路径的附件的两句（施工 AT-1）；以前造的快照里没有的是 `None`。
    pub path_only: Option<PathOnlySources<'a>>,
    /// 供应商侧工具写成的字的四份（施工 HT-2）；以前造的快照里没有的是 `None`。
    pub hosted_tool: Option<HostedToolSources<'a>>,
    /// blob 没了的两句（施工 BL-1）；以前造的快照里没有的是 `None`。
    pub blob_missing: Option<BlobMissingSources<'a>>,
}

/// 看得了的附件开头带路径的两句的原文（施工 3-9 六补）。
#[derive(Debug, Clone, Copy)]
pub struct OpenPathSources<'a> {
    /// `image-open-path.txt`。
    pub image_open_path: &'a str,
    /// `file-open-path.txt`。
    pub file_open_path: &'a str,
}

/// 看不了的附件带路径的两句的原文（施工 3-9 五补）。
#[derive(Debug, Clone, Copy)]
pub struct AttachedPathSources<'a> {
    /// `image-omitted-path.txt`。
    pub image_omitted_path: &'a str,
    /// `file-omitted-path.txt`。
    pub file_omitted_path: &'a str,
}

/// 替它看的图的三句的原文（施工 8-17）。
#[derive(Debug, Clone, Copy)]
pub struct ImageDescriptionSources<'a> {
    /// `image-description-open.txt`。
    pub image_description_open: &'a str,
    /// `image-description-open-named.txt`。
    pub image_description_open_named: &'a str,
    /// `image-description-close.txt`。
    pub image_description_close: &'a str,
}

/// 文本文件的三句的原文（施工 3-9 三补）。
#[derive(Debug, Clone, Copy)]
pub struct TextFileSources<'a> {
    /// `file-open.txt`。
    pub file_open: &'a str,
    /// `file-cut.txt`。
    pub file_cut: &'a str,
    /// `file-close.txt`。
    pub file_close: &'a str,
}

/// 带名字的图片的三句的原文（施工 3-9 四补）。
#[derive(Debug, Clone, Copy)]
pub struct ImageNameSources<'a> {
    /// `image-open.txt`。
    pub image_open: &'a str,
    /// `image-close.txt`。
    pub image_close: &'a str,
    /// `image-omitted-named.txt`。
    pub image_omitted_named: &'a str,
}

impl DriverTexts {
    /// 读几份模板，读好以后拿字段试着换一次。
    ///
    /// # Errors
    ///
    /// 模板的写法坏了，或者要了不该有的字段，返回 [`TemplateError`]。
    pub fn new(sources: DriverTextSources<'_>) -> Result<DriverTexts, TemplateError> {
        let text_file = sources
            .text_file
            .map(|text| -> Result<TextFile, TemplateError> {
                Ok(TextFile {
                    open: Template::parse(text.file_open)?,
                    cut: Template::parse(text.file_cut)?,
                    close: Template::parse(text.file_close)?,
                })
            })
            .transpose()?;
        let image_name = sources
            .image_name
            .map(|image| -> Result<ImageName, TemplateError> {
                Ok(ImageName {
                    open: Template::parse(image.image_open)?,
                    close: Template::parse(image.image_close)?,
                    omitted: Template::parse(image.image_omitted_named)?,
                })
            })
            .transpose()?;
        let image_description = sources
            .image_description
            .map(|wrap| -> Result<ImageDescription, TemplateError> {
                Ok(ImageDescription {
                    open: Template::parse(wrap.image_description_open)?,
                    open_named: Template::parse(wrap.image_description_open_named)?,
                    close: Template::parse(wrap.image_description_close)?,
                })
            })
            .transpose()?;
        let attached_path = sources
            .attached_path
            .map(|path| -> Result<AttachedPath, TemplateError> {
                Ok(AttachedPath {
                    image: Template::parse(path.image_omitted_path)?,
                    file: Template::parse(path.file_omitted_path)?,
                })
            })
            .transpose()?;
        let open_path = sources
            .open_path
            .map(|path| -> Result<OpenPath, TemplateError> {
                Ok(OpenPath {
                    image: Template::parse(path.image_open_path)?,
                    file: Template::parse(path.file_open_path)?,
                })
            })
            .transpose()?;
        let texts = DriverTexts {
            image_omitted: Template::parse(sources.image_omitted)?,
            file_omitted: Template::parse(sources.file_omitted)?,
            no_output: Template::parse(sources.no_output)?,
            tool_attachments: Template::parse(sources.tool_attachments)?,
            tool_attachments_only: Template::parse(sources.tool_attachments_only)?,
            text_file,
            image_name,
            image_description,
            attached_path,
            open_path,
            path_only: sources
                .path_only
                .map(path_only::PathOnly::new)
                .transpose()?,
            hosted: sources.hosted_tool.map(hosted::Hosted::new).transpose()?,
            blob_missing: sources
                .blob_missing
                .map(blob_missing::BlobMissing::new)
                .transpose()?,
        };
        texts.file_omitted.render(&file("", "", ""))?;
        if let Some(path) = &texts.open_path {
            path.image.render(&from(named(""), ""))?;
            path.file.render(&from(named(""), ""))?;
        }
        if let Some(path) = &texts.attached_path {
            path.image.render(&from(named(""), ""))?;
            path.file.render(&from(file("", "", ""), ""))?;
        }
        let mut plain = vec![
            &texts.image_omitted,
            &texts.no_output,
            &texts.tool_attachments,
            &texts.tool_attachments_only,
        ];
        if let Some(text) = &texts.text_file {
            text.open.render(&named(""))?;
            text.cut.render(&cut("", ""))?;
            plain.push(&text.close);
        }
        if let Some(image) = &texts.image_name {
            image.open.render(&named(""))?;
            image.omitted.render(&named(""))?;
            plain.push(&image.close);
        }
        if let Some(wrap) = &texts.image_description {
            wrap.open_named.render(&named(""))?;
            plain.push(&wrap.open);
            plain.push(&wrap.close);
        }
        for plain in plain {
            plain.render(&BTreeMap::new())?;
        }
        Ok(texts)
    }

    /// 模型不能看图，图片换成的这一句。带名字 `name` 的、快照里有带名字的那一句的（施工 3-9 四补），写上名字；再带
    /// 原来的路径 `path`、快照里有带路径的那一句的（施工 3-9 五补），名字、路径都写上；别的是不带名字的那一句。
    pub fn image_omitted(&self, name: Option<&str>, path: Option<&str>) -> String {
        match (name, path, &self.attached_path, &self.image_name) {
            (Some(name), Some(path), Some(attached), _) => {
                render(&attached.image, &from(named(name), path))
            }
            (Some(name), _, _, Some(image)) => render(&image.omitted, &named(name)),
            _ => render(&self.image_omitted, &BTreeMap::new()),
        }
    }

    /// 模型不能看图、这张图有转述 `description` 的，图片换成的这一段（施工 8-17）：开头（带名字 `name` 的用带名字的那一份）、
    /// 转述原文（不转义，末尾没有换行的补一个）、收尾。快照里没有这三句的，交回空的：照旧写占位。
    pub fn image_described(&self, name: Option<&str>, description: &str) -> Option<String> {
        let wrap = self.image_description.as_ref()?;
        let mut out = match name {
            Some(name) => render(&wrap.open_named, &named(name)),
            None => render(&wrap.open, &BTreeMap::new()),
        };
        out.push_str(description);
        if !description.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&render(&wrap.close, &BTreeMap::new()));
        Some(out)
    }

    /// 能看图时，带名字 `name` 的图片前后的两段：开头、收尾（施工 3-9 四补）。带路径 `path`、快照里有带路径的那一句的
    /// （施工 3-9 六补），开头写上名字和路径。不带名字的、快照里没有这几句的，交回空的：图片前后什么都不加。
    pub fn image_tags(&self, name: Option<&str>, path: Option<&str>) -> Option<(String, String)> {
        let (name, image) = (name?, self.image_name.as_ref()?);
        let open = match (path, &self.open_path) {
            (Some(path), Some(open)) => render(&open.image, &from(named(name), path)),
            _ => render(&image.open, &named(name)),
        };
        Some((open, render(&image.close, &BTreeMap::new())))
    }

    /// 模型不能读这个文件，换成的这一句：`size` 是它有几个字节。带原来的路径 `path`、快照里有带路径的那一句的（施工
    /// 3-9 五补），写上路径。
    pub fn file_omitted(
        &self,
        name: &str,
        media_type: &str,
        size: usize,
        path: Option<&str>,
    ) -> String {
        let size = size.to_string();
        let fields = file(name, media_type, &size);
        match (path, &self.attached_path) {
            (Some(path), Some(attached)) => render(&attached.file, &from(fields, path)),
            _ => render(&self.file_omitted, &fields),
        }
    }

    /// 文本文件 `name` 照字放进消息：开头、截过的那一句、给她看的那一截、收尾。`text` 是整份的内容。带路径 `path`、
    /// 快照里有带路径的那一句的（施工 3-9 六补），开头写上名字和路径。快照里没有这三句的，交回空的：照别的文件写占位。
    pub fn text_file(&self, name: &str, path: Option<&str>, text: &str) -> Option<String> {
        let wrap = self.text_file.as_ref()?;
        let mut out = match (path, &self.open_path) {
            (Some(path), Some(open)) => render(&open.file, &from(named(name), path)),
            _ => render(&wrap.open, &named(name)),
        };
        let shown = text_file::shown(text);
        if shown.len() < text.len() {
            let (given, total) = (shown.len().to_string(), text.len().to_string());
            out.push_str(&render(&wrap.cut, &cut(&given, &total)));
        }
        out.push_str(shown);
        if !shown.is_empty() && !shown.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&render(&wrap.close, &BTreeMap::new()));
        Some(out)
    }

    /// 工具一个字都没回。
    pub fn no_output(&self) -> String {
        render(&self.no_output, &BTreeMap::new())
    }

    /// 挪到后面的图片、文件前面的那一句。
    pub fn tool_attachments(&self) -> String {
        render(&self.tool_attachments, &BTreeMap::new())
    }

    /// 只有图片、文件，没有字的那条结果里写的。
    pub fn tool_attachments_only(&self) -> String {
        render(&self.tool_attachments_only, &BTreeMap::new())
    }
}

/// 造的时候试换过，字段都有，换不出来就是模板的检查漏了。
fn render(template: &Template, fields: &BTreeMap<&str, &str>) -> String {
    template.render(fields).expect("造的时候试换过，字段都有")
}

fn file<'a>(name: &'a str, media_type: &'a str, size: &'a str) -> BTreeMap<&'a str, &'a str> {
    BTreeMap::from([("name", name), ("media_type", media_type), ("size", size)])
}

/// 只有文件名的字段。
/// 字段 `fields` 再加上原来的路径 `path`（施工 3-9 五补）。
fn from<'a>(mut fields: BTreeMap<&'a str, &'a str>, path: &'a str) -> BTreeMap<&'a str, &'a str> {
    fields.insert("path", path);
    fields
}

fn named(name: &str) -> BTreeMap<&str, &str> {
    BTreeMap::from([("name", name)])
}

fn cut<'a>(shown: &'a str, total: &'a str) -> BTreeMap<&'a str, &'a str> {
    BTreeMap::from([("shown", shown), ("total", total)])
}

#[cfg(test)]
mod tests;
