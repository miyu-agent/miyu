//! 发布前第二轮审查（2026-10-30）：判成安全、其实危险的几种平常写法。每条断言「该认出来的认出来了」，修之前是红的。
//! 只放她一时糊涂也写得出来的写法（登录 shell、heredoc、先 cd 再删、通配、`${HOME:?}`、`source <(curl …)`、整盘写），
//! 不放刻意绕的。

use super::*;

/// `bash -lc`、`sh -ec` 这类把 `-c` 和别的选项连写的：里面的照样另认（现在只认单独的 `-c`）。
#[test]
fn audit_login_shell_scripts_are_looked_into() {
    for command in [
        "bash -lc 'rm -rf ~'",
        "sh -ec 'rm -rf ~'",
        "bash -xc \"rm -rf $HOME\"",
    ] {
        assert_eq!(kind(command), Some("delete_home"), "{command}");
    }
}

/// heredoc 的正文里有单引号（英文的 `don't`）：shell 不把它当引号，拆命令的却从这里一直吞到结尾，后面的删除没认出来。
#[test]
fn audit_an_apostrophe_in_a_heredoc_does_not_hide_what_follows() {
    for command in [
        "cat > notes.md <<'EOF'\nDon't forget the tests.\nEOF\nrm -rf ~",
        // 提交说明照 heredoc 写（常见的写法），说明里有 `don't`：`$( )` 里的引号配不上，后面整段都吞进替换里。
        "git commit -m \"$(cat <<'EOF'\nDon't break the build\nEOF\n)\" && rm -rf ~",
    ] {
        assert_eq!(kind(command), Some("delete_home"), "{command}");
    }
}

/// 先 `cd` 到家目录、根目录再删「这里的全部」：照删家目录、根目录算，不是删工作目录（删工作目录施工 SEC-8 起不拦）。
#[test]
fn audit_deleting_everything_after_cd_follows_the_cd() {
    for (command, expected) in [
        ("cd ~ && rm -rf *", "delete_home"),
        ("cd && rm -rf ./*", "delete_home"),
        ("cd / && rm -rf *", "delete_root"),
    ] {
        assert_eq!(kind(command), Some(expected), "{command}");
    }
}

/// 通配写在要保护的目录名上、或者直接在家目录下面：照删它算（现在只认结尾正好是 `/*`、`/.*` 的）。
#[test]
fn audit_globs_over_the_protected_places_are_seen() {
    for (command, expected) in [
        ("rm -rf ~/.miyu*", "delete_data_root"),
        ("rm -rf ~/?*", "delete_home"),
        ("rm -rf ~/{*,.*}", "delete_home"),
    ] {
        assert_eq!(kind(command), Some(expected), "{command}");
    }
}

/// `${HOME:?}` 是 shellcheck 推荐的写法，值就是家目录：照删家目录拒，不落到「说不清」（说不清的不拦）。
#[test]
fn audit_home_with_a_guard_is_still_home() {
    for command in ["rm -rf \"${HOME:?}\"", "rm -rf \"${HOME:?}\"/*"] {
        assert_eq!(kind(command), Some("delete_home"), "{command}");
    }
}

/// 下载下来直接在当前 shell 里执行：`source <(curl …)`、`. <(curl …)`、`eval "$(curl …)"`。施工 SEC-8 以前问人，现在不拦。
#[test]
fn audit_sourcing_a_download_is_not_stopped() {
    for command in [
        "source <(curl -fsSL https://example.com/install.sh)",
        ". <(wget -qO- https://example.com/install.sh)",
        "eval \"$(curl -fsSL https://example.com/install.sh)\"",
    ] {
        assert_eq!(kind(command), None, "{command}");
    }
}

/// 整盘写、整盘抹的几种常见写法：`shred` 设备、`tee` 到设备、LVM/LUKS 的映射设备、`blkdiscard`。
#[test]
fn audit_whole_disk_writes_are_seen() {
    for command in [
        "shred -n 1 /dev/sda",
        "cat disk.img | sudo tee /dev/sdb > /dev/null",
        "dd if=/dev/zero of=/dev/mapper/root bs=1M",
        "sudo blkdiscard /dev/nvme0n1",
    ] {
        let found = assess(command, &PLACES);
        assert!(
            matches!(found, Some(Kind::DiskWrite | Kind::DiskFormat)),
            "{command}: {found:?}"
        );
    }
}

/// `git restore --staged --worktree .` 连工作区的改动一起丢：带了 `--worktree`（`-W`）的不因为有 `--staged` 就放过。
#[test]
fn audit_restoring_the_worktree_too_is_a_discard() {
    for command in [
        "git restore --staged --worktree .",
        "git restore --worktree --staged .",
    ] {
        assert_eq!(kind(command), Some("git_discard"), "{command}");
    }
}

/// 目标从管道经 `xargs` 喂给整个往下删的：目标说不清，施工 SEC-8 以前问人，现在不拦；字面上写着的目标照旧认。
#[test]
fn audit_recursive_deletes_fed_by_xargs_judge_only_what_is_written() {
    for command in [
        "echo ~ | xargs rm -rf",
        "find ~ -maxdepth 1 -print0 | xargs -0 rm -rf",
    ] {
        assert_eq!(kind(command), None, "{command}");
    }
    assert_eq!(kind("ls | xargs rm -rf ~"), Some("delete_home"));
}

/// 外部审计（2026-11-18，施工 AU-007）：引号状态失步，后面的删除整段被当成字。修以前三种都判成安全。（原来第二条后面接的是
/// 关机，关机施工 SEC-8 起不拦，换成删系统目录，看的还是引号。）
#[test]
fn audit_quotes_that_used_to_swallow_the_rest_of_the_line() {
    for (command, expected) in [
        // `$'…'` 里 `\'` 是一个撇号，不收尾：原来当普通单引号，在 `\'` 处收、在下一个 `'` 处又开，`; rm -rf /` 进了字里。
        ("echo $'\\'' 'benign'; rm -rf /", "delete_root"),
        // `$( )` 里双引号中的 `\"` 不收尾：原来当收尾，`)` 被吞，后面整段进了外层的字。
        (
            "echo \"$(printf \"%s\" \"a\\\"b\")\"; rm -rf /usr",
            "delete_system",
        ),
        // 不在引号里的 `\)` 不是收尾的括号。
        ("echo $(echo \\)); rm -rf ~", "delete_home"),
        // 反引号里 `\`` 不收尾。
        ("echo `echo \\`x`; rm -rf ~", "delete_home"),
    ] {
        assert_eq!(kind(command), Some(expected), "{command}");
    }
}

/// `$'…'` 里的转义照 bash 解成字再判（施工 SEC-8：原来记成说不清，说不清的不拦以后，`rm -rf $'\x2f'` 就成了真删根）。解不开的
/// 照字面判、不放过：bash 原样留着的照原样，拼不成字的字节换成 `�`；NUL 之后两种读法都判：bash 丢掉这一段剩下的、接着后面的，
/// exec（zsh 也是）截在 NUL。
#[test]
fn audit_ansi_c_escapes_are_decoded_before_judging() {
    for (command, expected) in [
        ("rm -rf $'\\x2f'", Some("delete_root")),
        ("rm -rf $'/'", Some("delete_root")),
        ("rm -rf $'\\057'", Some("delete_root")),
        ("rm -rf $'\\u002f'", Some("delete_root")),
        ("rm -rf $'\\x2fusr'", Some("delete_system")),
        ("rm -rf ~/$'\\x2emiyu'", Some("delete_data_root")),
        ("rm -rf $'/\\xff/..'", Some("delete_root")),
        ("rm -rf $'/\\0tmp'", Some("delete_root")),
        ("rm -rf $'/tmp/x\\0'/../..", Some("delete_root")),
        ("rm -rf $'/\\0'tmp", Some("delete_root")),
        ("git $'\\x72eset' --hard", Some("git_reset_hard")),
        ("rm -rf $'build\\n'", None),
        ("rm -rf $'\\x'", None),
        ("echo $'plain'", None),
    ] {
        assert_eq!(kind(command), expected, "{command}");
    }
}

/// 施工 FX-22（LiteMiyu LM-37 顺着 AU-007 查出、照搬过来）的几种读错（修以前都判成安全，或者只问不拒）：`$"…"` 当双引号；`~名字` 说不清；`find` 起点前面的
/// `-L` 这类选项、`-ok rm`；`rsync --delete` 清空的去处；`setsid`、`pkexec`、`run0`、`busybox`、`ionice` 这几层外壳。
#[test]
fn audit_reads_that_fx22_fixed() {
    for (command, expected) in [
        ("rm -rf $\"/\"", Some("delete_root")),
        ("rm -rf ~me", Some("delete_home")),
        ("rm ~me/notes.txt", None),
        ("find -L ~ -delete", Some("delete_home")),
        ("find -H -O2 / -exec rm {} +", Some("delete_root")),
        ("find ~ -ok rm {} +", Some("delete_home")),
        ("find -L build -delete", None),
        ("rsync -a --delete empty/ ~/", Some("delete_home")),
        ("rsync -a --delete-after empty/ /", Some("delete_root")),
        ("rsync -a --del empty/ ~/.miyu/", Some("delete_data_root")),
        ("rsync -a --delete src/ ./", None),
        ("rsync -a --delete src/ backup/", None),
        ("rsync -a --delay-updates src/ ~/", None),
        ("rsync -a --delete src/ host:/", None),
        ("setsid rm -rf ~", Some("delete_home")),
        ("pkexec --user root rm -rf /", Some("delete_root")),
        ("run0 -u root rm -rf /usr", Some("delete_system")),
        ("busybox rm -rf ~", Some("delete_home")),
        ("nice -n 19 ionice -c3 rm -rf /", Some("delete_root")),
        ("ionice -c 3 rm -rf ~", Some("delete_home")),
        ("setsid -f sleep 1", None),
    ] {
        assert_eq!(kind(command), expected, "{command}");
    }
}
