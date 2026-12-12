//! 头模板里照这一次请求填的几格（施工 PH-3，`internal/blueprint/models.md` 的 `headers`）：`{model}`、`{context_window}`、
//! `{max_output}`。中转代理靠头知道这一次的模型、窗口、最大输出。
//!
//! 换模板分两步：挑候选时照种子、密钥换好（[`super::fill`]），交回 [`Filled`]；这几格要等真发的那一刻，照这一次的
//! [`Sent`] 填（[`Filled::finish`]）。哪一格这一次没有值（窗口、最大输出不知道，或者根本不是一次模型请求），整条头不发，
//! 不发空值、不报错。

use std::fmt;

/// 照这一次请求填的一格。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// `{model}`：真发给上游的模型名，照供应商那边的叫法（请求体里 `model` 写的那个）。
    Model,
    /// `{context_window}`：这个模型这一次的上下文窗口，十进制的 token 数。
    ContextWindow,
    /// `{max_output}`：这一次的最大输出，十进制的 token 数。
    MaxOutput,
}

impl Field {
    /// 括号里写的名字认成哪一格；别的没有。
    pub(super) fn of(name: &str) -> Option<Field> {
        match name {
            "model" => Some(Field::Model),
            "context_window" => Some(Field::ContextWindow),
            "max_output" => Some(Field::MaxOutput),
            _ => None,
        }
    }

    /// 这一格在 `sent` 里的值；没有的没有。
    fn value(self, sent: &Sent<'_>) -> Option<String> {
        match self {
            Field::Model => Some(sent.model.to_string()),
            Field::ContextWindow => sent.context_window.map(|tokens| tokens.to_string()),
            Field::MaxOutput => sent.max_output.map(|tokens| tokens.to_string()),
        }
    }
}

/// 这一次请求的实际值（施工 PH-3）：路由在发的那一刻交。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent<'a> {
    /// 真发给上游的模型名，照供应商那边的叫法。
    pub model: &'a str,
    /// 这个模型这一次的上下文窗口；不知道的没有。
    pub context_window: Option<u64>,
    /// 这一次的最大输出；不知道的没有。
    pub max_output: Option<u64>,
}

/// 换好种子、取好密钥的头值，只差照这一次请求填的几格（[`super::fill`] 交回）。里面可能有密钥的真值：`Debug` 不写值。
#[derive(Clone, PartialEq, Eq)]
pub struct Filled(pub(super) Vec<Part>);

/// [`Filled`] 的一段。
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Part {
    /// 已经换好的字。
    Text(String),
    /// 等这一次请求填的一格。
    Field(Field),
}

impl Filled {
    /// 用不用得到这一次请求的值：用得到的要等真发的那一刻填（[`Filled::finish`]）。
    pub fn waits(&self) -> bool {
        self.0.iter().any(|part| matches!(part, Part::Field(_)))
    }

    /// 照这一次请求 `sent` 填好；不是模型请求的（试一家、查额度、列模型）交 `None`。用到的哪一格没有值，整条不发，交回
    /// `None`；用不到的照原样交回，和以前一个字节不差。
    pub fn finish(&self, sent: Option<&Sent<'_>>) -> Option<String> {
        let mut value = String::new();
        for part in &self.0 {
            match part {
                Part::Text(text) => value.push_str(text),
                Part::Field(field) => value.push_str(&field.value(sent?)?),
            }
        }
        Some(value)
    }
}

impl fmt::Debug for Filled {
    /// 值里可能有密钥：只写要等的是哪几格。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let fields: Vec<Field> = self
            .0
            .iter()
            .filter_map(|part| match part {
                Part::Field(field) => Some(*field),
                Part::Text(_) => None,
            })
            .collect();
        f.debug_tuple("Filled").field(&fields).finish()
    }
}
