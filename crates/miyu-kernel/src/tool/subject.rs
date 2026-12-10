//! 工具标题后面跟哪个参数的值（`subject`，施工 PK-H1，`internal/blueprint/view.md`「标题那一句」）：写一个参数名，或者照先后
//! 写几个、取第一个有值的。核心自带的工具的字（`human/<语言>.json` 的 `tools.<名字>.subject`）、扩展登记时交的（`provide` 的
//! `subject`）、视图投影、`miyu ask`、头，都照这一个类型读、照 [`Subject::pick`] 取，规矩只有一份。
//!
//! 写回去照读进来的样子：只有一个的写成字符串，几个的写成数组（`human.get` 交出去的、登记缓存里的，旧的写法一个字节不变）。

use serde::de::{self, Deserializer};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 标题后面跟哪个参数：至少一个参数名，照写的先后。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject(Vec<String>);

impl Subject {
    /// 只跟参数 `name` 的。
    pub fn one(name: impl Into<String>) -> Subject {
        Subject(vec![name.into()])
    }

    /// 写的几个参数名，照先后；至少一个。
    pub fn names(&self) -> &[String] {
        &self.0
    }

    /// 写在最前面的那一个参数名。
    pub fn first(&self) -> &str {
        self.0.first().map(String::as_str).unwrap_or_default()
    }

    /// 参数 `args` 里第一个有值的：那个参数名和它的值。有值是不空的字符串，或者头一项是不空的字符串的数组（取头一项，同供应商
    /// 侧工具的对象，施工 DSR-4）；没有这个参数、是空的、是数字这些别的都算没值。一个都没值的是 `None`。
    pub fn pick<'a, 'v>(&'a self, args: &'v Value) -> Option<(&'a str, &'v str)> {
        self.0.iter().find_map(|name| {
            let value = args.get(name)?;
            let text = value
                .as_str()
                .or_else(|| value.as_array()?.first()?.as_str())?;
            (!text.is_empty()).then_some((name.as_str(), text))
        })
    }
}

impl Serialize for Subject {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0.as_slice() {
            [one] => serializer.serialize_str(one),
            many => many.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Subject {
    /// 字符串，或者不空的字符串数组；别的写法读不成。
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Subject, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Written {
            One(String),
            Many(Vec<String>),
        }
        match Written::deserialize(deserializer)
            .map_err(|_| de::Error::custom("expected a parameter name or a list of them"))?
        {
            Written::One(name) => Ok(Subject::one(name)),
            Written::Many(names) if !names.is_empty() => Ok(Subject(names)),
            Written::Many(_) => Err(de::Error::custom("the list of parameter names is empty")),
        }
    }
}

#[cfg(test)]
mod tests;
