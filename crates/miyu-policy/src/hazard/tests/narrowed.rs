//! 高危命令只留五种、删系统目录只认表（施工 HZ-2，2026-12-07 项目主人定）：原来的 git、磁盘、容器那九种不再拦，删根下任何
//! 一层都算删系统目录的口径改成一张表（`/mnt`、`/media` 下面的照常能删，在 live 环境里装系统不再被挡）。

use super::kind;

/// 不再拦的九种：git 的六种、格式化、写磁盘设备、容器拿宿主。
#[test]
fn the_nine_dropped_kinds_are_not_refused() {
    for command in [
        "mkfs.ext4 /dev/sda1",
        "dd if=x of=/dev/sda",
        "wipefs -a /dev/nvme0n1",
        "sudo mkswap /dev/sda2",
        "sgdisk -Z /dev/sda",
        "cat img > /dev/sdb",
        "cp disk.img /dev/sdb",
        "shred -n 1 /dev/sda",
        "git reset --hard",
        "git push --force",
        "git push origin --delete main",
        "git push origin :feature",
        "git push --mirror origin",
        "git clean -fdx",
        "git checkout -- .",
        "git restore .",
        "git stash drop",
        "docker run --privileged x",
        "docker run -v /:/host img",
        "gh api -X DELETE repos/me/proj/git/refs/heads/feature",
        "glab api -X DELETE projects/42/repository/branches/feature",
        "curl -X DELETE https://api.github.com/repos/me/proj/git/refs/tags/v1",
    ] {
        assert_eq!(kind(command), None, "{command}");
    }
}

/// 根下面不在表里的目录，删了也不拦。
#[test]
fn directories_outside_the_system_table_are_not_refused() {
    for command in [
        "rm -rf /mnt/*",
        "rm -rf /mnt",
        "rm -rf /mnt/boot",
        "rm -rf /media/usb",
        "rm -rf /media",
        "rm -rf /tmp",
        "rm -rf /Volumes/Backup",
        "rm -rf /data",
        "rm -rf /lost+found",
        "sudo rm -rf /mnt/etc /mnt/usr",
        "find /mnt -delete",
    ] {
        assert_eq!(kind(command), None, "{command}");
    }
}

/// 表里的、它们的通配，仍然拒；表里目录的里面同别处。
#[test]
fn the_system_table_is_still_refused() {
    for (command, expected) in [
        ("rm -rf /", "delete_root"),
        ("rm -rf ~", "delete_home"),
        ("rm -rf /usr", "delete_system"),
        ("rm -rf /usr/*", "delete_system"),
        ("rm -rf /etc/*", "delete_system"),
        ("rm -rf /etc/", "delete_system"),
        ("rm -rf /System", "delete_system"),
        ("rm -rf /Library", "delete_system"),
        ("rm -rf /Applications", "delete_system"),
        ("rm -rf /private", "delete_system"),
        ("rm -rf /nix", "delete_system"),
        ("rm -rf /lib64", "delete_system"),
        ("rm -rf /home", "delete_home"),
        ("gh repo delete o/r --yes", "remote_repo_delete"),
        ("rm -rf ~/.miyu", "delete_data_root"),
    ] {
        assert_eq!(kind(command), Some(expected), "{command}");
    }
    assert_eq!(kind("rm -rf /usr/lib/foo"), None);
    assert_eq!(kind("rm -rf /var/tmp/x"), None);
}
