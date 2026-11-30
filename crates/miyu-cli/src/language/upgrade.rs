//! `miyu upgrade` 给人看的字（施工 RL-4）：照设计 47 第三节，结果行动词打头、不带句号，能照着做的另起一行写提示，没成的
//! 写成报错。路径、系统的原话里的控制字符换成 `�`：它们可能混着终端的控制序列。

use miyu_store::human::clean;

use super::Language;
use crate::diagnostic::{Level, Problem};
use crate::upgrade::{Channel, Checked, NetError, Said, Step};

impl Language {
    /// 走完了要说的几行。
    pub(crate) fn upgrade(&self, said: &Said) -> Vec<String> {
        let zh = *self == Language::Chinese;
        let shown = |path: &std::path::Path| clean(&path.display().to_string());
        let pick = |chinese: String, english: String| if zh { chinese } else { english };
        let problem = match said {
            Said::Upgraded { from, to, left } => {
                let mut lines = vec![
                    pick(format!("已升级 Miyu {from} → {to}"), format!("upgraded Miyu {from} → {to}")),
                    restart(zh, false),
                    pick(
                        "提示：运行 'miyu upgrade --rollback' 可以回到上一版".to_string(),
                        "hint: run 'miyu upgrade --rollback' to go back to the previous version".to_string(),
                    ),
                ];
                if let Some(left) = left {
                    lines.push(pick(
                        format!("提示：旧版目录 {} 仍在使用，下次运行 'miyu upgrade' 时删除", shown(left)),
                        format!("hint: the old version in {} is still in use and is removed by the next 'miyu upgrade'", shown(left)),
                    ));
                }
                return lines;
            }
            Said::RolledBack { from, to } => {
                return vec![
                    pick(format!("已回退 Miyu {from} → {to}"), format!("rolled Miyu back {from} → {to}")),
                    restart(zh, false),
                ];
            }
            Said::Installed { from, to, packages } => {
                // 装完不停核心、不停网页服务（2026-11-30 项目主人定 D-2）：说怎么重启。装了网页的连网页服务一起说。
                let web = packages.iter().any(|one| one == "miyu-webui" || one == "miyu-agent-desktop");
                return vec![
                    pick(
                        format!("已升级 Miyu {from} → {to}（{}）", packages.join("、")),
                        format!("upgraded Miyu {from} → {to} ({})", packages.join(", ")),
                    ),
                    restart(zh, web),
                ];
            }
            Said::Checked(checked) => return self.upgrade_checked(checked),
            // MSI 交给 Windows 安装程序（施工 UP-7）：它停掉旧的、装好以后自己打开托盘。
            Said::MsiStarted(to) => {
                return vec![pick(
                    format!("已开始安装 Miyu {to}：Windows 安装程序会停下正在运行的 Miyu，装好以后重新打开托盘"),
                    format!("started installing Miyu {to}: the Windows installer stops the running Miyu and opens the tray again when it is done"),
                )];
            }
            // 换掉了整个 `.app`（施工 UP-7）：不停核心、不停网页服务（D-2）。
            Said::AppReplaced { from, to, app } => {
                return vec![
                    pick(
                        format!("已升级 Miyu {from} → {to}（{}）", shown(app)),
                        format!("upgraded Miyu {from} → {to} ({})", shown(app)),
                    ),
                    restart(zh, true),
                ];
            }
            Said::UpToDate(version) => {
                return vec![pick(
                    format!("已是最新版本 {version}"),
                    format!("already up to date ({version})"),
                )];
            }
            Said::PackageManager(channel) => {
                let manager = match channel {
                    Channel::Aur => "AUR",
                    _ => "Homebrew",
                };
                let command = channel.command();
                return vec![
                    pick(
                        format!("当前的 Miyu 由 {manager} 安装，使用包管理器升级"),
                        format!("this Miyu was installed with {manager}; upgrade it with the package manager"),
                    ),
                    format!("  {command}"),
                ];
            }
            Said::Unmarked(page) => {
                return vec![
                    pick(
                        "当前的 Miyu 不是用安装脚本或包管理器安装的，不自动升级".to_string(),
                        "this Miyu was not installed by the install script or a package manager, so it does not upgrade itself".to_string(),
                    ),
                    pick(format!("提示：从 {page} 获取新版"), format!("hint: get the new version from {page}")),
                ];
            }
            Said::Cancelled => return vec![pick("已取消".to_string(), "cancelled".to_string())],
            Said::Unconfirmed => {
                pick_problem(zh, ("已取消：没有收到确认", "cancelled: no confirmation"))
                    .hint(pick("加 '--yes' 跳过确认".to_string(), "pass '--yes' to skip the question".to_string()))
            }
            Said::BadMarker(path, why) => Problem::new(pick(
                format!("无法读取安装标记 {}：{}", shown(path), clean(why)),
                format!("cannot read the install marker {}: {}", shown(path), clean(why)),
            )),
            Said::NoKeys => pick_problem(
                zh,
                (
                    "无法升级：这一版没有内置发版公钥，无法核对下载的新版",
                    "cannot upgrade: this build has no release key to verify the download",
                ),
            ),
            // 怎么办（施工 WN-1）：发行包只有这四种，别的系统拿源码自己编。
            Said::UnknownSystem(page) => pick_problem(
                zh,
                ("无法升级：没有这种系统的发行包", "cannot upgrade: no release is built for this system"),
            )
            .hint(pick(
                format!("发行包只有 Linux x86_64、aarch64，macOS Apple 芯片，Windows x86_64；其他系统到 {page} 下载源码自行编译"),
                format!("releases are built for Linux x86_64 and aarch64, macOS on Apple silicon and Windows x86_64; on other systems build from the source at {page}"),
            )),
            Said::Net(NetError::Offline(why)) => Problem::new(pick(
                format!("无法连接 GitHub：{}", clean(why)),
                format!("cannot reach GitHub: {}", clean(why)),
            ))
            .hint(pick("检查网络或代理后重试".to_string(), "check the network or proxy and try again".to_string())),
            Said::Net(NetError::Status(status)) => Problem::new(pick(
                format!("GitHub 返回 HTTP {status}"),
                format!("GitHub answered HTTP {status}"),
            )),
            Said::BadFeed(url) => Problem::new(pick(
                format!("无法读取发行版列表：{} 返回的不是 Atom 订阅", clean(url)),
                format!("cannot read the release list: {} did not return an Atom feed", clean(url)),
            ))
            .hint(pick("检查网络或代理后重试".to_string(), "check the network or proxy and try again".to_string())),
            Said::NoRelease => pick_problem(zh, ("未找到可用的发行版", "no release found")),
            Said::OnlyPre => pick_problem(zh, ("还没有正式版", "there is no stable release yet"))
                .hint(pick(
                    "加 '--prerelease' 可以升级到预发布版".to_string(),
                    "pass '--prerelease' to include pre-releases".to_string(),
                )),
            Said::MissingAsset(name) => Problem::new(pick(
                format!("发行版里缺少 {}", clean(name)),
                format!("the release is missing {}", clean(name)),
            )),
            Said::BadSignature(why) => Problem::new(pick(
                format!("签名核对失败，不升级：{}", clean(why)),
                format!("the signature does not verify, not upgrading: {}", clean(why)),
            )),
            Said::BadSums(why) => Problem::new(pick(
                format!("校验和清单格式不正确，不升级：{}", clean(why)),
                format!("the checksum list is malformed, not upgrading: {}", clean(why)),
            )),
            Said::HashMismatch(name) => Problem::new(pick(
                format!("{} 的 SHA-256 和清单不一致，不升级", clean(name)),
                format!("the SHA-256 of {} does not match the checksum list, not upgrading", clean(name)),
            )),
            Said::BadPackage(missing) => Problem::new(pick(
                format!("新版缺少 {}，不升级", clean(&missing.join(", "))),
                format!("the new version is missing {}, not upgrading", clean(&missing.join(", "))),
            )),
            Said::WrongVersion { expected, said } => Problem::new(pick(
                format!("新版报告的是「{}」，应为「{}」，不升级", clean(said), clean(expected)),
                format!("the new version reports \"{}\" instead of \"{}\", not upgrading", clean(said), clean(expected)),
            )),
            Said::NotWritable(dir) => Problem::new(pick(
                format!("无法升级：没有 {} 的写权限", shown(dir)),
                format!("cannot upgrade: no write permission for {}", shown(dir)),
            ))
            .hint(pick(
                "Miyu 不会提权；如果安装在系统目录里，请用安装时的方式升级".to_string(),
                "Miyu does not raise its privileges; upgrade a system-wide install the way it was installed".to_string(),
            )),
            Said::FlatLayout => pick_problem(
                zh,
                (
                    "无法升级：这是旧版安装脚本装的（程序不在 releases/ 下的版本目录里）",
                    "cannot upgrade: this was installed by an older install script (the program is not in a releases/ version folder)",
                ),
            )
            .hint(pick(
                "重新运行一次安装脚本，它会换成新的目录布局".to_string(),
                "run the install script again; it switches to the new folder layout".to_string(),
            )),
            Said::NoRollback => pick_problem(
                zh,
                (
                    "无法回退：只有用安装脚本安装的 Miyu 能用 '--rollback'",
                    "cannot roll back: only a Miyu installed by the install script can use '--rollback'",
                ),
            ),
            Said::NoPrevious(version) => Problem::new(pick(
                format!("无法回退：没有比当前版本 {version} 更早的版本"),
                format!("cannot roll back: there is no version older than {version}"),
            )),
            Said::NoPackages => pick_problem(
                zh,
                (
                    "无法升级：安装标记写的是系统软件包，但没有找到已安装的 Miyu 软件包",
                    "cannot upgrade: the install marker says system packages, but no Miyu package is installed",
                ),
            ),
            Said::NeedsRoot(command) => pick_problem(
                zh,
                (
                    "无法升级：没有 pkexec，Miyu 不会自己用 sudo 提权",
                    "cannot upgrade: pkexec is not available and Miyu does not run sudo by itself",
                ),
            )
            .hint(pick(
                format!("新版已经下载好，运行：{}", clean(command)),
                format!("the new packages are downloaded; run: {}", clean(command)),
            )),
            Said::AuthCancelled => pick_problem(zh, ("已取消：没有授权", "cancelled: not authorized")),
            Said::AuthFailed => pick_problem(
                zh,
                ("无法升级：授权失败", "cannot upgrade: authorization failed"),
            ),
            Said::Failed(step, why) => Problem::new(pick(
                format!("升级失败（{}）：{}，已保留原来的版本", clean(step), clean(why)),
                format!("upgrade failed ({}): {}; the installed version is kept", clean(step), clean(why)),
            )),
        };
        problem.lines(*self, Level::Error)
    }

    /// 问的那一句，后面不换行。
    pub(crate) fn upgrade_question(&self, from: &str, to: &str) -> String {
        match self {
            Language::Chinese => format!("升级 Miyu {from} → {to}？[Y/n] "),
            Language::English => format!("Upgrade Miyu {from} → {to}? [Y/n] "),
        }
    }

    /// 走到哪一步了。
    pub(crate) fn upgrade_step(&self, step: &Step) -> String {
        match (self, step) {
            (Language::Chinese, Step::Downloading(name)) => format!("正在下载 {}", clean(name)),
            (Language::English, Step::Downloading(name)) => format!("downloading {}", clean(name)),
            (Language::Chinese, Step::Checking) => "正在核对新版".to_string(),
            (Language::English, Step::Checking) => "checking the new version".to_string(),
            (Language::Chinese, Step::Replacing) => "正在替换".to_string(),
            (Language::English, Step::Replacing) => "replacing".to_string(),
            (Language::Chinese, Step::Installing) => "正在安装".to_string(),
            (Language::English, Step::Installing) => "installing".to_string(),
        }
    }
}

impl Language {
    /// `--check` 给人看的（施工 UP-6）：有新版的说哪一版、怎么升；没有标记的说去哪下；没有新版的说已是最新。
    fn upgrade_checked(&self, checked: &Checked) -> Vec<String> {
        let zh = *self == Language::Chinese;
        let current = &checked.current;
        let Some(latest) = &checked.latest else {
            return vec![match zh {
                true => format!("已是最新版本 {current}"),
                false => format!("already up to date ({current})"),
            }];
        };
        let how = match (checked.command(), zh) {
            (Some(command), true) => format!("提示：运行 '{command}' 升级"),
            (Some(command), false) => format!("hint: run '{command}' to upgrade"),
            (None, true) => format!("提示：从 {} 获取新版", crate::upgrade::download_page()),
            (None, false) => format!(
                "hint: get the new version from {}",
                crate::upgrade::download_page()
            ),
        };
        vec![
            match zh {
                true => format!("有新版本 Miyu {latest}（当前 {current}）"),
                false => format!("Miyu {latest} is available (this is {current})"),
            },
            how,
        ]
    }
}

/// 装完以后怎么用上新版（2026-11-30 项目主人定 D-2：`miyu upgrade` 不停核心、不停网页服务）：`web` 是装了网页的。
fn restart(chinese: bool, web: bool) -> String {
    match (chinese, web) {
        (true, false) => "提示：正在运行的核心仍然是旧版：运行 'miyu core stop' 重启，下次打开就是新版".to_string(),
        (true, true) => "提示：正在运行的核心和网页服务仍然是旧版：运行 'miyu core stop' 和 'miyu web stop' 重启，下次打开就是新版".to_string(),
        (false, false) => "hint: a core that is already running is still the old version: run 'miyu core stop' to restart it and the next start uses the new one".to_string(),
        (false, true) => "hint: a core or web service that is already running is still the old version: run 'miyu core stop' and 'miyu web stop' to restart them and the next start uses the new one".to_string(),
    }
}

/// 两种语言写死的一句报错。
fn pick_problem(chinese: bool, (zh, en): (&str, &str)) -> Problem {
    Problem::new(if chinese { zh } else { en })
}
