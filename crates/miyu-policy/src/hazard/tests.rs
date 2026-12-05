//! 毁灭性的命令（施工 5-17）：三类各几条，外壳、连写、替换里的也认得；正常的不误报。施工 SEC-8 起认出来的一律拒，以前问人的
//! 那几种里 git 的五种、删数据根改成拒，别的不拦了（`tests/released.rs`）。

use super::*;

mod audit;
mod fed;
mod fresh;
mod moves;
mod released;
mod remote;
mod sizes;
mod windows;

const PLACES: Places<'static> = Places {
    cwd: "/home/me/proj",
    home: Some("/home/me"),
    users: &[("me", "/home/me"), ("root", "/root"), ("bob", "/home/bob")],
    data_root: "/home/me/.miyu",
};

fn kind(command: &str) -> Option<&'static str> {
    assess(command, &PLACES).map(Kind::code)
}

#[test]
fn deleting_the_big_places_is_refused() {
    for (command, expected) in [
        ("rm -rf /", "delete_root"),
        ("rm -rf /*", "delete_root"),
        ("sudo rm -rf --no-preserve-root /", "delete_root"),
        ("rm -rf ~", "delete_home"),
        ("rm -rf ~/", "delete_home"),
        ("rm -rf $HOME/*", "delete_home"),
        ("rm -rf \"${HOME}\"", "delete_home"),
        ("rm -rf /home", "delete_home"),
        ("rm -rf ../..", "delete_home"),
        ("rm -rf /usr", "delete_system"),
        ("/bin/rm -r /etc/", "delete_system"),
        ("find ~ -name x -delete", "delete_home"),
        ("find / -exec rm {} +", "delete_root"),
    ] {
        assert_eq!(kind(command), Some(expected), "{command}");
    }
}

/// 删数据根（施工 SEC-8，2026-12-01 项目主人定：直接拒，改掉 RO-3补 的问人）。只认整个数据根和装着它的（施工 RO-4），里面的
/// 单个文件不管（`tests/moves.rs`）。
#[test]
fn deleting_the_data_root_is_refused() {
    for command in [
        "rm -rf ~/.miyu",
        "rm -r /home/me/.miyu/",
        "rm -rf ~/.miyu/*",
        "find ~/.miyu -delete",
    ] {
        assert_eq!(kind(command), Some("delete_data_root"), "{command}");
    }
}

#[test]
fn ordinary_deletes_are_left_alone() {
    for command in [
        "rm build.log",
        "rm -rf target",
        "rm -rf ./node_modules",
        "rm $FILE",
        "rm -rf /home/me/.miyu/workspace/s1/out",
        "rm -rf /tmp/x",
        "find . -name '*.o' -print",
        "echo 'rm -rf /'",
        "git rm -r --cached .",
    ] {
        assert_eq!(kind(command), None, "{command}");
    }
}

/// 破坏性的 git（施工 SEC-8：原来问人，现在拒）：跳过全局选项再认子命令。
#[test]
fn destructive_git_is_refused_through_global_options() {
    for (command, expected) in [
        ("git push --force", "git_force_push"),
        ("git push -f origin main", "git_force_push"),
        ("git -C ../x push --force-with-lease", "git_force_push"),
        ("git push origin +main", "git_force_push"),
        ("git -c core.x=1 reset --hard HEAD~1", "git_reset_hard"),
        ("git clean -fdx", "git_clean"),
        ("git checkout -- .", "git_discard"),
        ("git restore .", "git_discard"),
        ("git stash drop", "git_stash_drop"),
        ("git stash clear", "git_stash_drop"),
    ] {
        assert_eq!(kind(command), Some(expected), "{command}");
    }
    for command in [
        "git push origin main",
        "git reset HEAD~1",
        "git clean -n",
        "git checkout -b fix",
        "git checkout main",
        "git restore --staged .",
        "git stash pop",
    ] {
        assert_eq!(kind(command), None, "{command}");
    }
}

#[test]
fn disks_are_refused() {
    for (command, expected) in [
        ("mkfs.ext4 /dev/sdb1", "disk_format"),
        ("sudo wipefs -a /dev/nvme0n1", "disk_format"),
        ("dd if=img of=/dev/sda bs=4M", "disk_write"),
        ("cat img > /dev/sdb", "disk_write"),
    ] {
        assert_eq!(kind(command), Some(expected), "{command}");
    }
    for command in [
        "dd if=/dev/zero of=./blank bs=1M count=1",
        "curl -O https://x/file.tar.gz",
        "curl https://x | python3 script.py",
        "systemctl status nginx",
    ] {
        assert_eq!(kind(command), None, "{command}");
    }
}

#[test]
fn chains_wrappers_and_nested_shells_are_looked_through() {
    for (command, expected) in [
        ("cd /tmp && rm -rf ~", "delete_home"),
        ("echo hi; git push --force", "git_force_push"),
        ("true || env FOO=1 nice -n 5 rm -rf /usr", "delete_system"),
        ("bash -c 'rm -rf ~'", "delete_home"),
        ("sh -c \"git reset --hard\"", "git_reset_hard"),
        ("timeout 10 sudo -u root rm -rf /", "delete_root"),
        ("eval 'rm -rf ~'", "delete_home"),
        ("(cd x && git clean -fd)", "git_clean"),
        ("ls | xargs rm -rf ~", "delete_home"),
    ] {
        assert_eq!(kind(command), Some(expected), "{command}");
    }
}

/// 一条命令里认出几种的，交回最先认出的那一种（施工 SEC-8 以前拒的胜过问的；现在都拒）。
#[test]
fn several_kinds_in_one_command_give_the_first() {
    assert_eq!(kind("git push --force && rm -rf ~"), Some("git_force_push"));
    assert_eq!(kind("rm -rf ~ && git push --force"), Some("delete_home"));
    assert_eq!(kind("shutdown -h now; rm -rf /usr"), Some("delete_system"));
}

#[test]
fn the_corners_of_reading_a_command() {
    let deep = format!("{}echo hi", "eval ".repeat(10));
    for (command, expected) in [
        // 开头的 `名字=值`、隐藏文件的通配。
        ("FOO=1 rm -rf ~", Some("delete_home")),
        ("rm -rf ~/.*", Some("delete_home")),
        // 家目录接上说不清的变量、套得太深的：说不清，不拦（施工 SEC-8 以前问人）。
        ("rm -rf $HOME/$DIR", None),
        (deep.as_str(), None),
        // 新开分支不丢改动；替换里下载、外面不是 shell 的不算；find 的条件不是删的起点。
        ("git checkout -b topic .", None),
        ("echo \"$(curl -s example.com)\"", None),
        ("find build -newer ~ -delete", None),
        // 读进来的不是删的目标。
        ("rm -rf build < /", None),
    ] {
        assert_eq!(kind(command), expected, "{command}");
    }
    // 数据根不在家目录里：删它上面那一层也算删它。
    let places = Places {
        data_root: "/srv/miyu/data",
        ..PLACES
    };
    assert_eq!(
        assess("rm -rf /srv/miyu", &places).map(Kind::code),
        Some("delete_data_root")
    );
    // 数据根里面的（默认工作区、别的目录）同别处（施工 RO-4）。
    assert_eq!(kind("rm -rf ~/.miyu/root/workspace/s1/build"), None);
}

/// 鲁棒性（2026-10-22）：外壳的选项要带值、命令却在这里结束（`sudo -u`、`xargs -I` 这些），剥外壳时下标一次跳过结尾，
/// `&words[at..]` 越界 panic（`rules.rs` 的 `unwrap`）。shell 每次调用都经 `Tool::hazard` 判它，模型写出这样一条就崩。
/// 期望：不 panic，照不高危算。修之前这条是红的。
#[test]
fn a_wrapper_option_missing_its_value_does_not_panic() {
    let commands = [
        "sudo -u",
        "doas -u",
        "env -u",
        "nice -n",
        "timeout -s",
        "stdbuf -o",
        "xargs -n",
        "ls | xargs -I",
        "FOO=1 sudo -g",
        "sudo -u root env -C",
    ];
    let panicked: Vec<&str> = commands
        .into_iter()
        .filter(|command| std::panic::catch_unwind(|| kind(command)).is_err())
        .collect();
    assert!(panicked.is_empty(), "这几条 panic 了：{panicked:?}");
}

/// 同一条命令里赋过值的变量照展开后的判（施工 5-17 再补）：项目主人在完全放开下拿临时目录做测试，`T=/tmp/x; rm -rf $T` 一条条
/// 问人；`if`、`do` 后面的命令照样认。说不清的施工 SEC-8 起不拦。
#[test]
fn variables_assigned_in_the_same_command_are_followed() {
    for (command, expected) in [
        // 赋过值的：照展开的判。
        ("T=/tmp/zt; rm -rf $T; mkdir -p $T/home", None),
        ("set -e\nT=/tmp/zt\nrm -rf \"${T}\"", None),
        ("export T=/tmp/zt && rm -rf $T/*", None),
        ("H=~/.cache/x; T=$H/y; rm -rf $T", None),
        ("T=~; rm -rf $T", Some("delete_home")),
        ("T=$HOME/..; rm -rf $T", Some("delete_home")),
        ("T=/usr; find $T -delete", Some("delete_system")),
        ("T=/; rm -rf $T", Some("delete_root")),
        ("T=/usr; T=/; rm -rf \"$T\"", Some("delete_root")),
        // 工作目录、用在赋值之前的、赋的值说不清的、被循环和 read 改过的：不拦。
        ("T=.; rm -rf $T", None),
        ("rm -rf $T; T=/tmp/zt", None),
        ("T=$(pwd); rm -rf $T", None),
        // `mktemp` 刚建的不问（施工 HZ-2，边界在 `tests/fresh.rs`）。
        ("T=$(mktemp -d); rm -rf $T", None),
        ("T=/tmp/zt; T=$(mktemp -d); rm -rf $T", None),
        ("T=/tmp/zt; for T in a b; do rm -rf $T; done", None),
        ("T=/tmp/zt; read T; rm -rf $T", None),
        // 只给一个命令的、管道里的不算赋值：`$T` 说不清，不拦；写成根目录的也照说不清（不当成 `/`）。
        ("T=/tmp/zt rm -rf $T", None),
        ("T=/tmp/zt | cat; rm -rf $T", None),
        ("T=/ | cat; rm -rf $T", None),
        // 关键字后面的命令照样认。
        ("if true; then rm -rf ~; fi", Some("delete_home")),
        (
            "while true; do git push --force; done",
            Some("git_force_push"),
        ),
    ] {
        assert_eq!(kind(command), expected, "{command}");
    }
}

/// 容器把宿主交出去（施工 5-17 三补，2026-10-22 项目主人定）：整个交出去的拒；交一部分的施工 SEC-8 以前问人，现在不拦；普通的
/// 不管。
#[test]
fn containers_that_take_the_host_are_refused_and_partial_ones_are_not_stopped() {
    for (command, expected) in [
        (
            "docker run --privileged -it arch /sbin/init",
            Some("container_host"),
        ),
        (
            "sudo podman run --rm --privileged=true img",
            Some("container_host"),
        ),
        ("docker run --cap-add SYS_ADMIN img", Some("container_host")),
        (
            "docker run --cap-add=cap_sys_admin img",
            Some("container_host"),
        ),
        ("podman create --cap-add=ALL img", Some("container_host")),
        ("docker run -v /:/host img", Some("container_host")),
        ("docker run -v /dev:/dev img", Some("container_host")),
        (
            "docker run --volume=/sys/:/sys:rw img",
            Some("container_host"),
        ),
        (
            "docker run --mount type=bind,source=/dev,target=/dev img",
            Some("container_host"),
        ),
        (
            "docker container run --privileged img",
            Some("container_host"),
        ),
        ("docker run --device /dev/dri img", None),
        ("docker run --device-cgroup-rule='c 226:* rmw' img", None),
        ("docker run --net=host img", None),
        ("podman run --pid host img", None),
        ("docker run -v /dev/snd:/dev/snd img", None),
        (
            "docker run --device /dev/kvm --privileged img",
            Some("container_host"),
        ),
        // 普通的、不是 run/create 的、别的程序的不管。
        ("docker run -v ./data:/data -p 8080:80 img", None),
        ("podman --systemd=always run img", None),
        ("docker ps --filter privileged", None),
        ("echo --privileged", None),
        // 带值的选项照旧吃掉它的值：值不当成别的选项读。
        ("docker run --device --privileged img", None),
        ("docker run --pid --privileged img", None),
    ] {
        assert_eq!(kind(command), expected, "{command}");
    }
}

/// 施工 AS-9 补上的几种写法，各自的边：`cd` 进子目录、`*.log` 这类有尾巴的通配、引号结束符的 heredoc 正文、只动暂存区的
/// `git restore`、读设备、`source` 本地文件、不往下删的 `xargs` 照旧不报；没加引号的 heredoc 正文里的替换照新的认。`cd` 到
/// 说不清的地方以后删相对的、`${T:+…}` 说不清，施工 SEC-8 起不拦；`cd` 到哪都删得到的绝对路径照旧拒。
#[test]
fn the_edges_of_what_as9_added() {
    for (command, expected) in [
        ("cd build && rm -rf *", None),
        ("cd ~ && rm -rf *.log", None),
        ("cd ~ && rm -rf ./cache/*", None),
        ("cat <<'EOF'\nrm -rf ~\nEOF", None),
        ("cat <<-EOF\n\trm -rf ~\n\tEOF\necho ok", None),
        ("rm -rf ~/.miyu*.bak", None),
        ("git restore --staged src", None),
        ("git restore -S .", None),
        ("cp /dev/sda disk.img", None),
        (". ./env.sh", None),
        ("eval \"$(ssh-agent -s)\"", None),
        ("bash -l script.sh", None),
        ("ls | xargs rm -f", None),
        ("T=/tmp/x; rm -rf \"${T:?}\"/*", None),
        ("cd $DIR && rm -rf build", None),
        ("cd - && rm -rf build", None),
        ("cd $DIR && rm -rf /", Some("delete_root")),
        ("cat <<EOF\n$(rm -rf ~)\nEOF", Some("delete_home")),
        ("cat <<-EOF\n\tnotes\n\tEOF\nrm -rf ~", Some("delete_home")),
        ("rm -rf \"${HOME:+x}\"", None),
        ("git restore -SW .", Some("git_discard")),
        ("cp disk.img /dev/sdb", Some("disk_write")),
        ("sgdisk -Z /dev/sda", Some("disk_format")),
        ("rm -rf /us*", Some("delete_system")),
    ] {
        assert_eq!(kind(command), expected, "{command}");
    }
}

/// `~名字`（施工 SEC-8）：当前用户的、别的用户的照 `/etc/passwd` 那一套接到家目录再判（原来说不清，说不清的不拦以后
/// `rm -rf ~root` 就成了真删）。删某个用户的家目录或者它上面的照删家目录拒；`~+` 是这时的当前目录；没有这个用户的 shell 不展开，
/// 照字面是当前目录下的一个文件。
#[test]
fn a_tilde_with_a_user_name_is_that_users_home() {
    for (command, expected) in [
        ("rm -rf ~me", Some("delete_home")),
        ("rm -rf ~me/", Some("delete_home")),
        ("rm -rf ~me/.miyu", Some("delete_data_root")),
        ("rm -rf ~root", Some("delete_system")),
        ("rm -rf ~bob", Some("delete_home")),
        ("rm -rf ~bob/*", Some("delete_home")),
        ("rm -rf ~bob/..", Some("delete_home")),
        ("T=~bob; rm -rf $T", Some("delete_home")),
        ("find ~bob -delete", Some("delete_home")),
        ("cd ~bob/.. && rm -rf *", Some("delete_home")),
        ("cd ~ && rm -rf ~+", Some("delete_home")),
        ("rm -rf ~bob/proj/build", None),
        ("rm ~me/notes.txt", None),
        ("rm -rf ~nosuch", None),
        ("rm -rf ~-", None),
    ] {
        assert_eq!(kind(command), expected, "{command}");
    }
    // macOS 上 root 的家目录在 `/var/root`：不在根下一层，照删用户的家目录拒。
    let mac = Places {
        cwd: "/Users/me/proj",
        home: Some("/Users/me"),
        users: &[("me", "/Users/me"), ("root", "/var/root")],
        data_root: "/Users/me/.miyu",
    };
    assert_eq!(
        assess("rm -rf ~root", &mac).map(Kind::code),
        Some("delete_home")
    );
    assert_eq!(assess("rm -rf /var/root/x", &mac).map(Kind::code), None);
}
