//! 找要升到的那一个发布（`internal/blueprint/cli/upgrade.md`「怎么走」第 3、4、6 条；施工 UP-6 从 `flow.rs` 挪出来，安装脚本的
//! 压缩包、系统包、`--check` 共用）：读发行版订阅，从新到旧找第一个比现在新、带了 `SHA256SUMS` 的；要动手的再下签名、照编进来的
//! 发版公钥验、查清单的写法。

use super::feed;
use super::flow::World;
use super::net::NetError;
use super::plan::{self, Release};
use super::{Said, Upgrade};

/// 发版的仓库（设计 59 第三节第 3 条：发版当天旧仓库转进来，叫这个名字）。
pub(crate) const REPOSITORY: &str = "miyu-agent/miyu";

/// 订阅、清单、签名最多多大。
const LIST_LIMIT: usize = 8 << 20;
pub(crate) const SUMS_LIMIT: usize = 1 << 20;

/// 发行版订阅的地址（施工 UP-4）：普通网页，不算 GitHub API 的匿名额度；草稿不在里面，预发布在（[`plan::candidates`] 挑）。
fn feed_url() -> String {
    format!("https://github.com/{REPOSITORY}/releases.atom")
}

/// 一个标签的一个文件的下载地址：按标签拼。
pub(crate) fn download_url(tag: &str, name: &str) -> String {
    format!("https://github.com/{REPOSITORY}/releases/download/{tag}/{name}")
}

/// 没标记的给人的下载地址。
pub(crate) fn download_page() -> String {
    format!("https://github.com/{REPOSITORY}/releases/latest")
}

/// 核对过的发布：版本、标签，和它的校验和清单（签名验过、写法查过）。
pub(crate) struct Verified {
    /// 要升到的那一个。
    pub(crate) release: Release,
    /// 它的 `SHA256SUMS`。
    pub(crate) sums: String,
}

/// 只看不升（`--check`）：读订阅，交回比现在新、带了文件的那一个；没有的是 `None`。不验签名、不看公钥和系统：只是看。
///
/// # Errors
///
/// 订阅没拿到、不是 Atom 订阅；一个能算的发布都没有（同 [`verified`]）。
pub(crate) fn newest(args: &Upgrade, world: &World<'_>) -> Result<Option<Release>, Said> {
    let candidates = listed(args, world)?;
    Ok(usable(world, &candidates)?.map(|(release, _)| release))
}

/// 要动手的：公钥、系统先查（不上网），再读订阅找 [`newest`] 的那一个，下签名、验、查清单。已经是最新的交回 `Ok(None)`。
///
/// # Errors
///
/// 没有公钥、没有这种系统的发行包、网络、订阅、签名、清单哪一样不对，交回要说的那一句。
pub(crate) fn verified(args: &Upgrade, world: &World<'_>) -> Result<Option<Verified>, Said> {
    if world.keys.is_empty() {
        return Err(Said::NoKeys);
    }
    if world.target.is_none() {
        return Err(Said::UnknownSystem(download_page()));
    }
    let candidates = listed(args, world)?;
    let Some((release, sums)) = usable(world, &candidates)? else {
        return Ok(None);
    };
    let signature = fetch(world, &release.tag, "SHA256SUMS.sig", SUMS_LIMIT)?;
    if let Err(error) = miyu_source::sign::verify(&sums, &signature, &world.keys) {
        return Err(Said::BadSignature(error.to_string()));
    }
    let Ok(sums) = String::from_utf8(sums) else {
        return Err(Said::BadSums("not UTF-8".to_string()));
    };
    if let Err(why) = miyu_source::sums::check(&sums) {
        return Err(Said::BadSums(why));
    }
    Ok(Some(Verified { release, sums }))
}

/// 读订阅，交回能算的标签，新的在前。一个都没有的：不带 `--prerelease`、订阅里有预发布的说「还没有正式版」（施工 RL-4补2），
/// 别的说「未找到可用的发行版」。
fn listed(args: &Upgrade, world: &World<'_>) -> Result<Vec<Release>, Said> {
    let feed = world
        .net
        .get(&feed_url(), LIST_LIMIT, true)
        .map_err(Said::Net)?;
    let Some(tags) = feed::tags(&feed) else {
        return Err(Said::BadFeed(feed_url()));
    };
    let candidates = plan::candidates(&tags, args.prerelease);
    if candidates.is_empty() {
        return Err(match !args.prerelease && plan::has_pre(&tags) {
            true => Said::OnlyPre,
            false => Said::NoRelease,
        });
    }
    Ok(candidates)
}

/// 从新到旧找第一个比现在新、带了文件的发布，连同它的校验和清单（施工 UP-4）：`SHA256SUMS` 回 404 的（作废的、没传包的）跳过、
/// 接着往旧的找；碰到不比现在新的就停，交回没有（只升不降）。别的没拿到的停下说。
fn usable(world: &World<'_>, candidates: &[Release]) -> Result<Option<(Release, Vec<u8>)>, Said> {
    for release in candidates {
        if release.version <= world.current {
            return Ok(None);
        }
        let url = download_url(&release.tag, "SHA256SUMS");
        match world.net.get(&url, SUMS_LIMIT, false) {
            Ok(sums) => return Ok(Some((release.clone(), sums))),
            Err(NetError::Status(404)) => {}
            Err(error) => return Err(Said::Net(error)),
        }
    }
    Ok(None)
}

/// 下载这个标签的一个文件：404 的是发布里少了它。
///
/// # Errors
///
/// 少了它、没拿到。
pub(crate) fn fetch(
    world: &World<'_>,
    tag: &str,
    name: &str,
    limit: usize,
) -> Result<Vec<u8>, Said> {
    match world.net.get(&download_url(tag, name), limit, false) {
        Ok(bytes) => Ok(bytes),
        Err(NetError::Status(404)) => Err(Said::MissingAsset(name.to_string())),
        Err(error) => Err(Said::Net(error)),
    }
}

/// 下载一个文件，SHA-256 要和清单 `sums` 里它那一行一样：清单里没有它的是发布里少了它，对不上的不用。
///
/// # Errors
///
/// 清单里没有、没拿到、对不上。
pub(crate) fn fetch_checked(
    world: &World<'_>,
    verified: &Verified,
    name: &str,
    limit: usize,
) -> Result<Vec<u8>, Said> {
    let Some(hash) = plan::hash_of(&verified.sums, name) else {
        return Err(Said::MissingAsset(format!("SHA256SUMS: {name}")));
    };
    let bytes = fetch(world, &verified.release.tag, name, limit)?;
    match sha256(&bytes) == hash {
        true => Ok(bytes),
        false => Err(Said::HashMismatch(name.to_string())),
    }
}

/// SHA-256，小写十六进制。
fn sha256(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
