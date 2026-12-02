//! 造会话时定下的几样（施工 8-32、P-9，从 `sessions.rs` 抽出来）：谁开的、在哪开的，带不带「关于你」。

use miyu_kernel::id::VenueId;
use miyu_policy::Profile;
use miyu_policy::memory::MemoryScope;

use miyu_session::settings::ProfileSettings;

/// 造会话时要记下的几样：有没有人能确认，是不是一次性的，用哪个模型。
#[derive(Debug, Clone)]
pub(crate) struct Opening {
    /// 有没有人能确认：头握手时报的。
    pub(crate) attended: bool,
    /// 一次性的：`miyu ask` 开的（施工 3-9 下）。
    pub(crate) oneshot: bool,
    /// 用哪个模型（施工 8-8）：`session.create` 的 `model` 照这时的配置解析好的引用，模型或 `@池`；没写的是空的，照这时的
    /// `models.chat`。
    pub(crate) model: Option<String>,
    /// 场所（施工 O-3）：通讯平台的场所会话写它，本机的是空的（`local`）。
    pub(crate) venue: Option<VenueId>,
    /// 记忆的范围（施工 R-3 下）：`session.create` 的 `memory`；没写的照人格的 `persona.toml`，那也没写的跟着人格。
    pub(crate) memory: Option<MemoryScope>,
    /// 用哪个预设（施工 P-2 上）：`session.create`、`venue.session` 的 `preset`；没写的照这时的 `preset.default`，空的是明着
    /// 无工具（施工 P-16 下，[`crate::presets::opening`]）。
    pub(crate) preset: Option<String>,
    /// 群会话（施工 O-13 中）：`venue.session` 的 `kind` 是 `group` 的有，带群聊近况最多几条（施工 O-13 再补）。
    pub(crate) group: Option<miyu_session::GroupSettings>,
    /// 场所会话要不要「关于你」（施工 P-9）：`venue.session` 的 `profile`。本机的不看它，一律要。
    pub(crate) profile: bool,
    /// 场所显示得了图片吗（施工 X-25）：`session.create`、`venue.session` 的 `images`，不写的是显示得了。
    pub(crate) images: bool,
    /// 自动起标题吗（施工 O-43）：`session.create`、`venue.session` 的 `titles`，不写的起。
    pub(crate) titles: bool,
    /// 从哪开的（施工 8-33 四补）：`session.terminal` 开的是 `terminal`，别的没有。
    pub(crate) origin: Option<String>,
    /// 关起来（施工 SU-4 中）：`venue.session` 开的群、陌生人的私聊；记进 `session.created`。别的不关。
    pub(crate) confined: bool,
    /// 这个场所一段语音至多多长，毫秒（施工 SD-1）：`venue.session` 的 `voice_max_ms`，记进 `session.created`。别的没有。
    pub(crate) voice_max_ms: Option<u64>,
    /// 关掉沙盒（施工 SEC-10）：`venue.session` 的 `sandbox` 写了 `false` 的关起来的会话；记进 `session.created`。别的是假的。
    pub(crate) unsandboxed: bool,
}

impl Opening {
    /// 造会话的参数的指纹（施工 YC-7）：人格加这几样，照 `Debug` 写法算的哈希；`cwd`、`dirs` 不在里面（重发的照这一次报的
    /// 算，`protocol.md`「`session.create`」第 4 条）。只在这个进程里比，不落盘。
    pub(super) fn digest(&self, persona: Option<Option<&str>>) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        format!("{persona:?}{self:?}").hash(&mut hasher);
        hasher.finish()
    }
}

/// 「关于你」（施工 P-9）：没关起来的会话（`for_owner`，施工 SU-4 中）、又是本机开的或者桥说要的（`asked`，
/// `venue.session` 的 `profile`）才带；别的一律空的（子代理、群聊、陌生人的私聊都不带）。
pub(super) fn profile_for(
    settings: ProfileSettings,
    venue: Option<&VenueId>,
    asked: bool,
    for_owner: bool,
) -> Profile {
    match for_owner && (venue.is_none() || asked) {
        true => Profile {
            name: settings.name.unwrap_or_default(),
            about: settings.about.unwrap_or_default(),
            preferred_reply_language: settings.preferred_reply_language.unwrap_or_default(),
        },
        false => Profile::default(),
    }
}
