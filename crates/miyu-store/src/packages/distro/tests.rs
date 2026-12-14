//! 系统加装那几处：指定的只看它；Linux 照 XDG（没设照默认，只认和核心同一个前缀的，先列的优先，相对的不算、重复的留一次）；macOS 照 Homebrew 的前缀、
//! 不解开链接；Windows 没有；和出厂的同一处的去掉。

use super::*;

fn place(platform: Platform) -> Where {
    Where {
        platform,
        only: None,
        xdg_data_dirs: None,
        called: None,
    }
}

// 路径写的是 Unix 的绝对路径：Windows 上它们不算绝对路径。
#[cfg(unix)]
#[test]
fn linux_follows_xdg_data_dirs_under_the_core_prefix() {
    let mut linux = place(Platform::Linux);
    assert_eq!(
        dirs(&linux, Path::new("/usr/lib/miyu/resources/packages")),
        vec![PathBuf::from("/usr/share/miyu/packages")],
        "没设照默认，核心在 /usr 下只认 /usr/share"
    );
    assert_eq!(
        dirs(&linux, Path::new("/usr/local/lib/miyu/resources/packages")),
        vec![
            PathBuf::from("/usr/local/share/miyu/packages"),
            PathBuf::from("/usr/share/miyu/packages")
        ],
        "/usr/local 也在 /usr 下面"
    );
    linux.xdg_data_dirs = Some(OsString::from(""));
    assert_eq!(
        dirs(&linux, Path::new("/usr/lib/miyu/resources/packages")).len(),
        1,
        "空的也照默认"
    );
    linux.xdg_data_dirs = Some(OsString::from(
        "/opt/x/share:relative:/usr/share::/opt/x/a/share:/opt/x/share",
    ));
    assert_eq!(
        dirs(&linux, Path::new("/opt/x/a/lib/miyu/resources/packages")),
        vec![
            PathBuf::from("/opt/x/share/miyu/packages"),
            PathBuf::from("/opt/x/a/share/miyu/packages")
        ],
        "先列的优先，相对的、别的前缀的不算，重复的留第一次"
    );
}

/// 安装脚本装在家目录的、开发时编的核心不读系统包管理器装的：机器上另有一份旧版的系统包时，旧的终端不盖住核心自己带的。
#[cfg(unix)]
#[test]
fn a_core_in_the_home_folder_reads_no_system_packages() {
    let mut linux = place(Platform::Linux);
    let script = Path::new("/home/a/.local/lib/miyu/releases/1.0.0/resources/packages");
    assert!(dirs(&linux, script).is_empty());
    linux.xdg_data_dirs = Some(OsString::from(
        "/home/a/.local/share/flatpak/exports/share:/var/lib/flatpak/exports/share:/usr/local/share/:/usr/share/",
    ));
    assert!(dirs(&linux, script).is_empty());
    assert!(dirs(&linux, Path::new("/home/a/src/miyu/resources/packages")).is_empty());
    assert_eq!(
        dirs(&linux, Path::new("/usr/lib/miyu/resources/packages")),
        vec![PathBuf::from("/usr/share/miyu/packages")],
        "尾巴带 / 的照样认"
    );
}

/// 终端的 shell 集成（例如 kitty 启 fish）会在 shell 初始化早期临时改写 `XDG_DATA_DIRS`，只放自己的目录；
/// 同前缀下的默认系统目录（`/usr/local/share`、`/usr/share`）仍要兜底接在后面，不让系统层包在那一瞬间失踪，
/// 也不破坏家目录核心的隔离，且保留 `XDG_DATA_DIRS` 里原本排在前面的顺序。
#[cfg(unix)]
#[test]
fn linux_falls_back_to_default_dirs_when_xdg_data_dirs_omits_them() {
    let mut linux = place(Platform::Linux);
    linux.xdg_data_dirs = Some(OsString::from("/usr/lib/kitty/shell-integration"));
    assert_eq!(
        dirs(&linux, Path::new("/usr/lib/miyu/resources/packages")),
        vec![PathBuf::from("/usr/share/miyu/packages")],
        "XDG_DATA_DIRS 只剩别的目录时，/usr 下的核心仍能找到 /usr/share/miyu/packages"
    );
    assert_eq!(
        dirs(&linux, Path::new("/usr/local/lib/miyu/resources/packages")),
        vec![
            PathBuf::from("/usr/local/share/miyu/packages"),
            PathBuf::from("/usr/share/miyu/packages")
        ],
        "/usr/local 下的核心照默认先后兜底两处"
    );
    assert!(
        dirs(
            &linux,
            Path::new("/home/a/.local/lib/miyu/releases/1.0.0/resources/packages")
        )
        .is_empty(),
        "家目录里的核心照旧不读系统包"
    );
    linux.xdg_data_dirs = Some(OsString::from("/usr/share:/usr/local/share"));
    assert_eq!(
        dirs(&linux, Path::new("/usr/local/lib/miyu/resources/packages")),
        vec![
            PathBuf::from("/usr/share/miyu/packages"),
            PathBuf::from("/usr/local/share/miyu/packages")
        ],
        "显式列在前面的顺序保留，兜底的默认目录去重不倒序"
    );
}

// 路径写的是 Unix 的绝对路径：Windows 上它们不算绝对路径。
#[cfg(unix)]
#[test]
fn macos_uses_the_homebrew_prefix_of_the_called_path() {
    let mut mac = place(Platform::Macos);
    mac.called = Some(PathBuf::from("/opt/homebrew/bin/miyu"));
    assert_eq!(
        dirs(
            &mac,
            Path::new("/opt/homebrew/Cellar/miyu-core/1.0.0/libexec/resources/packages")
        ),
        vec![PathBuf::from("/opt/homebrew/share/miyu/packages")]
    );
    mac.called = None;
    assert!(dirs(&mac, Path::new("/x")).is_empty());
}

#[test]
fn windows_has_none_and_the_variable_wins_everywhere() {
    let mut windows = place(Platform::Windows);
    assert!(dirs(&windows, Path::new("/x")).is_empty());
    let only = std::env::temp_dir().join("miyu-distro-only");
    windows.only = Some(only.clone().into_os_string());
    assert_eq!(dirs(&windows, Path::new("/x")), vec![only.clone()]);
    let mut linux = place(Platform::Linux);
    linux.only = Some(only.clone().into_os_string());
    linux.xdg_data_dirs = Some(OsString::from("/usr/share"));
    assert_eq!(dirs(&linux, Path::new("/x")), vec![only]);
    linux.only = Some(OsString::from("relative/dir"));
    assert!(dirs(&linux, Path::new("/x")).is_empty(), "相对的不认");
    linux.only = Some(OsString::new());
    linux.platform = Platform::Windows;
    assert!(dirs(&linux, Path::new("/x")).is_empty(), "空的当没设");
}

// 路径写的是 Unix 的绝对路径：Windows 上它们不算绝对路径。
#[cfg(unix)]
#[test]
fn the_shipped_folder_is_not_also_a_distro_one() {
    let mut linux = place(Platform::Linux);
    linux.xdg_data_dirs = Some(OsString::from("/usr/local/share:/usr/share"));
    assert_eq!(
        dirs(&linux, Path::new("/usr/local/share/miyu/packages")),
        vec![PathBuf::from("/usr/share/miyu/packages")]
    );
}
