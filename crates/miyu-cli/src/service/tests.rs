//! 装、卸、看怎么走（施工 Z-1 下）：经替身机器走，不碰真的服务管理器。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use super::machine::{Machine, Ran};
use super::plan::{Manager, Place, Problem};
use super::{Said, ServiceAction, flow};

/// 替身：记下写了什么、跑了什么；跑的命令照 `fails` 里的开头失败。
struct Fake {
    manager: Manager,
    home: Option<PathBuf>,
    data_root: Option<PathBuf>,
    files: RefCell<BTreeMap<PathBuf, String>>,
    ran: RefCell<Vec<String>>,
    fails: Vec<&'static str>,
    /// `miyu` 的真实位置。
    exe: PathBuf,
}

impl Fake {
    fn new(manager: Manager) -> Fake {
        Fake {
            manager,
            home: Some(PathBuf::from("/home/alice")),
            data_root: None,
            files: RefCell::new(BTreeMap::new()),
            ran: RefCell::new(Vec::new()),
            fails: Vec::new(),
            exe: PathBuf::from("/opt/miyu/miyu"),
        }
    }

    fn ran(&self) -> Vec<String> {
        self.ran.borrow().clone()
    }
}

impl Machine for Fake {
    fn manager(&self) -> Manager {
        self.manager
    }

    fn place(&self) -> Option<Place> {
        Some(Place {
            home: self.home.clone()?,
            config: None,
            uid: Some(501),
            user: Some(r"PC\alice".to_string()),
        })
    }

    fn exe(&self) -> io::Result<PathBuf> {
        Ok(self.exe.clone())
    }

    fn data_root(&self) -> Option<PathBuf> {
        self.data_root.clone()
    }

    fn write(&self, file: &Path, text: &str) -> io::Result<()> {
        self.files
            .borrow_mut()
            .insert(file.to_path_buf(), text.to_string());
        Ok(())
    }

    fn remove(&self, file: &Path) -> io::Result<()> {
        match self.files.borrow_mut().remove(file) {
            Some(_) => Ok(()),
            None => Err(io::Error::from(io::ErrorKind::NotFound)),
        }
    }

    fn exists(&self, file: &Path) -> bool {
        self.files.borrow().contains_key(file)
    }

    fn run(&self, command: &[String]) -> Ran {
        let line = command.join(" ");
        self.ran.borrow_mut().push(line.clone());
        let failed = self.fails.iter().any(|start| line.starts_with(start));
        Ran {
            ok: !failed,
            said: if failed {
                "boom".to_string()
            } else {
                String::new()
            },
        }
    }
}

const UNIT: &str = "/home/alice/.config/systemd/user/miyu.service";

#[test]
fn enabling_writes_the_unit_then_hands_it_to_systemd() {
    let fake = Fake::new(Manager::Systemd);
    let said = flow::run(&fake, ServiceAction::Enable);
    assert_eq!(said, Said::Enabled(Manager::Systemd, PathBuf::from(UNIT)));
    assert!(fake.files.borrow()[Path::new(UNIT)].contains("ExecStart=/opt/miyu/miyu core"));
    assert_eq!(
        fake.ran(),
        [
            "systemctl --user daemon-reload",
            "systemctl --user enable --now miyu.service"
        ]
    );
    let status = flow::run(&fake, ServiceAction::Status);
    assert_eq!(
        status,
        Said::Status {
            manager: Manager::Systemd,
            file: PathBuf::from(UNIT),
            installed: true,
            on: Some(true)
        }
    );
}

/// 安装脚本装在版本目录里的（施工 UP-8）：服务文件写稳定的入口 `current/miyu`，不写真实位置里的版本号，升级以后服务照样起新的。
#[test]
fn a_release_folder_install_writes_the_current_entry() {
    let fake = Fake {
        exe: PathBuf::from("/home/alice/.local/lib/miyu/releases/2026.11.1/miyu"),
        ..Fake::new(Manager::Systemd)
    };
    flow::run(&fake, ServiceAction::Enable);
    let unit = &fake.files.borrow()[Path::new(UNIT)];
    // 照 `Path::join` 拼：Windows 上跑测试时后两节的分隔符是 `\`，systemd 的词里再写成 `\\`、加双引号。
    let unit = unit
        .replace("\\\\", "/")
        .replace('\\', "/")
        .replace('"', "");
    assert!(
        unit.contains("ExecStart=/home/alice/.local/lib/miyu/current/miyu core"),
        "{unit}"
    );
    assert!(!unit.contains("releases"), "{unit}");
}

#[test]
fn a_failing_step_says_which_and_why() {
    let fake = Fake {
        fails: vec!["systemctl --user enable"],
        ..Fake::new(Manager::Systemd)
    };
    let said = flow::run(&fake, ServiceAction::Enable);
    assert_eq!(
        said,
        Said::Failed(
            "systemctl --user enable --now miyu.service".to_string(),
            "boom".to_string()
        )
    );
    assert_eq!(said.code(), 1);
}

#[test]
fn disabling_stops_it_then_deletes_the_file_and_twice_says_not_installed() {
    let fake = Fake::new(Manager::Systemd);
    assert_eq!(
        flow::run(&fake, ServiceAction::Disable),
        Said::NotEnabled(Manager::Systemd, PathBuf::from(UNIT)),
        "没装的不跑命令"
    );
    assert!(fake.ran().is_empty());
    flow::run(&fake, ServiceAction::Enable);
    fake.ran.borrow_mut().clear();
    assert_eq!(
        flow::run(&fake, ServiceAction::Disable),
        Said::Disabled(Manager::Systemd, PathBuf::from(UNIT))
    );
    assert_eq!(fake.ran(), ["systemctl --user disable --now miyu.service"]);
    assert!(fake.files.borrow().is_empty(), "删了");
    assert_eq!(
        flow::run(&fake, ServiceAction::Status),
        Said::Status {
            manager: Manager::Systemd,
            file: PathBuf::from(UNIT),
            installed: false,
            on: None
        }
    );
}

#[test]
fn launchd_takes_out_an_old_one_first_and_a_missing_one_is_fine() {
    let fake = Fake {
        fails: vec!["launchctl bootout"],
        ..Fake::new(Manager::Launchd)
    };
    let said = flow::run(&fake, ServiceAction::Enable);
    assert!(
        matches!(said, Said::Enabled(Manager::Launchd, _)),
        "{said:?}"
    );
    let ran = fake.ran();
    assert_eq!(
        ran[0],
        "launchctl bootout gui/501/io.github.miyu-agent.core"
    );
    assert!(
        ran[1].starts_with("launchctl bootstrap gui/501 "),
        "{ran:?}"
    );
}

#[test]
fn the_desktop_autostart_and_windows_with_a_data_root() {
    let fake = Fake::new(Manager::Autostart);
    flow::run(&fake, ServiceAction::Enable);
    assert!(fake.ran().is_empty(), "自启动不用跑命令");
    let status = flow::run(&fake, ServiceAction::Status);
    assert!(
        matches!(
            status,
            Said::Status {
                installed: true,
                on: None,
                ..
            }
        ),
        "{status:?}"
    );
    let windows = Fake {
        data_root: Some(PathBuf::from("/data")),
        ..Fake::new(Manager::Task)
    };
    assert_eq!(
        flow::run(&windows, ServiceAction::Enable),
        Said::Cannot(Problem::DataRootOnWindows)
    );
    assert!(windows.files.borrow().is_empty(), "装不了的什么都不写");
    let nowhere = Fake {
        home: None,
        ..Fake::new(Manager::Systemd)
    };
    assert_eq!(flow::run(&nowhere, ServiceAction::Enable), Said::NoHome);
}

// CL-2 下（设计 47）：成了的是结果行、systemd 接一行怎么不注销也开着的提示；没成的是 `miyu: ` 打头的报错。两种语言。

#[test]
fn each_outcome_reads_in_both_languages() {
    use crate::language::Language;
    let unit = PathBuf::from(UNIT);
    let cases = [
        (
            Said::Enabled(Manager::Systemd, unit.clone()),
            vec![
                format!("已启用并启动 {UNIT}"),
                "提示：注销后保持运行：sudo loginctl enable-linger $USER".to_string(),
            ],
            vec![
                format!("enabled and started {UNIT}"),
                "hint: keep it running after logout: sudo loginctl enable-linger $USER".to_string(),
            ],
        ),
        (
            Said::Enabled(Manager::Autostart, unit.clone()),
            vec![format!("已启用 {UNIT}，下次登录桌面时启动")],
            vec![format!("enabled {UNIT}, starts at the next desktop login")],
        ),
        (
            Said::Disabled(Manager::Systemd, unit.clone()),
            vec![format!("已停用并删除 {UNIT}")],
            vec![format!("disabled and removed {UNIT}")],
        ),
        (
            Said::NotEnabled(Manager::Systemd, unit.clone()),
            vec![
                "未安装".to_string(),
                "提示：运行 'miyu service enable' 安装".to_string(),
            ],
            vec![
                "not installed".to_string(),
                "hint: run 'miyu service enable' to install it".to_string(),
            ],
        ),
        (
            Said::Status {
                manager: Manager::Systemd,
                file: unit.clone(),
                installed: true,
                on: Some(false),
            },
            vec![format!("已安装，未启用：{UNIT}")],
            vec![format!("installed, not enabled: {UNIT}")],
        ),
        (
            Said::Cannot(Problem::DataRootOnWindows),
            vec![
                "miyu: 无法安装服务：Windows 任务计划无法携带 MIYU_HOME".to_string(),
                "提示：取消设置 MIYU_HOME 后重试".to_string(),
            ],
            vec![
                "miyu: cannot install the service: a Windows scheduled task cannot carry MIYU_HOME"
                    .to_string(),
                "hint: unset MIYU_HOME and try again".to_string(),
            ],
        ),
        (
            Said::NoHome,
            vec!["miyu: 无法确定家目录：HOME 未设置".to_string()],
            vec!["miyu: cannot find the home directory: HOME is not set".to_string()],
        ),
        (
            Said::Failed(
                "systemctl --user daemon-reload".to_string(),
                "boom.".to_string(),
            ),
            vec!["miyu: systemctl --user daemon-reload 失败：boom".to_string()],
            vec!["miyu: systemctl --user daemon-reload failed: boom".to_string()],
        ),
    ];
    for (said, chinese, english) in cases {
        assert_eq!(Language::Chinese.service(&said), chinese, "{said:?}");
        assert_eq!(Language::English.service(&said), english, "{said:?}");
    }
}
