#!/bin/sh
# Release 里的 deb、rpm、pacman 包装一遍（施工 RL-9，打包施工单 v2 第四节「先装哪个都只剩一份核心」）：在干净的容器里（root）跑，别在自己的机器上跑。
#
#   sh packaging/linux/test-packages.sh <apt|dnf|zypper|pacman> <这一版的包目录> <下一版的包目录> <版本>
#
# 几种装法各走一遍，每一步都查 /usr/lib/miyu/miyu 只归一个包、归的是该归的那个：
#   1. 终端版（miyu-core、miyu-tui、miyu-agent）：miyu --version 报这一版，核心、终端的程序 ldd 不缺库；
#   2. 再装桌面版：miyu-core 被换掉，终端、虚包还在（依赖由桌面版带版本的「提供」满足）；托盘 --version 报这一版，托盘、网页 ldd 不缺库；
#   3. 全卸掉以后 /usr/lib/miyu、/usr/share/miyu 都没了；
#   4. 先装桌面版，再装终端（只送 miyu-tui、miyu-agent，同安装脚本的做法）：核心还是桌面版那一份；
#   5. 只装核心；
#   6. 终端版升级到下一版（同一批文件、包的版本后面加 .1）：三个包的版本都换了。
# pacman 遇到互斥会问「删掉 miyu-core 吗」，--noconfirm 答的是默认的「不」：照用户平常的 --noconfirm 先试一次，印出结果留证据，
# 再用 --ask=4（遇到互斥的包答「是」）装。
set -eu

KIND="$1"
PKGS="$2"
NEXT="$3"
VERSION="$4"

fail() {
  printf 'FAIL: %s\n' "$1" >&2
  exit 1
}

case "$(uname -m)" in
  x86_64) arch=x86_64 ;;
  aarch64 | arm64) arch=aarch64 ;;
  *) fail "不认识的架构 $(uname -m)" ;;
esac
case "${KIND}" in
  apt) ext=deb ;;
  dnf | zypper) ext=rpm ;;
  pacman) ext=pkg.tar.zst ;;
  *) fail "不认识的装法 ${KIND}" ;;
esac

# <目录> <包名>：那个包的文件。版本段照包自己的版本（终端、网页独立发版时和核心不同，施工 IR-3），只认数字开头的，
# miyu-agent 不会配上 miyu-agent-desktop；正好一个才算找到。
file() {
  suffix="${arch}"
  [ "$2" = miyu-agent ] && suffix=any
  wanted="$2"
  # shellcheck disable=SC2046
  set -- $(ls "$1/$2"-[0-9]*-linux-"${suffix}.${ext}" 2>/dev/null)
  if [ "$#" -ne 1 ]; then
    printf 'FAIL: 该有正好一个 %s-<版本>-linux-%s.%s，有 %s 个\n' "${wanted}" "${suffix}" "${ext}" "$#" >&2
    return 1
  fi
  printf '%s' "$1"
}

prepare() {
  case "${KIND}" in
    apt) apt-get update -qq ;;
    dnf) dnf -y -q makecache ;;
    zypper) zypper --non-interactive refresh >/dev/null ;;
    pacman) pacman -Sy --noconfirm >/dev/null ;;
  esac
}

# <目录> <包名>…：从这个目录装这几个包。
add() {
  dir="$1"
  shift
  files=""
  for name in "$@"; do
    one=$(file "${dir}" "${name}") || fail "找不到 ${name} 的包"
    files="${files} ${one}"
  done
  # shellcheck disable=SC2086
  case "${KIND}" in
    apt) apt-get install -y -q ${files} ;;
    dnf) dnf install -y -q ${files} ;;
    zypper) zypper --non-interactive install --allow-unsigned-rpm ${files} ;;
    pacman)
      if ! pacman -U --noconfirm ${files} >/tmp/plain.log 2>&1; then
        echo "pacman -U --noconfirm 没装上（遇到互斥默认答「不」），照 --ask=4 再装："
        cat /tmp/plain.log
        pacman -U --noconfirm --ask=4 ${files}
      fi
      ;;
  esac || fail "装不上：$*"
}

# <包名>…：卸掉还装着的这几个。
remove() {
  names=""
  for name in "$@"; do
    installed "${name}" && names="${names} ${name}"
  done
  [ -n "${names}" ] || return 0
  # shellcheck disable=SC2086
  case "${KIND}" in
    apt) apt-get purge -y -q ${names} ;;
    dnf) dnf remove -y -q ${names} ;;
    zypper) zypper --non-interactive remove ${names} ;;
    pacman) pacman -R --noconfirm ${names} ;;
  esac || fail "卸不掉：${names}"
}

installed() {
  case "${KIND}" in
    apt) dpkg-query -W -f '${Status}' "$1" 2>/dev/null | grep -q 'install ok installed' ;;
    dnf | zypper) rpm -q "$1" >/dev/null 2>&1 ;;
    # pacman -Q 认「提供」的名字（桌面版提供 miyu-core），照包名本身比。
    pacman) pacman -Qq | grep -qx "$1" ;;
  esac
}

version_of() {
  case "${KIND}" in
    apt) dpkg-query -W -f '${Version}' "$1" ;;
    dnf | zypper) rpm -q --qf '%{VERSION}-%{RELEASE}' "$1" ;;
    pacman) pacman -Q "$1" | cut -d' ' -f2 ;;
  esac
}

owner() {
  case "${KIND}" in
    apt) dpkg -S "$1" | cut -d: -f1 | tr '\n' ' ' | sed 's/ $//' ;;
    dnf | zypper) rpm -qf --qf '%{NAME}\n' "$1" | tr '\n' ' ' | sed 's/ $//' ;;
    pacman) pacman -Qqo "$1" | tr '\n' ' ' | sed 's/ $//' ;;
  esac
}

# <该归的包>：核心只有一份，归它。
one_core() {
  got=$(owner /usr/lib/miyu/miyu)
  [ "${got}" = "$1" ] || fail "/usr/lib/miyu/miyu 该只归 $1，归的是「${got}」"
  said=$(/usr/bin/miyu --version)
  [ "${said}" = "miyu ${VERSION}" ] || fail "miyu --version 报的是 ${said}"
  echo "core: one copy, owned by $1"
}

# <程序>…：ldd 不缺库。
linked() {
  for program in "$@"; do
    [ -x "${program}" ] || fail "没有 ${program}"
    missing=$(ldd "${program}" | grep 'not found' || true)
    [ -z "${missing}" ] || fail "${program} 缺库：${missing}"
  done
}

all="miyu-agent miyu-tui miyu-agent-desktop miyu-applet miyu-webui miyu-core"
gone() {
  remove ${all}
  [ ! -e /usr/lib/miyu ] || fail "/usr/lib/miyu 还在"
  [ ! -e /usr/share/miyu ] || fail "/usr/share/miyu 还在"
  [ ! -e /usr/bin/miyu-applet ] || fail "/usr/bin/miyu-applet 还在"
}

prepare

echo "== 1. terminal"
add "${PKGS}" miyu-core miyu-tui miyu-agent
one_core miyu-core
linked /usr/lib/miyu/miyu /usr/share/miyu/packages/tui/bin/miyu-tui

echo "== 2. desktop over the terminal"
add "${PKGS}" miyu-agent-desktop
one_core miyu-agent-desktop
installed miyu-core && fail "miyu-core 该被桌面版换掉"
installed miyu-tui || fail "终端被一起卸掉了"
installed miyu-agent || fail "终端版的虚包被一起卸掉了"
said=$(/usr/bin/miyu-applet --version)
case "${said}" in
  "miyu-applet "[0-9]*) ;;
  *) fail "miyu-applet --version 报的是 ${said}" ;;
esac
linked /usr/bin/miyu-applet /usr/share/miyu/packages/webui/bin/miyu-web
[ -f /usr/share/applications/miyu-applet.desktop ] || fail "没有桌面文件"

echo "== 3. remove everything"
gone

echo "== 4. desktop first, then the terminal without the core"
add "${PKGS}" miyu-agent-desktop
add "${PKGS}" miyu-tui miyu-agent
one_core miyu-agent-desktop
installed miyu-core && fail "不该装上 miyu-core"
gone

echo "== 5. core only"
add "${PKGS}" miyu-core
one_core miyu-core
gone

echo "== 6. upgrade the terminal to the next build"
add "${PKGS}" miyu-core miyu-tui miyu-agent
before=""
for name in miyu-core miyu-tui miyu-agent; do before="${before} ${name}=$(version_of "${name}")"; done
add "${NEXT}" miyu-core miyu-tui miyu-agent
for name in miyu-core miyu-tui miyu-agent; do
  # shellcheck disable=SC2086
  was=$(printf '%s\n' ${before} | sed -n "s/^${name}=//p")
  now=$(version_of "${name}")
  [ "${now}" != "${was}" ] || fail "${name} 没升上去（还是 ${now}）"
  echo "${name}: ${was} -> ${now}"
done
one_core miyu-core
gone
echo "${KIND} ${arch}: all package checks passed"
