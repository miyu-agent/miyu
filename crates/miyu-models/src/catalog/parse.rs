//! 读 `api.json` 的原文（施工 8-7，`internal/blueprint/models.md`「怎么走」第二条第 2 条）：只读用得上的格，不认识的格不理。
//!
//! 一遍读完（施工 LW-39，照 LiteMiyu2 的做法）：最外层一家一家地读，一次只拿着一家的原文，读成资料就放掉；整份原文不必
//! 先放进内存，后台更新边下边解压边读（[`Catalog::read_from`]）。读本机的一整段字的（[`Catalog::parse`]）走同一条路，
//! 读出来的一样。
//!
//! 坏了跳过的照旧：一个模型的格坏了只跳过它，一家供应商自己的格坏了整家跳过；同一家写了两遍的以后一段为准（原来先读成
//! 一张表，后写的盖掉先写的）。整份不是 JSON 对象的、最外层写坏了的、后面还跟着别的字的，算读不了。

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use serde::Deserialize;
use serde::de::{DeserializeSeed, Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;

use super::{Catalog, CatalogModel, CatalogProvider, ModelTable, Read, Reasoning, Text, price};
use crate::catalog::Price;

/// 边取边读时一次从底下取多少。
const BUFFER: usize = 64 * 1024;

/// 一家供应商的原文：模型先不读，一个个读，坏一个不连累别的。
#[derive(Deserialize)]
struct RawProvider<'a> {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    env: Vec<String>,
    #[serde(default)]
    npm: Option<String>,
    #[serde(default)]
    api: Option<String>,
    #[serde(default)]
    doc: Option<String>,
    #[serde(default, borrow)]
    models: BTreeMap<String, &'a RawValue>,
}

/// 一个模型的原文里用得上的格：字能借原文的就借，不另分配（施工 V-2 下）。
#[derive(Deserialize)]
struct RawModel<'a> {
    #[serde(default, borrow)]
    name: Option<Cow<'a, str>>,
    #[serde(default, borrow)]
    family: Option<Cow<'a, str>>,
    #[serde(default)]
    tool_call: Option<bool>,
    #[serde(default, borrow)]
    modalities: Option<Modalities<'a>>,
    #[serde(default)]
    limit: Option<Limit>,
    /// 价格、思考强度先收原文，写得一样的只读一次（[`Shared`]，施工 V-5 中）。
    #[serde(default, borrow)]
    cost: Option<&'a RawValue>,
    #[serde(default, borrow)]
    reasoning_options: Option<&'a RawValue>,
    #[serde(default)]
    temperature: Option<bool>,
    #[serde(default, borrow)]
    status: Option<Cow<'a, str>>,
    #[serde(default, borrow)]
    release_date: Option<Cow<'a, str>>,
    #[serde(default, borrow)]
    provider: Option<ModelProvider<'a>>,
    /// 写法不一（`true`、`{"field": …}`），原样收下再看，不为它跳过整个模型。
    #[serde(default)]
    interleaved: Option<serde_json::Value>,
}

/// 模型上的 `provider`：只用 `npm`、`api`。
#[derive(Deserialize)]
struct ModelProvider<'a> {
    #[serde(default, borrow)]
    npm: Option<Cow<'a, str>>,
    #[serde(default, borrow)]
    api: Option<Cow<'a, str>>,
}

#[derive(Deserialize)]
struct Modalities<'a> {
    #[serde(default, borrow)]
    input: Option<Vec<Cow<'a, str>>>,
}

#[derive(Deserialize)]
struct Limit {
    #[serde(default)]
    context: Option<u64>,
    #[serde(default)]
    input: Option<u64>,
    #[serde(default)]
    output: Option<u64>,
}

/// `reasoning_options` 里的一项：`{"type":"toggle"}` 或 `{"type":"effort","values":[…]}`，别的不理。几级里写了 `null` 的
/// 不算一级（真目录里 sarvam 的两个模型这么写，不为它跳过整个模型）。
#[derive(Deserialize)]
struct ReasoningOption {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    values: Vec<Option<String>>,
}

impl Catalog {
    /// 读 `api.json` 的原文。
    ///
    /// # Errors
    ///
    /// 不是 JSON，或者最外层不是一张「编号 → 供应商」的表：原话说是目录。
    pub fn parse(text: &str) -> Result<Read, String> {
        read_with(&mut serde_json::Deserializer::from_str(text))
    }

    /// 同 [`Catalog::parse`]，边从 `reader` 里取边读（施工 LW-39）：后台更新时交给它的是边下边解压的正文，整份原文不进内存。
    /// 自己带一层缓冲，一次取 64 KiB。
    ///
    /// # Errors
    ///
    /// 同 [`Catalog::parse`]；`reader` 出错的（断了、解压坏了、超了上限）原话接在后面。
    pub fn read_from(reader: impl std::io::Read) -> Result<Read, String> {
        // 一个字节一个字节地取（serde_json 的读法），不带缓冲每取一个字节都要穿过解压、通道那几层。
        let buffered = std::io::BufReader::with_capacity(BUFFER, reader);
        read_with(&mut serde_json::Deserializer::from_reader(buffered))
    }
}

/// 一遍读完：最外层一家一家地交给 [`Reading::provider`]，读完再看后面没有别的字。
fn read_with<'de, R: serde_json::de::Read<'de>>(
    de: &mut serde_json::Deserializer<R>,
) -> Result<Read, String> {
    let mut reading = Reading::default();
    Top(&mut reading)
        .deserialize(&mut *de)
        .and_then(|()| de.end())
        .map_err(|error| format!("catalog not readable: {error}"))?;
    Ok(reading.finish())
}

/// 最外层「编号 → 供应商」的表：一家的原文读出来就交出去，不攒着。
struct Top<'r>(&'r mut Reading);

impl<'de> DeserializeSeed<'de> for Top<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for Top<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a map")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(id) = map.next_key::<String>()? {
            let provider: Box<RawValue> = map.next_value()?;
            self.0.provider(id, &provider);
        }
        Ok(())
    }
}

/// 读到一半的目录。
#[derive(Default)]
struct Reading {
    providers: BTreeMap<Text, CatalogProvider>,
    /// 跳过的，照供应商的编号分开记：同一家写了两遍的，照以后一段的算。
    skipped: BTreeMap<String, Vec<String>>,
    shared: Shared,
}

impl Reading {
    /// 读一家：自己的格坏了整家跳过，模型坏了跳过那一个。
    fn provider(&mut self, id: String, raw: &RawValue) {
        self.providers.remove(id.as_str());
        let Ok(provider) = serde_json::from_str::<RawProvider<'_>>(raw.get()) else {
            self.skipped.insert(id.clone(), vec![id]);
            return;
        };
        let mut skipped = Vec::new();
        let mut models = Vec::with_capacity(provider.models.len());
        for (name, model) in provider.models {
            let model = serde_json::from_str::<RawModel<'_>>(model.get())
                .ok()
                .and_then(|model| CatalogModel::of(model, &mut self.shared));
            match model {
                Some(model) => models.push((self.shared.texts.get(&name), model)),
                None => skipped.push(format!("{id}/{name}")),
            }
        }
        let entry = CatalogProvider {
            id: id.clone(),
            name: provider.name,
            env: provider.env,
            npm: provider.npm,
            api: provider.api,
            doc: provider.doc,
            models: ModelTable::of(models),
        };
        self.providers.insert(self.shared.texts.get(&id), entry);
        self.skipped.insert(id, skipped);
    }

    /// 读完：建索引，跳过的照编号排。
    fn finish(mut self) -> Read {
        let mut catalog = Catalog {
            providers: self.providers,
            ..Catalog::default()
        };
        catalog.index(&mut self.shared.texts);
        Read {
            catalog,
            skipped: self.skipped.into_values().flatten().collect(),
        }
    }
}

impl CatalogModel {
    /// 照原文里用得上的格造，字、价格、思考强度照 `shared` 共用。价格、思考强度读不懂的（类型不对、数是负的）没有：
    /// 这个模型跳过。
    fn of(raw: RawModel<'_>, shared: &mut Shared) -> Option<CatalogModel> {
        let limit = raw.limit.unwrap_or(Limit {
            context: None,
            input: None,
            output: None,
        });
        let window = match (limit.context, limit.input) {
            (Some(context), Some(input)) => Some(context.min(input)),
            (context, input) => context.or(input),
        };
        let inputs = raw
            .modalities
            .and_then(|modalities| modalities.input)
            .map(|inputs| super::Inputs::of(inputs.iter().map(|input| &**input)));
        let price = match raw.cost {
            Some(cost) => Some(shared.price(cost)?),
            None => None,
        };
        let reasoning = match raw.reasoning_options {
            Some(options) => shared.reasoning(options)?,
            None => None,
        };
        let provider = raw.provider.unwrap_or(ModelProvider {
            npm: None,
            api: None,
        });
        let texts = &mut shared.texts;
        let mut text = |value: Option<Cow<'_, str>>| value.map(|value| texts.get(&value));
        Some(CatalogModel {
            name: text(raw.name),
            family: text(raw.family),
            tools: raw.tool_call,
            inputs,
            window: window.filter(|window| *window > 0),
            max_output: limit.output.filter(|output| *output > 0),
            price,
            reasoning,
            temperature: raw.temperature,
            status: text(raw.status),
            release_date: text(raw.release_date),
            npm: text(provider.npm),
            api: text(provider.api),
            interleaved: text(
                raw.interleaved
                    .as_ref()
                    .and_then(|interleaved| interleaved.get("field")?.as_str())
                    .map(Cow::Borrowed),
            ),
        })
    }
}

/// 读一份目录时共用的：同样的字（施工 V-2 下），原文写得一样的价格、思考强度（施工 V-5 中），都只存一份。一家的原文读完
/// 就放掉，所以认价格、思考强度的原文另存一份（两千来种写法，几十 KB）。
#[derive(Default)]
struct Shared {
    texts: Texts,
    prices: BTreeMap<String, Arc<Price>>,
    reasonings: BTreeMap<String, Option<Arc<Reasoning>>>,
}

impl Shared {
    /// 原文是 `cost` 的价格；读不懂的没有。
    fn price(&mut self, cost: &RawValue) -> Option<Arc<Price>> {
        if let Some(seen) = self.prices.get(cost.get()) {
            return Some(Arc::clone(seen));
        }
        let price = Arc::new(
            serde_json::from_str::<price::RawCost>(cost.get())
                .ok()?
                .price(),
        );
        self.prices
            .insert(cost.get().to_string(), Arc::clone(&price));
        Some(price)
    }

    /// 原文是 `options` 的思考强度：外面一层是读没读懂，里面一层是有没有。
    fn reasoning(&mut self, options: &RawValue) -> Option<Option<Arc<Reasoning>>> {
        if let Some(seen) = self.reasonings.get(options.get()) {
            return Some(seen.clone());
        }
        let parsed = serde_json::from_str::<Option<Vec<ReasoningOption>>>(options.get()).ok()?;
        let reasoning = parsed.and_then(reasoning).map(Arc::new);
        self.reasonings
            .insert(options.get().to_string(), reasoning.clone());
        Some(reasoning)
    }
}

/// 读一份目录时同样的字只存一份（施工 V-2 下）。
#[derive(Default)]
pub(super) struct Texts(BTreeSet<Text>);

impl Texts {
    /// `text` 的那一份：见过的交回原来那一份，没见过的存下来。
    pub(super) fn get(&mut self, text: &str) -> Text {
        if let Some(seen) = self.0.get(text) {
            return Arc::clone(seen);
        }
        let fresh: Text = Arc::from(text);
        self.0.insert(Arc::clone(&fresh));
        fresh
    }
}

/// 思考强度：第一个不空的 `effort` 的几档（规整过），有没有 `toggle`；两样都没有的（只有 `budget_tokens` 的也是）没有
/// （施工 8-18）。
fn reasoning(options: Vec<ReasoningOption>) -> Option<Reasoning> {
    let levels = options
        .iter()
        .filter(|option| option.kind == "effort")
        .map(|option| option.values.iter().flatten().cloned().collect::<Vec<_>>())
        .find(|values| !values.is_empty())
        .map(|values| crate::effort::levels(&values))
        .unwrap_or_default();
    let toggle = options.iter().any(|option| option.kind == "toggle");
    (toggle || !levels.is_empty()).then_some(Reasoning { levels, toggle })
}

#[cfg(test)]
mod tests;
