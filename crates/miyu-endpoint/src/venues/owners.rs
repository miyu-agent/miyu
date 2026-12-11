//! 清单声明的主人（施工 VL-1，`internal/blueprint/venues.md`「清单声明的主人」）：平台桥的包在清单 `[connection] owner` 写一个
//! 自己平台上的平台身份（语音助手写 `voice:owner`），它在那个平台的场所里不用写进主人对应表就是主人。核心不认识哪个包、哪个
//! 平台，只照装着的包的清单读；以前写死在核心里的 `voice` 那一条（施工 VA-1）由它代替。

use miyu_kernel::id::ExternalId;

use super::sessions::platform_of;
use crate::Core;

/// 平台身份 `id` 是不是装着的哪个包清单 `[connection] owner` 声明的。照全部装着的（关了的也算，同
/// [`super::platforms_of_package`]）；读清单时已经查过它在那个包自己的平台上。
pub(crate) fn declared(core: &Core, id: &ExternalId) -> bool {
    core.system_packages().iter().any(|found| {
        found
            .read
            .as_ref()
            .ok()
            .and_then(|manifest| manifest.connection.as_ref())
            .and_then(|connection| connection.owner.as_deref())
            == Some(id.as_str())
    })
}

/// 声明的主人 `id` 在场所 `venue` 里算不算主人：只在它那个平台的场所里算，别的平台的桥报这个号照外人。
pub(crate) fn owner_here(id: &ExternalId, venue: &str) -> bool {
    platform_of(venue).is_some_and(|platform| platform_of(id.as_str()) == Some(platform))
}
