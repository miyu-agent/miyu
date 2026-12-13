#!/usr/bin/env bash
# 桌面版 dmg 的真装（施工 RL-15，.github/workflows/desktop-install-test.yml）：照用户的做法装一遍、核、删掉。只在 CI 的 macOS 机器上跑，
# 别在自己的 Mac 上跑（会往 ~/Applications 放 Miyu.app、起托盘和核心、停核心）。
#
#   bash packaging/test-desktop/macos.sh <放安装包的目录> <版本> <结果表>
#
# 1. 给 dmg 打上隔离属性（照浏览器下载的样子；gh 下载的不带），hdiutil attach，把 Miyu.app 拷进 ~/Applications（不用 sudo 写得进），卸下；
# 2. 去掉隔离属性前后各跑一次 spctl --assess，只记不判（没签名、没公证，安装文档写了放行办法）；
# 3. Contents/MacOS 下 miyu、miyu-tui、miyu-applet 的 --version 是这一版；miyu upgrade --check --format json 的 channel 是 dmg；
# 4. open -g -a 起托盘，等它的进程出来；照托盘「退出 Miyu」的做法停：结束自己起的这个托盘，再 miyu web stop、miyu core stop；
# 5. 删掉 Miyu.app。
# 托盘「安装命令行工具…」要弹管理员密码框，这里不测；先看一眼的那几种情况（已经链好、Homebrew 装了 miyu、位置被别的文件占着）
# 由托盘仓库 src/cli_link/tests.rs 的单测守着。
set -uo pipefail

DIR="$1"
VERSION="$2"
ROWS="$3"
APPS="${HOME}/Applications"
APP="${APPS}/Miyu.app"
BIN="${APP}/Contents/MacOS"

row() { printf '%s\t%s\t%s\n' "$1" "$2" "$3" >> "${ROWS}"; }
# 判一项：$1 是 0 的记 ✓，别的记 ✗。
judge() { if [ "$1" = 0 ]; then row ✓ "$2" "$3"; else row ✗ "$2" "$3"; fi; }
one_line() { tr '\n\t' '  ' | cut -c1-300; }
# 两串一样的印 0，不一样的印 1（交给 judge）。
same() { if [ "$1" = "$2" ]; then echo 0; else echo 1; fi; }

dmg=$(ls "${DIR}"/miyu-agent-desktop-"${VERSION}"-macos-aarch64.dmg 2>/dev/null | head -n 1)
if [ -z "${dmg}" ]; then
  row ✗ "找到 dmg" "${DIR} 里没有 miyu-agent-desktop-${VERSION}-macos-aarch64.dmg"
  exit 1
fi

# 1. 装
xattr -w com.apple.quarantine "0081;$(printf '%x' "$(date +%s)");miyu-desktop-test;$(uuidgen)" "${dmg}"
mnt=$(mktemp -d)
said=$(hdiutil attach "${dmg}" -nobrowse -readonly -mountpoint "${mnt}" 2>&1)
code=$?
judge "${code}" "hdiutil attach 挂上 dmg" "$(printf '%s\n' "${said}" | tail -n 1 | one_line)"
[ "${code}" = 0 ] || exit 1
mkdir -p "${APPS}"
rm -rf "${APP}"
ditto "${mnt}/Miyu.app" "${APP}"
judge $? "Miyu.app 拷进 ~/Applications" "${APP}"
hdiutil detach "${mnt}" >/dev/null 2>&1 || hdiutil detach -force "${mnt}" >/dev/null 2>&1
[ -x "${BIN}/miyu" ] || exit 1

# 2. 放行之前、之后的 spctl（只记）
if quarantine=$(xattr -p com.apple.quarantine "${APP}" 2>/dev/null); then
  row — "拷出来的 Miyu.app 带隔离属性" "${quarantine}（从带隔离属性的 dmg 拷出来就带上了）"
else
  xattr -w com.apple.quarantine "0081;$(printf '%x' "$(date +%s)");miyu-desktop-test;$(uuidgen)" "${APP}"
  row — "拷出来的 Miyu.app 带隔离属性" "拷出来没有，照浏览器下载的样子补上"
fi
row — "spctl --assess（去掉隔离属性之前）" "$(spctl --assess --type execute -vv "${APP}" 2>&1 | one_line)"
xattr -dr com.apple.quarantine "${APP}"
if xattr -p com.apple.quarantine "${APP}" >/dev/null 2>&1; then
  row ✗ "xattr -dr 去掉隔离属性" "还在"
else
  row ✓ "xattr -dr 去掉隔离属性" ""
fi
row — "spctl --assess（去掉隔离属性之后）" "$(spctl --assess --type execute -vv "${APP}" 2>&1 | one_line)"

# 3. 版本、升级
said=$("${BIN}/miyu" --version 2>&1)
judge "$(same "${said}" "miyu ${VERSION}")" "Contents/MacOS/miyu --version" "${said}"
tui_version=$(sed -n '/^\[package\]/,/^\[/s/^version = "\(.*\)"$/\1/p' "${APP}/Contents/Resources/miyu/packages/tui/package.toml")
said=$("${BIN}/miyu-tui" --version 2>&1)
case "${said}" in *"${tui_version:-__missing__}"*) code=0 ;; *) code=1 ;; esac
judge "${code}" "Contents/MacOS/miyu-tui --version" "${said}"
said=$("${BIN}/miyu-applet" --version 2>&1)
case "${said}" in "miyu-applet "[0-9]*) code=0 ;; *) code=1 ;; esac
judge "${code}" "Contents/MacOS/miyu-applet --version" "${said}"
said=$("${BIN}/miyu" upgrade --check --format json 2>&1)
channel=$(printf '%s' "${said}" | python3 -c 'import json, sys; print(json.loads(sys.stdin.read().strip().splitlines()[-1]).get("channel"))' 2>/dev/null)
judge "$(same "${channel}" dmg)" "miyu upgrade --check --format json 的 channel 是 dmg" "$(printf '%s' "${said}" | one_line)"

# 4. 托盘：起、看、停
applets() {
  local pid
  for pid in $(pgrep -x miyu-applet); do
    case "$(ps -o command= -p "${pid}")" in "${BIN}/miyu-applet"*) echo "${pid}" ;; esac
  done
}
open -g -a "${APP}"
judge $? "open -g -a 起托盘" ""
pid=""
for _ in $(seq 1 20); do
  pid=$(applets | head -n 1)
  [ -n "${pid}" ] && break
  sleep 1
done
if [ -n "${pid}" ]; then
  sleep 5
  if kill -0 "${pid}" 2>/dev/null; then
    row ✓ "托盘的进程起来了、5 秒后还在" "pid ${pid}"
  else
    row ✗ "托盘的进程起来了、5 秒后还在" "pid ${pid} 起来以后又退了"
  fi
  kill "${pid}" 2>/dev/null
  for _ in $(seq 1 10); do
    kill -0 "${pid}" 2>/dev/null || break
    sleep 1
  done
  if kill -0 "${pid}" 2>/dev/null; then
    row ✗ "停掉自己起的托盘（kill）" "pid ${pid} 10 秒后还在"
    kill -9 "${pid}" 2>/dev/null
  else
    row ✓ "停掉自己起的托盘（kill）" "pid ${pid}"
  fi
else
  row ✗ "托盘的进程起来了、5 秒后还在" "20 秒里没看到 ${BIN}/miyu-applet"
fi
row — "miyu web stop（同托盘「退出 Miyu」）" "$("${BIN}/miyu" web stop 2>&1 | one_line)"
row — "miyu core stop（同托盘「退出 Miyu」）" "$("${BIN}/miyu" core stop 2>&1 | one_line)"

# 5. 删
rm -rf "${APP}"
if [ -e "${APP}" ]; then row ✗ "删掉 Miyu.app" "还在"; else row ✓ "删掉 Miyu.app" ""; fi
exit 0
