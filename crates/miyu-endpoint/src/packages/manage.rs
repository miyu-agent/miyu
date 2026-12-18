//! 装、卸（施工 F-5 上，设计 `30-插件框架.md` 第九节，`internal/blueprint/packages.md`「装卸」）：`package.install`、
//! `package.remove` 改你装的那一层（照请求分在 `asked.rs`，施工 U23 下上；磁盘上
//! 怎么做在 `miyu_store::packages::install`），做完照两层重读、当场换掉核心手里的清单（[`Core::reload_packages`]）：
//! `package.list`、预设的功能、开着的会话下一个回合都照新的。一次只做一件。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use miyu_config::package;
use miyu_store::packages::conflicts::conflicts;
use miyu_store::packages::install::{self, Placed};
use miyu_store::packages::{Found, Issue, local};

use super::approve::{self, Arrival};
use super::folder::source;
use super::progress::{self, At, Stage};
pub(crate) use super::remove::{removable, remove_package, setting_keys};
use super::{TARGET, compiled, listed, load, packages, sentence, settle};
use crate::Core;
use crate::config::methods::words;
use crate::extensions::processes_of;
use crate::hello::Peer;
use crate::refusal::Refusal;
use crate::reverse::Peer as Reverse;

impl Core {
    /// 照两层重读软件包清单，标没编进来的内置包、认配置项撞没撞，当场换掉核心手里的那一份（施工 F-5 上）。整份配置清单照
    /// 端口拼、配置服务换上（施工 F-5 补）；没设端口的（测试里造的核心）照手里的清单认撞没撞，配置清单不换。
    pub(crate) fn reload_packages(&self) {
        // 列表里变了的推出去（施工 F-8 三补）：前后各照英文算一份比。
        let before = super::changes::snapshot(self);
        let mut found = load(&self.resources, &self.root, self.distro.clone());
        if let Some(built_in) = &self.built_in {
            compiled(&mut found, built_in);
        }
        // 已卸的包留下的设置项的前缀（施工 PK-5补）：照新的清单算，跟配置清单一起换。
        let left = super::settings_left::left(&packages(self), &self.root, &found);
        let items = match &self.builtins {
            Some(builtins) => builtins.settings(&mut found),
            None => {
                let items = self.config().items().to_vec();
                let _ = settle(&mut found, &items);
                items
            }
        };
        self.rebuild_builtins(&found);
        *self
            .packages
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = std::sync::Arc::new(found);
        // 去掉关了的那一份照新的重造（施工 U23 上下）：用到时再造。
        self.visible_packages.forget();
        // 脚本照新的清单重找、重登记（施工 X-12 中）。
        self.follow_scripts();
        crate::config::refit::refit(self, items, left);
        // 包带的供应商照新的清单换（施工 PV-4）。
        self.follow_providers();
        super::changes::announce(self, &before, &super::changes::snapshot(self));
        // 给别的包带的内容照新的清单查一遍（施工 X-22）。
        self.content_rereads.bump();
    }

    /// 装卸时照清单从 `before` 换到 `now`（施工 F-5 下、补、再补）：人格记忆装没装照 `now` 设（`Memory::set_installed`，施工
    /// R-10：开着的会话照它交不交摘要、抽不抽），扩展进程跟着停下、拉起（[`Core::follow_packages`]），本机的向量模型照 `now`
    /// 换（`Vectors::replace_local`，一样的不动，旧的小程序退完才返回）。卸包、升级在动文件以前照去掉它的清单换一遍：Windows
    /// 上开着的文件删不掉、挪不走。
    pub(super) async fn switch_packages(self: &Arc<Self>, before: &[&Found], now: &[&Found]) {
        let memory = now
            .iter()
            .any(|one| super::is_installed(std::slice::from_ref(*one), crate::memory::PACKAGE));
        self.memory.set_installed(memory);
        self.follow_packages(&processes_of(before), &processes_of(now))
            .await;
        self.follow_bundles(before, now).await;
        // 关着的包带的知识库、向量模型不算（施工 UX-1 补）。
        let off = self.packages_off();
        let on: Vec<&Found> = now
            .iter()
            .copied()
            .filter(|one| !off.contains(&one.id))
            .collect();
        crate::knowledge::follow(&self.knowledge, &on);
        if let (Some(builtins), Some(vectors)) = (&self.builtins, self.memory.vectors()) {
            vectors.replace_local(builtins.embed(&on)).await;
        }
    }

    /// 照清单 `found` 换内置包的工具（施工 F-5 中）：新装上的换进去，卸掉的拿掉、记下随包卸掉了（用过它的会话调到时报「已
    /// 卸载」）。没设端口、不知道编进来了哪些的不动。换不成的记一行、照旧。
    fn rebuild_builtins(&self, found: &[Found]) {
        let (Some(builtins), Some(built_in)) = (&self.builtins, &self.built_in) else {
            return;
        };
        let groups = match builtins.tools(found) {
            Ok(groups) => groups,
            Err(error) => {
                tracing::warn!(target: TARGET, error = error.as_str(), "builtin tools not rebuilt");
                return;
            }
        };
        let current = self.tools.current();
        let moving = built_in.iter().any(|package| {
            let has = current.packages().any(|owner| owner == *package);
            let wanted = groups.iter().any(|(id, _)| id == package);
            has != wanted
        });
        if !moving {
            return;
        }
        let changed = self.tools.replace(|catalog| {
            let mut next = catalog.clone();
            for package in built_in {
                let has = catalog.packages().any(|owner| owner == *package);
                let wanted = groups.iter().find(|(id, _)| id == package);
                next = match (wanted, has) {
                    (Some((_, tools)), false) => next.placing(package, tools.clone())?,
                    (None, true) => next.removing(package),
                    _ => next,
                };
            }
            Ok::<_, miyu_tool::CatalogError>(next)
        });
        if let Err(error) = changed {
            tracing::warn!(target: TARGET, error = %error, "builtin tools not rebuilt");
        }
    }
}

impl Core {
    /// 登记的查询 `method` 这时答不答（施工 F-5 中）：属于哪个软件包的，那个包这时装着才答；不属于哪个包的照答。
    pub(crate) fn serves(&self, method: &str) -> bool {
        self.queries
            .package_of(method)
            .is_none_or(|package| super::is_installed(&self.system_packages(), package))
    }
}

/// 从 `path` 这个包文件夹装（施工 F-8 上：一个文件夹就是一个包；写成文件夹里的 `package.toml` 也认）：读得成、不和出厂的撞（升成
/// 受管覆盖副本的那一步除外，施工 IR-7）、
/// 带的名字不和装着的别的包撞（施工 F-8 六补）、拷进去以后照两层重读还是好的，才算装上。编号是文件夹的名字。查清单、冲突之前
/// 推一次核对，拷进去之前推一次安装（施工 IN-3，推给 `caller`，只有一个包：第 1 个、一共 1 个）。
///
/// 包文件解开的另带那个文件 `file`（本地库记它）；`arrival` 是来路和批了什么（施工 PK-3 上）：装成以后、拉起扩展之前照
/// [`super::approve`] 重算它的批准。
pub(super) async fn from_path(
    core: &Arc<Core>,
    (peer, caller): (Peer, Option<&Reverse>),
    path: &Path,
    (file, arrival): (Option<&Path>, Arrival<'_>),
) -> Result<Value, Refusal> {
    if let Some(id) = super::folder::id_of(path) {
        progress::stage(caller, &id, Stage::Verify, At::ONLY);
    }
    let (folder, id, manifest) = source(core, peer, path, arrival.managed_overlay)?;
    clear_of_conflicts((core, peer), &id, manifest, folder.clone()).await?;
    progress::stage(caller, &id, Stage::Install, At::ONLY);
    let words = words(core, peer.language)?;
    let places = packages(core);
    let home = home(core)?;
    let source = folder.clone();
    let target = id.clone();
    // 升级的先停下原来的那一个再换文件（施工 F-5 补）：Windows 上开着的文件挪不走。换不成的照原来的清单换回来。
    let before = core.system_packages();
    // 来路变没变照装之前本地库记的那一份判断（施工 PK-3 上）：拷进去以后就盖掉了。出厂组件头一回升成受管覆盖副本的，本地库
    // 里还没有它，可它就是出厂那一份经官方源的新版（施工 IR-7）：来路没变，出厂时批过的照旧接着用、不再问一遍。
    let (local_root, looked) = (places.local_root(), id.clone());
    let kept = arrival.managed_overlay
        || approve::same_way(
            blocking(move || Ok(local::desc(&local_root, &looked)))
                .await?
                .as_ref(),
            arrival.came,
        );
    let all = refs(&before);
    let without = leaving(&all, &id);
    core.switch_packages(&all, &without).await;
    let data_root = core.root.path().to_path_buf();
    let placed = blocking(move || install::place(&home, &target, &source, &data_root)).await;
    let placed: Placed = match placed {
        Ok(placed) => placed,
        Err(refusal) => {
            core.switch_packages(&without, &all).await;
            return Err(refusal);
        }
    };
    core.reload_packages();
    let now = core.system_packages();
    let mine = now.iter().find(|one| one.id == id);
    if let Some(Found {
        read: Err(Issue::Wrong(problem)),
        ..
    }) = mine
    {
        let refusal = invalid(&words, problem);
        if let Err(error) = placed.undo() {
            tracing::warn!(target: TARGET, package = id.as_str(), error = %error, "package install not undone");
        }
        core.reload_packages();
        let back = core.system_packages();
        core.switch_packages(&without, &refs(&back)).await;
        return Err(refusal);
    }
    placed.keep();
    // 它以前卸掉时留下的改动接着叠在它上面，那几笔划掉（施工 P-11 下）；留下的设置项的记号删掉（施工 PK-5补）：装着的照新清单
    // 认，前缀变了的以新清单为准。
    let back = super::left::back(core, &id);
    let (root, unmarked) = (core.root.clone(), id.clone());
    if blocking(move || {
        back();
        miyu_store::packages::settings_left::unmark(&root, &unmarked)
    })
    .await
    .is_err()
    {
        tracing::warn!(target: TARGET, package = id.as_str(), "package leftovers not cleared");
    }
    // 本地库记下这一份（施工 F-8 中上）：记不成的记一行，装成了照算。
    let version = mine
        .and_then(|one| one.read.as_ref().ok())
        .and_then(|manifest| manifest.version.clone());
    let (record_places, record_id, from) = (
        places.clone(),
        id.clone(),
        file.unwrap_or(&folder).display().to_string(),
    );
    let came = arrival.came.cloned();
    let managed = arrival.managed_overlay;
    if let Err(refusal) = blocking(move || {
        super::local::record(
            &record_places,
            &record_id,
            version,
            (&from, came.as_ref()),
            managed,
        )
    })
    .await
    {
        tracing::warn!(target: TARGET, package = id.as_str(), reason = refusal.reason, "package not recorded");
    }
    // 受管覆盖副本要照本地库的那一笔才选得对（施工 IR-7，`miyu_store::packages::overlay`）：记下以后重读一遍，不完整的、不比
    // 出厂的新的当场退回出厂版，不等下一次重读。
    let now = match managed {
        true => {
            core.reload_packages();
            core.system_packages()
        }
        false => now,
    };
    let mine = now.iter().find(|one| one.id == id);
    // 批准在拉起之前写好（施工 PK-3 上）：`start = "always"` 的装上就批过了，下面照旧拉起。
    let approved = arrival.approve.and_then(|table| table.get(&id));
    let manifest = mine.and_then(|one| one.read.as_ref().ok());
    approve::record(
        core,
        (&id, manifest),
        kept,
        approved.map_or(&[][..], Vec::as_slice),
    )
    .await;
    core.switch_packages(&without, &refs(&now)).await;
    tracing::info!(target: TARGET, package = id.as_str(), "package installed");
    let mine = now
        .iter()
        .find(|one| one.id == id)
        .ok_or(Refusal::INTERNAL)?;
    let mut answer = listed(core, mine, (&places, &now), &words, peer.language, false);
    // 工具说明里不是各家都收的参数写法（施工 FX-10）：照装，回应里带上警告，命令行印出来。
    let dir = mine.files_dir();
    let found = blocking(move || Ok(miyu_tool::portable::scan(&dir)))
        .await
        .unwrap_or_default();
    let warned = super::portable::said(&words, found);
    if !warned.is_empty() {
        answer["warnings"] = json!(warned);
    }
    Ok(answer)
}

/// 把卸掉的出厂的包 `id` 装回来：删掉 `etc/removed/` 里记的那一笔。没卸过的照 [`not_removed`] 拒。
pub(super) async fn bring_back(core: &Arc<Core>, peer: Peer, id: &str) -> Result<Value, Refusal> {
    let places = packages(core);
    if !places.removed().iter().any(|removed| removed == id) {
        return Err(not_removed(core, id));
    }
    restored_clear_of_conflicts((core, peer), id).await?;
    let markers = places.removed_markers();
    let target = id.to_string();
    let before = core.system_packages();
    let back = super::left::back(core, id);
    blocking(move || {
        install::unmark_removed(&markers, &target)?;
        back();
        Ok(())
    })
    .await?;
    core.reload_packages();
    let now = core.system_packages();
    core.switch_packages(&refs(&before), &refs(&now)).await;
    tracing::info!(target: TARGET, package = id, "package restored");
    let words = words(core, peer.language)?;
    let now = core.system_packages();
    let back = now
        .iter()
        .find(|one| one.id == id)
        .ok_or(Refusal::UNKNOWN_PACKAGE)?;
    Ok(listed(
        core,
        back,
        (&places, &now),
        &words,
        peer.language,
        false,
    ))
}

/// 装回 `id`、它却没卸过时的拒绝（施工 PK-13）：核心手里有它的，它就装着，`already_installed` 说装着的那一份在哪一层；
/// 没有的（出厂、系统加装那一层的文件夹没了这类）照旧 `unknown_package`。
pub(super) fn not_removed(core: &Core, id: &str) -> Refusal {
    core.system_packages()
        .iter()
        .find(|one| one.id == id)
        .map_or(Refusal::UNKNOWN_PACKAGE, |one| {
            Refusal::already_installed(one.layer)
        })
}

/// 要装的包（编号 `id`、清单 `manifest`、文件夹 `dir`）和装着的别的包、核心内置的斜杠命令（施工 X-14 上补）重了名的
/// （施工 F-8 六补，`packages.md`「冲突」）：
/// `package_conflict`，什么都不动。依赖缺了的 `depends_missing`，引用依赖包的设置找不到的 `package_invalid`（`bad_setting_ref`，
/// 施工 PK-11）。读包文件夹在阻塞线程里。
pub(super) async fn clear_of_conflicts(
    (core, peer): (&Arc<Core>, Peer),
    id: &str,
    manifest: package::Manifest,
    dir: PathBuf,
) -> Result<(), Refusal> {
    super::may_manage::may_manage(peer.for_owner)?;
    let installed = core.system_packages();
    // 依赖的包没装的装不上（施工 F-11）：升级时它自己那一份不算。软件源做好以后再定要不要自动装。
    let others: Vec<&Found> = installed.iter().filter(|one| one.id != id).collect();
    let missing = super::depends::missing(&others, &manifest);
    if !missing.is_empty() {
        return Err(Refusal::depends_missing(&missing));
    }
    // 引用依赖包的设置要找得到（施工 PK-11）：照装着的依赖查，找不到的 `bad_setting_ref`。
    if let Some(problem) = super::setting_refs::wrong(&others, &manifest) {
        return Err(invalid(&words(core, peer.language)?, &problem));
    }
    let reserved = core
        .commands
        .reserved(|package| super::is_installed(&installed, package));
    // 人格、预设还和出厂、你那一层有的比（施工 P-11 下）。
    let layers = super::left::layers(core, id);
    let id = id.to_string();
    let found = blocking(move || {
        Ok(conflicts(
            &id, &manifest, &dir, &installed, &reserved, &layers,
        ))
    })
    .await?;
    match found.is_empty() {
        true => Ok(()),
        false => Err(Refusal::package_conflict(&found)),
    }
}

/// 把卸掉的出厂的、系统加装的包 `id` 装回来之前也查（同 [`clear_of_conflicts`]）：卸掉以后家目录里装了同名的。查的是装回来
/// 的那一份（两层都有的取系统加装的，施工 SD-1补）。
pub(super) async fn restored_clear_of_conflicts(
    (core, peer): (&Arc<Core>, Peer),
    id: &str,
) -> Result<(), Refusal> {
    let removed = packages(core).read_removed();
    let Some((manifest, dir)) = removed
        .iter()
        .find(|one| one.id == id)
        .and_then(|one| Some((one.read.as_ref().ok()?.clone(), one.files_dir())))
    else {
        return Ok(());
    };
    clear_of_conflicts((core, peer), id, manifest, dir).await
}

/// 你装的那一层（`home`）的目录。
pub(super) fn home(core: &Core) -> Result<PathBuf, Refusal> {
    packages(core)
        .home_dir()
        .map(Path::to_path_buf)
        .ok_or(Refusal::INTERNAL)
}

/// 清单写错了、撞了：照连接的语言说一句。
pub(super) fn invalid(words: &miyu_store::human::Human, problem: &package::Problem) -> Refusal {
    let said = sentence(words, problem.code.as_str(), &problem.detail)
        .unwrap_or_else(|| problem.message.clone());
    Refusal::package_invalid(said, problem.line)
}

/// 在阻塞线程里动磁盘；动不了的记一行、算内部出错。
pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Result<T, Refusal> {
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok(done)) => Ok(done),
        Ok(Err(error)) => {
            tracing::warn!(target: TARGET, error = %error, "package files not changed");
            Err(Refusal::INTERNAL)
        }
        Err(_) => Err(Refusal::INTERNAL),
    }
}

/// 清单里的每一份。
pub(super) fn refs(found: &[Found]) -> Vec<&Found> {
    found.iter().collect()
}

/// 去掉编号是 `id` 的那一份。
pub(super) fn leaving<'a>(all: &[&'a Found], id: &str) -> Vec<&'a Found> {
    all.iter().copied().filter(|one| one.id != id).collect()
}
