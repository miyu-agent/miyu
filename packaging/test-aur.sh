#!/bin/sh
# 系统源 AUR 那几份的实测（施工 RL-5；施工 RL-9 改成终端版、桌面版）：在 Arch 的容器里跑（root），`cargo xtask packaging` 填好的放在 $1。
#
#   sh packaging/test-aur.sh <填好的目录> [static|install]
#
# static：每份 PKGBUILD 语法对、makepkg --printsrcinfo 出得来、namcap 只报已知的那一种（source_x86_64 里写 x86_64 的误报）。
# install：照真的发布装终端版（miyu-core、miyu-tui、miyu-agent），查：
#   - /usr/bin/miyu --version 报这一版，install.toml 写 aur；miyu upgrade 照 pacman 那一路自己升（施工 RL-17）：--check 说能自己升，
#     装着的就是最新的预发布时 --prerelease 说已是最新；
#   - 隔离的数据根里 miyu pkg list：终端 tui 是系统加装那一层（distro）、程序找得到；
#   - 再装桌面版 miyu-agent-desktop：miyu-core 被换掉（pacman 问删不删，--ask=4 答「是」），/usr/lib/miyu/miyu 归桌面版，
#     终端还在；托盘能跑、桌面文件和图标在；
#   - pacman -R 卸掉以后 /usr/lib/miyu、/usr/share/miyu、/usr/bin/miyu-applet 都没了。
set -eu

OUT="$1"
MODE="${2:-static}"

fail() {
  printf 'FAIL: %s\n' "$1" >&2
  exit 1
}

pacman -Sy --noconfirm --needed base-devel namcap python >/dev/null
id builder >/dev/null 2>&1 || useradd -m builder
rm -rf /home/builder/aur
cp -r "${OUT}/aur" /home/builder/aur
chown -R builder /home/builder/aur

for dir in /home/builder/aur/*; do
  name=$(basename "${dir}")
  bash -n "${dir}/PKGBUILD" || fail "${name}：PKGBUILD 语法不对"
  su builder -c "cd '${dir}' && makepkg --printsrcinfo > .SRCINFO" || fail "${name}：出不了 .SRCINFO"
  # 照字面滤掉那一句（里面的 $CARCH 是原文，不是变量）。
  # shellcheck disable=SC2016
  warnings=$(namcap "${dir}/PKGBUILD" | grep -v -F 'Reference to x86_64 should be changed to $CARCH' || true)
  [ -z "${warnings}" ] || fail "${name}：namcap 报了 ${warnings}"
  echo "${name}: static checks passed"
done
# 版本号是 年.月.序号（施工 VR-1，设计 59 第十节）：pacman 照数字比，候选版写成紧跟的 rc<号>，排在同号的正式版前面。
older() {
  [ "$(vercmp "$1" "$2")" = -1 ] || fail "vercmp 该说 $1 比 $2 旧"
}
older 2026.11.0rc1 2026.11.0rc2
older 2026.11.0rc2 2026.11.0rc10
older 2026.11.0rc10 2026.11.0
older 2026.11.0 2026.11.1
older 2026.11.1 2026.11.10
older 2026.9.0 2026.10.0
older 2026.11.10 2026.12.0rc1
older 2026.12.0 2027.1.0
older 0.7.4 2026.11.0rc1
echo "vercmp: year.month versions order by number"

[ "${MODE}" = install ] || exit 0

for name in miyu-core miyu-tui miyu-agent miyu-agent-desktop; do
  # 官方源里的依赖先由 root 装上（RL-5补4）：makepkg 以 builder 跑、没有 sudo，用不了 -s；用户用 paru、yay 时是它们去装。
  # 照静态那一段出的 .SRCINFO 读 depends（连同按架构写的），去掉版本条件，自家的 miyu-* 由下面的 pacman -U 装上。
  deps=$(sed -n 's/^\tdepends\(_x86_64\)\{0,1\} = //p' "/home/builder/aur/${name}/.SRCINFO" | sed 's/[<>=].*//' | grep -v '^miyu' || true)
  if [ -n "${deps}" ]; then
    # shellcheck disable=SC2086
    pacman -S --needed --noconfirm --asdeps ${deps} >/dev/null || fail "${name}：官方源里的依赖装不上：${deps}"
  fi
  su builder -c "cd /home/builder/aur/${name} && makepkg --noconfirm -d -f" || fail "${name}：makepkg 没成"
done
for name in miyu-core miyu-tui miyu-agent; do
  pacman -U --noconfirm /home/builder/aur/"${name}"/*.pkg.tar.zst || fail "${name}：装不上"
done

version=$(sed -n 's/^_version=//p' /home/builder/aur/miyu-core/PKGBUILD)
said=$(/usr/bin/miyu --version)
[ "${said}" = "miyu ${version}" ] || fail "miyu --version 报的是 ${said}"
grep -q '^channel = "aur"' /usr/lib/miyu/install.toml || fail "install.toml 不对"
# AUR 装的照 pacman 那一路自己升（施工 RL-17）：--check 的 self 是 true、command 是 miyu upgrade。
check=$(LANG=C /usr/bin/miyu upgrade --check --prerelease --format json 2>&1) || fail "miyu upgrade --check 没成：${check}"
printf '%s\n' "${check}" | grep -q '"channel":"aur"' || fail "--check 该认出 aur：${check}"
printf '%s\n' "${check}" | grep -q '"self":true' || fail "AUR 装的该能自己升：${check}"
# 装着的就是这一次发布：照预发布看，已是最新，不动包管理器。
up=$(LANG=C /usr/bin/miyu upgrade --prerelease 2>&1) || fail "miyu upgrade --prerelease 没成：${up}"
printf '%s\n' "${up}" | grep -q 'already up to date' || fail "装着的就是最新的，该说已是最新：${up}"

home=$(mktemp -d)
listed=$(MIYU_HOME="${home}" /usr/bin/miyu pkg list --format json) || fail "miyu pkg list 没成"
MIYU_HOME="${home}" /usr/bin/miyu core stop || true
printf '%s' "${listed}" | python3 -c '
import json, sys
items = {item["package"]: item for item in json.load(sys.stdin)}
item = items.get("tui")
assert item, "tui not listed"
# f 串的花括号里不写引号：外面是 sh 的单引号，里面写 \" 是 Python 看到的反斜杠，语法错（rc.6 真装红在这里）。
layer, code = item.get("layer"), item.get("code")
assert layer == "distro", f"tui layer {layer}"
assert item.get("status") != "program_missing", "tui program missing"
assert "code" not in item, f"tui code {code}"
print("distro layer ok")
' || fail "系统加装那一层不对"
rm -rf "${home}"

# 桌面版换掉 miyu-core：pacman 问删不删，--ask=4 答「是」（打包施工单 v2 第四节）。
pacman -U --noconfirm --ask=4 /home/builder/aur/miyu-agent-desktop/*.pkg.tar.zst || fail "桌面版装不上"
[ "$(pacman -Qqo /usr/lib/miyu/miyu)" = miyu-agent-desktop ] || fail "/usr/lib/miyu/miyu 该归桌面版"
# pacman -Q 也认「提供」的名字（桌面版提供 miyu-core），照包名本身查。
pacman -Q | awk '$1 == "miyu-core"' | grep -q . && fail "miyu-core 该被桌面版换掉"
pacman -Q miyu-tui miyu-agent >/dev/null || fail "终端被一起卸掉了"
[ "$(/usr/bin/miyu --version)" = "miyu ${version}" ] || fail "桌面版的 miyu 不是这一版"
[ -x /usr/bin/miyu-applet ] || fail "没有 /usr/bin/miyu-applet"
[ -f /usr/share/applications/miyu-applet.desktop ] || fail "没有桌面文件"
[ -f /usr/share/icons/hicolor/128x128/apps/miyu-applet.png ] || fail "没有图标"
pacman -R --noconfirm miyu-agent miyu-tui miyu-agent-desktop
[ ! -e /usr/lib/miyu ] || fail "/usr/lib/miyu 还在"
[ ! -e /usr/share/miyu ] || fail "/usr/share/miyu 还在"
[ ! -e /usr/bin/miyu-applet ] || fail "/usr/bin/miyu-applet 还在"
echo "aur: all install checks passed"
