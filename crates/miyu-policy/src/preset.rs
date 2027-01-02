//! 预设（施工 P-2 上，`internal/blueprint/presets.md`，`16-人格与预设.md` 第三节）：`[preset]` 的名字、说明、没列出来的功能开不开，
//! `[features]` 按功能开关（施工 F-3 上，设计 `30-插件框架.md` 第四节），以前的 `[software]` 按软件包开关照认，`[tools]` 关掉
//! 单件工具，`[limits]` 没人看着时的步数上限（施工 AE-1），`[lazy]`、`[lazy_tools]` 按组和按件选择按需加载（施工 LL-1、LL-3）。
//! 进来的是文件里的字，出去的是读好的样子，或者写明第几行错在哪（`read.rs`）。找哪几层、读盘由存储做。

use std::collections::{BTreeMap, BTreeSet};

use miyu_config::phrases::Label;
use miyu_kernel::id::ContentHash;
use serde::{Deserialize, Serialize};

use crate::features::Features;

mod read;
mod switches;

pub use read::{Code, Problem, read, read_shipped};
pub use switches::{By, switchable};

/// 工具名最多几个字符。
const TOOL_CHARS: usize = 64;

/// 人格记忆这个功能（施工 P-2 中，`10-自带软件.md` 第四节；施工 F-3 上起是功能的编号）：三件工具和回合开始的召回。和
/// `miyu_memory::PACKAGE` 是同一个编号：包没写功能，整个包算一个。
pub const MEMORY: &str = "memory";

/// 知识库这个功能（施工 K-1 补，`10-自带软件.md` 第四节）：她的两件工具和 system 里列出的库。和 `miyu_knowledge::PACKAGE` 是
/// 同一个编号：包没写功能，整个包算一个。资源目录里给她看的字也在 `software/knowledge/` 下。
pub const KNOWLEDGE: &str = "knowledge";

/// 人设遵循提醒这个功能（施工 P-2 中，原来叫角色扮演；施工 F-3 上起是功能的编号）：人格的提醒短语和风格锁。它没有工具。
pub const ROLEPLAY: &str = "roleplay";

/// 没列在 `[features]`、`[software]` 里的功能（包括以后新装的）开不开（Y7）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlisted {
    /// 开：功能全开那种。
    On,
    /// 关：开发那种，只开列出来的。
    Off,
}

impl Unlisted {
    /// 文件、协议里的写法。
    pub fn as_str(self) -> &'static str {
        match self {
            Unlisted::On => "on",
            Unlisted::Off => "off",
        }
    }
}

/// 一份预设文件读好的样子。每一格都可以没有：同名覆盖只写改了的。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PresetFile {
    /// 名字：一句字（施工 P-3 补），以前写成语言表的照样认。
    pub name: Option<Label>,
    /// 一句说明，写法同名字。
    pub summary: Option<Label>,
    /// 没列出来的功能开不开；几层都没写的照 [`Unlisted::On`]（[`PresetFile::unlisted`]）。
    pub unlisted: Option<Unlisted>,
    /// 功能的编号到开不开（施工 F-3 上）。
    pub features: BTreeMap<String, bool>,
    /// 以前的写法：软件包（或者和包同编号的功能）的编号到开不开。照认，[`PresetFile::opens_in`]。
    pub software: BTreeMap<String, bool>,
    /// 按需加载的开关（施工 LL-1，蓝图 `presets.md`）：MCP 服务用 `mcp-<服务名>`，其他提供者用包编号。
    pub lazy: BTreeMap<String, bool>,
    /// 按完整工具名单独选择按需加载（施工 LL-3，蓝图 `presets.md`）。逐件设置优先于组和自动选择。
    pub lazy_tools: BTreeMap<String, bool>,
    /// 自动选择工具和技能的按需加载方式（施工 LL-2），没写时继承。
    pub auto_lazy: Option<bool>,
    /// 单独决定是否检索大技能目录，没写时跟随自动选择。
    pub lazy_skills: Option<bool>,
    /// 关掉的单件工具（开着的包里的）。
    pub tools_off: BTreeSet<String>,
    /// 没人看着时一个回合最多请求几次模型（施工 AE-1，`[limits] unattended_steps`，正整数）：几层都没写的照出厂的
    /// [`crate::steps::UNATTENDED_STEPS`]。
    pub unattended_steps: Option<u32>,
    /// 图标（施工 P-5）：Lucide 的名字，只查过写法。界面上的事，不进 [`PresetFile::digest`]。
    pub icon: Option<String>,
    /// 定死了（施工 FP-1，2026-11-28 项目主人定：全部功能、无功能不许改）：出厂的那一份写了 `[preset] fixed = true`
    /// （[`read_shipped`]），别的层写不得。定死的预设不叠别的层，改、删都拒。不进 [`PresetFile::digest`]：以前造的快照照旧对得上。
    pub fixed: bool,
    /// 这个会话里扣下的包（施工 X-25）：场所显示不了图片，要图的包整包当没开。不是文件里写的：会话照场所算好放进来
    /// （[`Chosen::situated`]），不进 [`PresetFile::digest`]、不叠层。
    pub withheld: BTreeSet<String>,
    /// 这个会话里不过开关的包（施工 IM-4，接入通讯平台设计 06 第 4.6 节第 3 样）：接平台的包在自己平台的场所会话里整包开着，
    /// `[features]`、`[software]`、`[tools]`、全局开关、`unlisted` 都不管它；扣下的、关着的照旧不开。不是文件里写的：
    /// 会话照场所算好放进来（[`Chosen::situated`]），不进 [`PresetFile::digest`]、不叠层。
    pub own: BTreeSet<String>,
    /// 关着的包（施工 U23 末上；施工 UX-1 补起照包的开关 `extensions.json` 算，[`PresetFile::switching_off`]）：同扣下的包都不开；和扣下的
    /// 不一样的是它的功能算进没开的那几个，改了快照记的不一样，开着的会话下一个回合换上工具面。不是文件里写的，不进
    /// [`PresetFile::digest`]、不叠层。
    pub switched_off: BTreeSet<String>,
    /// 人设的全局开关（施工 X-27，`switches.rs`）：功能编号到开不开，只认技能、脚本、MCP 三类。不是文件里写的：核心照这一轮的
    /// 配置放进来（[`PresetFile::following`]），不进 [`PresetFile::digest`]、不叠层。
    pub global: BTreeMap<String, bool>,
    /// 包在哪几个组里（施工 BS-1 上中，设计 44 第三节第 2 条）：包的编号到组名，照出厂的清单。`[software]` 里写了组名（`basesystem =
    /// true`）的，组里的包没单独写就照组的（[`PresetFile::decided`]）。不是文件里写的：找预设时放进来
    /// （`miyu_store::presets::Presets::with_groups`），不进 [`PresetFile::digest`]、不叠层。
    pub groups: BTreeMap<String, Vec<String>>,
    /// 功能在哪个包里（施工 PN-2，设计 48 第三节第 2 条）：功能的编号到包的编号，照装着的清单。按功能查开没开时先找它的包
    /// （[`PresetFile::opens`]），不拿功能的编号当包的编号。不是文件里写的：找预设时放进来
    /// （`miyu_store::presets::Presets::with_homes`），不进 [`PresetFile::digest`]、不叠层。
    pub homes: BTreeMap<String, String>,
}

impl PresetFile {
    /// 叠在 `lower` 上面（同名覆盖，16 第四节）：逐格盖，名字、说明写了的整格换掉，`[features]`、`[software]`、`[lazy]`、`[lazy_tools]`
    /// 逐个键盖，关掉的工具叠在一起。
    #[must_use]
    pub fn over(self, mut lower: PresetFile) -> PresetFile {
        lower.name = self.name.or(lower.name);
        lower.summary = self.summary.or(lower.summary);
        lower.icon = self.icon.or(lower.icon);
        lower.fixed |= self.fixed;
        lower.unlisted = self.unlisted.or(lower.unlisted);
        lower.features.extend(self.features);
        lower.software.extend(self.software);
        lower.lazy.extend(self.lazy);
        lower.lazy_tools.extend(self.lazy_tools);
        lower.auto_lazy = self.auto_lazy.or(lower.auto_lazy);
        lower.lazy_skills = self.lazy_skills.or(lower.lazy_skills);
        lower.tools_off.extend(self.tools_off);
        lower.unattended_steps = self.unattended_steps.or(lower.unattended_steps);
        lower
    }

    /// 照场所放进扣下的、不过开关的包（[`Chosen::situated`]）。
    pub fn situate(&mut self, features: &Features, images: bool, venue: &str) {
        if !images {
            self.withheld = features.image_packages().clone();
        }
        self.own = features.connected_to(venue);
    }

    /// 在逐件设置没有指定时选择组。手动组独立于调用计数，自动候选跨包合算（设计 25 W12）。
    pub fn lazy_group(&self, group: String, frequent: bool) -> Option<crate::LazyGroup> {
        match self.lazy.get(&group) {
            Some(true) => Some(crate::LazyGroup::Group(group)),
            None if self.auto_lazy == Some(true) && !frequent => {
                Some(crate::LazyGroup::Automatic { group })
            }
            _ => None,
        }
    }

    /// 是否允许把大技能目录换成检索入口。
    pub fn search_skills(&self) -> bool {
        self.lazy_skills.or(self.auto_lazy).unwrap_or(false)
    }

    /// 没列出来的软件开不开：几层都没写的是开。功能全开是默认，`[tools]` 里只关一两件的写法也是建在「其余都开」上的。
    pub fn unlisted(&self) -> Unlisted {
        self.unlisted.unwrap_or(Unlisted::On)
    }

    /// 包 `package` 里的功能 `feature` 开不开（施工 F-3 上）：扣下的包都不开（施工 X-25）；别的照 [`PresetFile::decided`]：
    /// `[features]` 写了的照写的；没写的照以前的 `[software]`，先认功能的编号、再认包的编号；都没写的照人设的全局开关（施工
    /// X-27）；再没有的照 `unlisted`。
    pub fn opens_in(&self, feature: &str, package: &str) -> bool {
        if self.withheld.contains(package) || self.switched_off.contains(package) {
            return false;
        }
        self.own.contains(package) || self.decided(feature, package).0
    }

    /// 功能 `feature` 开不开（[`PresetFile::opens_in`]）：包照 [`PresetFile::homes`] 找（施工 PN-2：包改了编号，功能的编号
    /// 不变）；没装、找不到的照功能的编号算。
    pub fn opens(&self, feature: &str) -> bool {
        let package = self.homes.get(feature).map_or(feature, String::as_str);
        self.opens_in(feature, package)
    }

    /// 包 `package` 里归功能 `feature` 的工具 `tool` 留不留在工具面上：功能开着，这一件也没被 `[tools]` 关掉（走查 C1）。
    pub fn keeps(&self, feature: &str, package: &str, tool: &str) -> bool {
        self.opens_in(feature, package)
            && (self.own.contains(package) || !self.tools_off.contains(tool))
    }

    /// 同 [`PresetFile::keeps`]，只是别的平台的工具跨到这个场所来（施工 IM-7）：照预设判，不因为包也接这个场所的平台就不过
    /// 开关（[`PresetFile::situate`] 的 `own` 只管本平台的那几件）。
    pub fn keeps_elsewhere(&self, feature: &str, package: &str, tool: &str) -> bool {
        !self.withheld.contains(package)
            && !self.switched_off.contains(package)
            && self.decided(feature, package).0
            && !self.tools_off.contains(tool)
    }

    /// 叠好的文件的指纹（施工 P-2 下）：记进快照，回合开始时执行器照它认出预设的文件改了。名字、说明照以前的写法算
    /// （施工 P-3 补：没写的是空表、语言表照原样，一句字的是那句字），默认人格那一格照没写算（施工 P-4 上撤了）：以前造的
    /// 快照照旧对得上，开着的会话不白白换一次快照。
    ///
    /// # Panics
    ///
    /// 实际不会 panic：几格总写得成 JSON。
    pub fn digest(&self) -> ContentHash {
        let fields = (
            label_json(self.name.as_ref()),
            label_json(self.summary.as_ref()),
            None::<String>,
            self.unlisted.map(Unlisted::as_str),
            &self.software,
            &self.tools_off,
        );
        // 没写 `[features]` 的照以前的几格算（施工 F-3 上）、没写 `[limits]` 的不带它（施工 AE-1）：空的 `[lazy]` 也照旧算（施工 LL-1）。
        let bytes = match (
            self.lazy.is_empty(),
            self.features.is_empty(),
            self.unattended_steps,
        ) {
            (false, _, steps) => serde_json::to_vec(&(
                fields,
                &self.features,
                serde_json::json!({"limits": {"unattended_steps": steps}, "lazy": self.lazy}),
            )),
            (true, true, None) => serde_json::to_vec(&fields),
            (true, false, None) => serde_json::to_vec(&(fields, &self.features)),
            (true, _, Some(steps)) => serde_json::to_vec(&(
                fields,
                &self.features,
                serde_json::json!({"limits": {"unattended_steps": steps}}),
            )),
        };
        let mut bytes = bytes.expect("预设的几格写得成 JSON");
        // 新开关只在写过时追加，保留旧预设和 LL-1 的全部指纹。
        if self.auto_lazy.is_some() || self.lazy_skills.is_some() {
            bytes.extend([self.auto_lazy, self.lazy_skills].map(|v| match v {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            }));
        }
        // 和旧指纹输入分开。空表表示没有单件设置，沿用旧输入。
        if !self.lazy_tools.is_empty() {
            bytes.extend(serde_json::to_vec(&self.lazy_tools).expect("单件工具开关写得成 JSON"));
        }
        ContentHash::of(&bytes)
    }
}

/// 快照里记的预设（施工 P-2 中，`Snapshot::preset`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetPin {
    /// 预设的编号。
    pub id: String,
    /// 造会话时装了、这个预设没开的软件，照编号排。都开着的不写。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
    /// 叠好的文件的指纹（施工 P-2 下，[`PresetFile::digest`]）：回合开始时照它认出预设改了。P-2（中）造的没有：不换。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<ContentHash>,
    /// 环境那几块的功能里这时没装的（施工 ENV-1，[`crate::shown`]）：`env` 包整个关掉、卸掉的时候是全部。没装的不会记进 `off`，
    /// 不另记就分不出「没开」和「以前的快照里还没有这几个功能」。都装着的不写，以前的快照读成都装着。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub absent: Vec<String>,
}

impl PresetPin {
    /// 和 `other` 说的是同一回事（施工 F-3 上）：编号、指纹一样，没开的照现在装了的功能 `features` 读（以前记的包编号换成它的
    /// 功能，[`Features::read_legacy`]）也一样。升级以后预设没改的会话不为改了写法换一次快照、断一次缓存。
    pub fn means_the_same(&self, other: &PresetPin, features: &Features) -> bool {
        self.id == other.id
            && self.digest == other.digest
            && self.absent == other.absent
            && features.read_legacy(&self.off) == features.read_legacy(&other.off)
    }
}

/// 开会话时找好的预设（施工 P-2 中）：编号、叠好的文件，和这台机器上装了、这个预设没开的功能（照编号排；Y8 那一行照它写）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    /// 编号。
    pub id: String,
    /// 叠好的文件。
    pub file: PresetFile,
    /// 装了、没开的功能。
    pub off: Vec<String>,
    /// 文件的指纹（施工 P-2 下）：照找到的那一份算，[`Chosen::keeping_memory`] 改了记忆那一格也不变。
    pub digest: ContentHash,
    /// 环境那几块的功能里没装的（施工 ENV-1，[`PresetPin::absent`]）。
    pub absent: Vec<String>,
}

impl Chosen {
    /// 照装了的功能 `features` 算好没开的那几个。
    pub fn new(id: String, file: PresetFile, features: &Features) -> Chosen {
        let digest = file.digest();
        let off = off(&file, features);
        Chosen {
            id,
            file,
            off,
            digest,
            absent: crate::shown::absent(features),
        }
    }

    /// 换预设、改了预设文件时的记忆（施工 P-2 下，L3；施工 FX-8 改）：开会话时没开记忆的（`open` 是假）照旧不开，开了的照这个
    /// 预设开不开。没开的那几个照 `features` 重新算，指纹不变。原来开了记忆的会话换到没开记忆的预设也照开着，记忆、联想、名片
    /// 照样每轮注入（项目主人的群会话 2026-11-20 换到「无功能」以后撞见）。
    #[must_use]
    pub fn keeping_memory(mut self, open: bool, features: &Features) -> Chosen {
        let wanted = !self.off.iter().any(|feature| feature == MEMORY);
        self.file
            .features
            .insert(MEMORY.to_string(), open && wanted);
        self.off = off(&self.file, features);
        self
    }

    /// 照场所定（施工 X-25、IM-4）：场所 `venue` 显示不了图片的（`images` 是假），`features` 里要图的包整包扣下，当没开，也不算
    /// 进没开的那几个（「装了没开」那一行是说换个预设就有，这里换了也没有）；接这个场所平台的包整包开着、不过开关。指纹不变。
    #[must_use]
    pub fn situated(mut self, features: &Features, images: bool, venue: &str) -> Chosen {
        self.file.situate(features, images, venue);
        self.off = off(&self.file, features);
        self
    }

    /// 记进快照的那一份。
    pub fn pin(&self) -> PresetPin {
        PresetPin {
            id: self.id.clone(),
            off: self.off.clone(),
            digest: Some(self.digest.clone()),
            absent: self.absent.clone(),
        }
    }
}

/// 装了的功能 `features` 里 `file` 没开的，照编号排、不重复。
fn off(file: &PresetFile, features: &Features) -> Vec<String> {
    let off: BTreeSet<String> = features
        .iter()
        .filter(|feature| !file.withheld.contains(&feature.package))
        .filter(|feature| !file.opens_in(&feature.id, &feature.package))
        .map(|feature| feature.id.clone())
        .collect();
    off.into_iter().collect()
}

/// 名字、说明照以前的写法写成 JSON（[`PresetFile::digest`]）：没写的是空表，语言表照原样，一句字的是那句字。
fn label_json(label: Option<&Label>) -> serde_json::Value {
    match label {
        None => serde_json::json!({}),
        Some(Label::Each(phrases)) => serde_json::json!(phrases),
        Some(Label::One(text)) => serde_json::json!(text),
    }
}

#[cfg(test)]
mod tests;
