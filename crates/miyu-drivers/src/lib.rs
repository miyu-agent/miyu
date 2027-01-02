//! 模型驱动的编码与解码（`internal/designs/05-内核接口.md` 第七节「驱动的规格」）：第 2 层的纯逻辑。
//!
//! 驱动是纯粹的翻译器：统一的请求编码成各家接口的请求字节，各家的响应解码成统一的增量，出错
//! 分成几类。真正发请求的是执行器。现在有的：
//!
//! - [`Driver`]：驱动的接口，执行器照着它调：家族、路径、要哪些 blob、编码、解码器、分类、认证头、列模型（[`Listed`]）；
//! - [`openai_chat`]：OpenAI 兼容的对话接口（DeepSeek、智谱、OpenRouter、本机的 Ollama 这些）；
//! - [`anthropic`]：Anthropic 的消息接口（官方、opencode Zen 上的 Claude，施工 8-12）；
//! - [`openai_responses`]：OpenAI 的 Responses 接口（官方、opencode Zen 上的 GPT，施工 8-13）；
//! - [`sse`]：SSE 分帧；[`classify`]：出错分类；[`base64`]：图片、文件写成 data URL 要用的编码；
//! - [`Fragments`]：编好的请求体是一串片段，图片、PDF 那几段只记 blob，发的时候才读出来编成 base64（施工 V-38）；
//! - [`Memo`]：一个会话留着编好的历史，下一次请求前面没变的那一大段不再重新转成 JSON（施工 V-42）；
//! - [`DeepSeekImages`]：一张图在 DeepSeek 上算多少 token（施工 6-3 上）；
//! - [`text_file`]：人附的文本文件照字放进消息，什么算文本、最多给多少（施工 3-9 三补）；
//! - [`replace_missing`]：blob 没了的图片、文件换成一句话，执行器编码前调（施工 BL-1）。
//!
//! 一次调用要定的（[`Call`]）不在统一的请求里：同一份投影可以交给不同的端点。照字放进消息的文件，字节由执行器先从
//! blob 取出来交进来；照原样发的图片、PDF 只要大小（[`BlobBytes`]），驱动不碰文件；给模型看的几句占位也由执行器
//! 从资源目录读好交进来（[`DriverTexts`]）。

pub mod anthropic;
pub mod base64;
pub mod classify;
mod driver;
mod fragments;
mod image_tokens;
mod media;
mod memo;
mod missing;
pub mod openai_chat;
pub mod openai_responses;
pub mod sse;
mod tail;
pub mod text_file;
mod texts;

pub use driver::{Anthropic, Decode, Driver, OpenAiChat, OpenAiResponses};
pub use fragments::{Fragment, Fragments};
pub use image_tokens::{DeepSeekImages, deepseek_image_tokens};
pub use memo::Memo;
pub use missing::{referenced, replace_missing};
pub use texts::{
    AttachedPathSources, BlobMissingSources, DriverTextSources, DriverTexts, HOSTED_TEXT_BYTES,
    HostedToolSources, ImageDescriptionSources, ImageNameSources, OpenPathSources, PathOnlySources,
    TextFileSources,
};

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;

use miyu_kernel::accumulate::Delta;
use miyu_kernel::event::{CallError, Usage};
use miyu_kernel::id::{ContentHash, ModelName};

/// 快照中能按需检索的工具，只有显式支持原生检索的会话请求才携带（设计 25 W13）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovery {
    /// 用来取代兼容入口的查询声明。
    pub entry: miyu_kernel::request::ToolSpec,
    /// 当前可见的候选，按名字排列。
    pub tools: Vec<miyu_kernel::request::ToolSpec>,
}

/// 一次调用要定的：发给哪个模型、输出的上限、模型能收哪些输入、思考强度、温度（施工 8-22）、供应商那边的工具声明（施工 DSR-3）。
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    /// 模型名，照供应商那边的叫法。
    pub model: ModelName,
    /// 最多输出多少 token。没有的：openai-chat 不写，照供应商的默认；anthropic 一定要写，写它的兜底（施工 8-12，
    /// [`anthropic::FALLBACK_MAX_TOKENS`]），路由先照模型资料替它填。
    pub max_output: Option<u32>,
    /// 模型能收哪些输入。
    pub inputs: Inputs,
    /// 这一次的思考强度（施工 8-18，`internal/blueprint/models.md`「驱动要守的约定」第 13 条）：规整过的名字，[`EFFORT_OFF`]、
    /// [`EFFORT_ON`]，或者目录里的档位名。没有的什么都不加，请求和以前一个字节不差。
    pub effort: Option<String>,
    /// 这一次的温度（施工 8-22，`internal/blueprint/models.md`「驱动要守的约定」第 14 条）：路由照模型资料交，已经查过这个模型
    /// 收、不超过驱动的上限。没有的什么都不加，请求和以前一个字节不差。
    pub temperature: Option<f64>,
    /// 这一次接在工具面末尾的供应商那边的工具声明（设计 72，施工 DSR-3）：只有名字，照先后写。路由照档案的 `search`
    /// 交（`miyu_models::provider_search`），例如 DeepSeek 官方 Responses 接口的 `deepseek_web_search`。
    /// 只有 openai-responses 写它：每个名字写成一项 `{"type":<名字>}`，接在函数工具后面；没有函数工具的也照样写 `tools`。
    /// openai-chat、anthropic 不认，有没有都编出同样的字节。空的什么都不加，请求和以前一个字节不差。
    pub hosted: Vec<String>,
    /// 这个模型会思考（施工 ME-2，`internal/blueprint/drivers/openai-responses.md`「思考强度」第 3 条）：路由照真发的那个模型的
    /// 资料交，有思考档位的是真的。只有 openai-responses 认它：没定强度时也要加密的思考（`include`），好原样回传；不发
    /// `reasoning`，发给不会思考的模型会报错。openai-chat、anthropic 不认，有没有都编出同样的字节。
    pub thinks: bool,
    /// 此次请求的原生工具检索目录。没有时沿用普通函数（施工 LL-4）。
    pub discovery: Option<std::sync::Arc<Discovery>>,
    /// 缓存键（施工 RCA-1、RCA-2）：只有 openai-responses 认它，写成请求体末尾的 `prompt_cache_key`。路由给会话的请求填会话标识，
    /// 一次性调用、`provider.test` 没有。openai-chat、anthropic 不认。
    pub prompt_cache_key: Option<String>,
}

/// 温度写成一个顶层字段 `,"temperature":<数>`（施工 8-22），接在思考强度那几样的前面。数照最短的十进制写（`0.7`、`1`）。
/// 没有的什么都不加。
pub(crate) fn write_temperature(body: &mut fragments::Builder, temperature: Option<f64>) {
    if let Some(temperature) = temperature {
        body.extend_from_slice(format!(",\"temperature\":{temperature}").as_bytes());
    }
}

/// 思考强度「关」的名字（施工 8-18）：目录里写 `none`、`disabled` 的读成它，有开关的模型多这一档。
pub const EFFORT_OFF: &str = "off";

/// 思考强度「开」的名字（施工 8-18）：只有开关、没有档位的模型才有这一档。
pub const EFFORT_ON: &str = "on";

/// 模型能收哪些输入：模型资料（`15-模型与供应商.md` 第三节）。查不到的都当不能收，这是驱动的
/// 保守默认。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Inputs {
    /// 能看图。
    pub images: bool,
    /// 能读 PDF。
    pub pdf: bool,
}

/// 供应商的模型列表里的一个（`models.md`「驱动要守的约定」第 3 条，施工 8-7）：模型名，和它报了的窗口。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// 模型名，照供应商那边的叫法。
    pub id: String,
    /// 报了的上下文窗口；没报的没有。
    pub window: Option<u64>,
}

/// 取 blob 字节的端口：执行器照驱动列出的清单先取出来，编码时交进来。
pub trait BlobBytes {
    /// 这个 blob 整份的字节；没有（或者执行器只取了大小），返回 `None`。照字放进消息的文件用它
    /// （[`Driver::blobs_whole`]）。
    fn bytes(&self, hash: &ContentHash) -> Option<&[u8]>;

    /// 这个 blob 有多少个字节；没有，返回 `None`。照原样发的图片、PDF 编码时只要它：base64 发的时候才读（施工 V-38，
    /// [`Fragment::Base64`]）。默认照 [`BlobBytes::bytes`] 量。
    fn size(&self, hash: &ContentHash) -> Option<u64> {
        self.bytes(hash)
            .map(|bytes| u64::try_from(bytes.len()).unwrap_or(u64::MAX))
    }
}

impl BlobBytes for BTreeMap<ContentHash, Vec<u8>> {
    fn bytes(&self, hash: &ContentHash) -> Option<&[u8]> {
        self.get(hash).map(Vec::as_slice)
    }
}

/// 编码好的请求。`B` 是请求体：整份的字节（默认，[`Driver::encode`]），或者片段清单（[`Driver::fragments`]，发请求走它，
/// 施工 V-38）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoded<B = Vec<u8>> {
    /// 请求体：发出去的就是它，它的 SHA-256 记进 `model.called`。
    pub body: B,
    /// 每条线上的消息在字节里的位置，照先后。openai-chat 的 system 和挪出来的那条 user 消息也各算一条；anthropic 的
    /// system 在顶层、不算，相邻同角色的合成一条（施工 8-12）；openai-responses 是 `input` 里的每一项，system 在
    /// `instructions`、不算（施工 8-13）。所以条数不一定和统一的请求一样。
    pub messages: Vec<Range<usize>>,
    /// 发到供应商地址后面的哪一截：平时是驱动的那一条，接着写的另有一条（施工 3-5 再补）。
    pub path: String,
}

/// 编码不成。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncodeError {
    /// 要用的 blob 执行器没交进来。
    MissingBlob(ContentHash),
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncodeError::MissingBlob(hash) => {
                write!(f, "编码要用 blob {hash}，执行器没交进来")
            }
        }
    }
}

impl std::error::Error for EncodeError {}

/// 说完了：收块的增量、用量、出错。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ending {
    /// 正常说完时，开着的块照编号一块块收全；出了错的不收。
    pub deltas: Vec<Delta>,
    /// 用量。供应商没报的，没有。
    pub usage: Option<Usage>,
    /// 出错的分类和原话；正常说完的，没有。流里报的错，供应商说要等多久在它里面（施工 4-9 再补三下，3-5 四补起放进出错）。
    pub error: Option<CallError>,
}
