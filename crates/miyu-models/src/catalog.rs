//! models.dev 的目录（`internal/blueprint/models.md`「怎么走」第二条第 1、2 条，施工 8-7）：安装包带的是原样的 `api.json`，
//! 读的时候只读用得上的格，不认识的格不理（`parse.rs`）；后台拉的边收边读，缓存里只留整理好的一份（施工 LW-39，`digest.rs`）。
//!
//! - 供应商：`id`、`name`、`env`、`npm`、`api`、`doc`、`models`；
//! - 模型：`id`、`name`、`family`、`tool_call`、`modalities.input`、`limit`（`context`、`input`、`output`）、`cost`、
//!   `reasoning_options`、`status`、`release_date`（施工 8-11，推荐模型用）、`provider.npm`、`interleaved`（施工 8-14：这个模型
//!   走哪种驱动、交错思考写在哪个字段）、`provider.api`（施工 GO-1：这个模型走哪个地址）、`temperature`（施工 8-22：能不能调温度）。窗口取 `limit.context` 和 `limit.input` 里小的那个。
//!
//! 一个模型的格坏了（类型不对、数是负的），跳过它，交回它的名字由读的一方记一行；一家供应商自己的格坏了，整家跳过。
//! 整份不是 JSON 对象的，算读不了。读好以后照名字建两份索引：一模一样的名字、规整以后的名字（[`crate::matching`]）。
//!
//! 存法要紧凑（施工 V-2 下）：出厂的快照有八千多个模型，原来每个名字、家族、日期各存一份、索引里再各抄一份，读进来占约
//! 11.5 MB、十三万多次分配，核心空闲时的内存一大半是它。现在同样的字只存一份（[`Text`]：模型名既是表的键也是索引里的那一
//! 份，家族、日期这些照字共用），认得的几种输入是几个开关（[`Inputs`]）。施工 V-5 中再压一次（约 8.5 MB → 约 3 MB）：模型表、
//! 索引从 `BTreeMap` 换成排好的一排（[`ModelTable`]、`index.rs`），价格、思考强度照原文共用一份（八千多个模型，价格只有
//! 两千来种写法，思考强度八十来种）。

mod digest;
mod index;
mod inputs;
mod lookup;
mod parse;
mod price;
mod recall;
mod table;

pub use digest::VERSION as DIGEST_VERSION;
pub use inputs::Inputs;
pub use lookup::{
    CatalogListing, CatalogLookup, ModelSide, ProviderSide, listing_side, model_side, provider_side,
};
pub use price::{Price, Rates, Tier, USD};
pub use recall::{RECALL_VERSION, Recall, Recalled, Recalling};
pub use table::ModelTable;

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::matching::normalize;
use index::Index;
use parse::Texts;

/// 目录里共用的一段字：同样的字只存一份，抄一份只是多一个引用（施工 V-2 下）。
pub type Text = Arc<str>;

/// 读好的目录。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Catalog {
    providers: BTreeMap<Text, CatalogProvider>,
    /// 一模一样的模型名 → 列了它的（供应商，模型），照字节排。
    named: Index,
    /// 规整以后的模型名 → 同上。
    normalized: Index,
    /// 每一家规整过的编号、规整过的地址（施工 V-12：认供应商时每次都要比一遍，原来每次每家现规整），照编号的字节排。
    recognized: Vec<(String, Option<String>, Text)>,
}

/// 目录里的一个条目：供应商的编号、模型名，和表里的键是同一份。
pub type Entry = (Text, Text);

/// 目录里的一家供应商。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatalogProvider {
    /// 编号。
    pub id: String,
    /// 显示名。
    pub name: Option<String>,
    /// 找 key 的环境变量。
    pub env: Vec<String>,
    /// AI SDK 的包名：照档案的 `[npm]` 认驱动。
    pub npm: Option<String>,
    /// 地址。
    pub api: Option<String>,
    /// 文档。
    pub doc: Option<String>,
    /// 模型：名字 → 资料。
    pub models: ModelTable,
}

/// 目录里的一个模型：只有用得上的格。能写成 JSON、读回来（施工 V-25 上：查目录记下来的答里有它，[`Recalled`]）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CatalogModel {
    /// 显示名。
    pub name: Option<Text>,
    /// 家族：认原厂用（[`crate::matching`] 第 6 条）。
    pub family: Option<Text>,
    /// 能不能调工具。
    pub tools: Option<bool>,
    /// 能收的输入里认得的几种：`text`、`image`、`pdf`、`audio`、`video`。没写的没有。
    pub inputs: Option<Inputs>,
    /// 窗口：`limit.context` 和 `limit.input` 里小的那个。
    pub window: Option<u64>,
    /// 最大输出：`limit.output`。
    pub max_output: Option<u64>,
    /// 价格，美元。原文写得一样的模型共用一份（施工 V-5 中）。
    pub price: Option<Arc<Price>>,
    /// 思考强度：`effort` 的几档（规整过）、有没有开关（施工 8-18）。都没有的没有。原文写得一样的共用一份（施工 V-5 中）。
    pub reasoning: Option<Arc<Reasoning>>,
    /// 能不能调温度（`temperature`，施工 8-22）。没写的没有：当能调。
    pub temperature: Option<bool>,
    /// `deprecated`、`beta` 这类。
    pub status: Option<Text>,
    /// 发布日期，原样（`2026-09-10`）：照字比新旧（施工 8-11，第一次接入推荐模型用）。
    pub release_date: Option<Text>,
    /// 这个模型自己的 AI SDK 包名（`provider.npm`，施工 8-14）：和这一家的不一样的才写，照档案的 `[npm]` 认驱动。
    pub npm: Option<Text>,
    /// 这个模型自己的地址（`provider.api`，施工 GO-1）：一家按协议分地址的（opencode 2026-11 起 `…/openai/v1`、
    /// `…/anthropic/v1`）每个模型写着自己那条，跟着 `npm` 走。认不认归合资料的一方（[`crate::provider::Provider::for_model`]）。
    pub api: Option<Text>,
    /// 交错思考写回哪个字段（`interleaved` 写成 `{"field": …}` 的那个字段名，施工 8-14）：`true` 这类说不出字段的没有。认不
    /// 认这个字段名归合资料的一方（[`crate::provider::Provider::for_model`]）。
    pub interleaved: Option<Text>,
}

/// 目录里一个模型的思考强度（施工 8-18，`models.md`「模型的资料」）：开关算不算、能不能关，合资料时照这一家的档案定
/// （[`crate::effort::offered`]）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reasoning {
    /// `effort` 的几档：`none`、`disabled` 读成 `off`，重复的只留第一个（[`crate::effort::levels`]）。没有的是空的。
    pub levels: Vec<String>,
    /// 有 `toggle`：能开关思考。
    pub toggle: bool,
}

/// 在用的目录：读好的，和它是哪一份、什么时候拉的（`model.list` 的 `catalog`，来源的 `fetched`）。
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// 目录。
    pub catalog: Catalog,
    /// 哪一份。
    pub source: CatalogSource,
    /// 什么时候拉的：`meta` 里的原样。
    pub fetched: String,
}

/// 在用的是哪一份目录。JSON 里的写法同 [`CatalogSource::as_str`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogSource {
    /// 安装包带的快照：施工 LW-39 起安装包不带目录，不再读出这一种，只在以前记下的答里还有。
    Snapshot,
    /// 缓存目录里后台拉的。
    Cache,
}

impl CatalogSource {
    /// 协议、运行日志上的写法。
    pub fn as_str(self) -> &'static str {
        match self {
            CatalogSource::Snapshot => "snapshot",
            CatalogSource::Cache => "cache",
        }
    }
}

/// 读的结果：目录，和跳过的（`<供应商>` 或 `<供应商>/<模型>`）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Read {
    /// 目录。
    pub catalog: Catalog,
    /// 坏了跳过的。
    pub skipped: Vec<String>,
}

impl Catalog {
    /// 照名字建索引：条目、键都是表里那一份的引用，规整以后的名字照字共用。
    fn index(&mut self, texts: &mut Texts) {
        let count = self.model_count();
        let mut named = Vec::with_capacity(count);
        let mut normalized = Vec::with_capacity(count);
        for (provider, entry) in &self.providers {
            for model in entry.models.keys() {
                let at = (Arc::clone(provider), Arc::clone(model));
                named.push((Arc::clone(model), at.clone()));
                normalized.push((texts.get(&normalize(model)), at));
            }
        }
        self.named = Index::of(named);
        self.normalized = Index::of(normalized);
        self.index_providers();
    }

    /// 每一家规整过的编号、地址（施工 V-12）：建目录、从整理好的那一份读回来都照它建。
    fn index_providers(&mut self) {
        self.recognized = self
            .providers
            .iter()
            .map(|(id, entry)| {
                let api = entry.api.as_deref().map(crate::matching::address);
                (crate::matching::squeezed(id), api, Arc::clone(id))
            })
            .collect();
    }

    /// 规整过的编号是 `squeezed` 的头一家（照编号的字节排，施工 V-12）。
    pub(crate) fn similar(&self, squeezed: &str) -> Option<&Text> {
        self.recognized
            .iter()
            .find(|(similar, _, _)| similar == squeezed)
            .map(|(_, _, id)| id)
    }

    /// 规整过的地址是 `address` 的头一家（照编号的字节排，施工 V-12）。
    pub(crate) fn at_address(&self, address: &str) -> Option<&Text> {
        self.recognized
            .iter()
            .find(|(_, api, _)| api.as_deref() == Some(address))
            .map(|(_, _, id)| id)
    }

    /// 编号是 `id` 的那一家。
    pub fn provider(&self, id: &str) -> Option<&CatalogProvider> {
        self.providers.get(id)
    }

    /// 全部供应商，照编号排。
    pub fn providers(&self) -> impl Iterator<Item = &CatalogProvider> {
        self.providers.values()
    }

    /// 那一家的那个模型。
    pub fn model(&self, provider: &str, model: &str) -> Option<&CatalogModel> {
        self.providers.get(provider)?.models.get(model)
    }

    /// 有几个模型。
    pub fn model_count(&self) -> usize {
        self.providers
            .values()
            .map(|entry| entry.models.len())
            .sum()
    }

    /// 名字和 `name` 一模一样的条目，照字节排。
    pub fn named(&self, name: &str) -> &[Entry] {
        self.named.get(name)
    }

    /// 规整以后是 `normalized` 的条目，照字节排。
    pub fn normalized(&self, normalized: &str) -> &[Entry] {
        self.normalized.get(normalized)
    }
}

#[cfg(test)]
mod tests;
