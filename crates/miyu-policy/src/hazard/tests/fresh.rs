//! 同一条命令里 `mktemp` 刚建的临时路径（施工 HZ-2，2026-11-12 项目主人定）：`x=$(mktemp …)` 以后不带后缀地删 `$x` 不拦。
//! 施工 SEC-8 起说不清的目标本来就不拦，还分得出的只剩名字是 `HOME` 的：认得是刚建的不拦，认不准的（带后缀、赋值不止一条
//! `mktemp`、中间改过、跨命令）`$HOME` 照系统的家目录换，照删家目录拒。

use super::kind;

/// 项目主人撞上的那一条：写测试最常见的写法，删的是自己刚建的。
#[test]
fn the_owners_probe_directory_is_deleted_without_asking() {
    assert_eq!(
        kind(
            "tmp=$(mktemp -d /tmp/probe.XXXXXX); TMPDIR=$tmp cargo test -p miyu-policy; rm -rf $tmp"
        ),
        None
    );
}

/// 认的写法：几种 `mktemp`、几种引用、反引号、`export` 这类单独成句的赋值。
#[test]
fn the_ways_of_writing_it_that_are_recognised() {
    for command in [
        "x=$(mktemp); rm -f $x",
        "x=$(mktemp -d); rm -rf \"$x\"",
        "x=$(mktemp -d); rm -rf ${x}",
        "x=$(mktemp -d); rm -rf \"${x}\"",
        "x=$(mktemp -d); rm -r $x",
        "x=`mktemp -d`; rm -rf $x",
        "x=\"$(mktemp -d)\"; rm -rf $x",
        "x=$(mktemp -p /var/tmp); rm -rf $x",
        "x=$(mktemp -d -t probe.XXXXXX); rm -rf $x",
        "x=$(mktemp -dt probe.XXXXXX); rm -rf $x",
        "x=$(mktemp --tmpdir probe.XXXXXX); rm -rf $x",
        "x=$(mktemp --tmpdir=/var/tmp -d); rm -rf $x",
        "x=$(mktemp -u); rm -rf $x",
        "x=$(mktemp -q -d) || exit 1; rm -rf $x",
        "export x=$(mktemp -d); rm -rf $x",
        "x=$(mktemp -d) && cd $x && make; rm -rf $x",
        "x=$(mktemp -d); if [ -d \"$x\" ]; then rm -rf \"$x\"; fi",
        "x=$(mktemp -d); rm -rf $x; x=/tmp/other",
        "x=$(mktemp -d)\ncargo test\nrm -rf \"$x\"",
        // 同一条命令里先写死、后 `mktemp` 的，照后来的。
        "x=/tmp/zt; x=$(mktemp -d); rm -rf $x",
        // 不是同一个 rm 的其他目标照原规矩：普通的照旧不管。
        "x=$(mktemp -d); rm -rf $x build",
    ] {
        assert_eq!(kind(command), None, "{command}");
    }
}

/// 名字是 `HOME` 的照同一套规矩认：刚建的不拦（测试脚本常这么写），删、挪走都是。
#[test]
fn a_fresh_home_is_deleted_without_being_stopped() {
    for command in [
        "HOME=$(mktemp -d); rm -rf $HOME",
        "HOME=$(mktemp -d); rm -rf \"$HOME\"",
        "HOME=$(mktemp -d); rm -rf ${HOME}",
        "HOME=$(mktemp -d); rm -rf \"${HOME}\"",
        "export HOME=$(mktemp -d); rm -rf $HOME",
        "HOME=$(mktemp -d)\ncargo test\nrm -rf \"$HOME\"",
        "HOME=$(mktemp -d); mv $HOME /tmp/old-home",
    ] {
        assert_eq!(kind(command), None, "{command}");
    }
}

/// 规则 2～7 照 `HOME` 看：带后缀的、赋值不止一条 `mktemp` 的、不一定跑到的、中间改过的、跨命令的、别的命令替换，`$HOME`
/// 照系统的家目录换，照删家目录拒（挪走整个家目录照删数据根拒：数据根在它里面）。
#[test]
fn a_home_that_may_not_be_fresh_is_still_the_home() {
    for (command, expected) in [
        ("HOME=$(mktemp -d); rm -rf $HOME/*", "delete_home"),
        ("HOME=$(mktemp -d); rm -rf ${HOME:-/tmp/a}", "delete_home"),
        ("HOME=$(mktemp -d)/a; rm -rf $HOME", "delete_home"),
        ("HOME=$(mktemp -d; echo /); rm -rf $HOME", "delete_home"),
        ("HOME=$(pwd); rm -rf $HOME", "delete_home"),
        ("HOME=$(mktemp -d); read HOME; rm -rf $HOME", "delete_home"),
        ("HOME=$(mktemp -d); HOME+=/a; rm -rf $HOME", "delete_home"),
        ("HOME=$(mktemp -d); IFS=/; rm -rf $HOME", "delete_home"),
        (
            "HOME=$(mktemp -d); eval \"$CMD\"; rm -rf $HOME",
            "delete_home",
        ),
        (
            "if true; then HOME=$(mktemp -d); fi; rm -rf $HOME",
            "delete_home",
        ),
        ("false || HOME=$(mktemp -d); rm -rf $HOME", "delete_home"),
        ("(HOME=$(mktemp -d)); rm -rf $HOME", "delete_home"),
        ("HOME=$(mktemp -d) rm -rf $HOME", "delete_home"),
        ("rm -rf $HOME; HOME=$(mktemp -d)", "delete_home"),
        ("HOME=$(mktemp -d); sh -c 'rm -rf $HOME'", "delete_home"),
        ("HOME=$(mktemp -d); rm -rf $HOME ~", "delete_home"),
        ("HOME=$(mktemp -d); HOME=/; rm -rf $HOME", "delete_root"),
        ("HOME=$(mktemp -d); find $HOME -delete", "delete_home"),
        ("HOME=$(mktemp -d)/a; mv $HOME /tmp/x", "delete_data_root"),
    ] {
        assert_eq!(kind(command), Some(expected), "{command}");
    }
}

/// 别的名字认不准的现在都不拦（目标说不清）；写死成危险位置的照旧拒。
#[test]
fn other_names_that_may_not_be_fresh_are_not_stopped_unless_written_out() {
    for (command, expected) in [
        ("x=$(mktemp -d); rm -rf $x/*", None),
        ("x=$(mktemp -d); x=$Y; rm -rf $x", None),
        ("if true; then x=$(mktemp -d); fi; rm -rf $x", None),
        ("x=$(mktemp -d); rm -rf $(echo /)x", None),
        ("x=$(mktemp -d); x=/; rm -rf $x", Some("delete_root")),
        ("x=$(mktemp -d); x=~; rm -rf $x", Some("delete_home")),
        ("x=$(mktemp -d); rm -rf $x ~", Some("delete_home")),
    ] {
        assert_eq!(kind(command), expected, "{command}");
    }
}
