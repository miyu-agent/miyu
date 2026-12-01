#!/bin/sh
# Miyu 的安装脚本，Linux、macOS 用（施工 RL-3；施工 RL-11 改成终端版、走系统包）。Windows 用 install.ps1。
# 这个文件由 `cargo xtask install-script` 照 packaging/install/*.sh 拼出来，别手改；改那几份再拼（测试守着两边一样）。
#
#   curl -fsSL https://shorin.xyz/miyusetup | sh
#   curl -fsSL https://shorin.xyz/miyusetup | sh -s -- --prerelease      # 也算预发布
#   curl -fsSL https://shorin.xyz/miyusetup | sh -s -- --version 2026.11.0   # 装指定的一版
#   curl -fsSL https://shorin.xyz/miyusetup | sh -s -- --core            # 只装核心
#   curl -fsSL https://shorin.xyz/miyusetup | sh -s -- --home            # 不装系统包，装进家目录（没有 sudo 的机器用）
#   curl -fsSL https://shorin.xyz/miyusetup | sh -s -- --uninstall       # 卸
#
# 装的是终端版（核心加终端界面，打包施工单 v2 第一节）；要网页、托盘的到官网下载桌面版。
#
# Linux 上认出包管理器（apt、dnf、zypper、pacman）的装 Release 里的系统包（施工 RL-9），用 sudo：
#   - 先用写在这里的发版公钥核 SHA256SUMS 的签名，核不了（没有认 Ed25519 的 openssl）就停：用 root 装的东西必须核签名（D-7）；
#   - 装了桌面版（miyu-agent-desktop）的只送终端和终端版的虚包，核心由桌面版提供；桌面版不是这一版的一起换成这一版；
#   - 已经用这个脚本装在家目录的先停下，说清楚怎么办。
# 别的 Linux、macOS 和加了 --home 的装进家目录：
#   - 核签名（核不了的说一句、只核 SHA-256），核压缩包的 SHA-256，解开后跑一次新的 `miyu --version`；
#   - 压缩包第一层整个放进 ~/.local/lib/miyu/releases/<版本>/，current 指着它，顶层写 install.toml（channel = "script"，bundle 是 agent
#     或 core，`miyu upgrade` 照它自己升级）；只留当前的和上一版（版本目录的样子见 home.sh 开头）；
#   - ~/.local/bin/miyu 链到 ~/.local/lib/miyu/current/miyu；PATH 里没有 ~/.local/bin 的只说怎么加，不改 shell 的配置；
#   - Linux 上装 .miyu 包文件的类型（~/.local/share/mime/packages/miyu.xml）。不要管理员、不用 sudo。
# 数据根（~/.miyu）装、卸都不碰。
#
# 挑哪一版照发行版订阅（releases.atom，施工 UP-5，同 `miyu upgrade` 的 UP-4）：它是普通网页，不算 GitHub API 的匿名额度，
# 共用出口的机器也不会因为限流装不上。不问 GitHub API。
# 测试用的环境变量：MIYU_INSTALL_FEED（订阅的地址）、MIYU_INSTALL_BASE（下载地址的前半）、MIYU_INSTALL_TEST_KEY（<编号>:<公钥>，
# 换掉发版公钥，只给测试用自己生成的钥匙签的下载处）。
set -eu

REPO="miyu-agent/miyu"
FEED="${MIYU_INSTALL_FEED:-https://github.com/${REPO}/releases.atom}"
BASE="${MIYU_INSTALL_BASE:-https://github.com/${REPO}/releases/download}"
LIB="${HOME}/.local/lib/miyu"
BIN="${HOME}/.local/bin"
MIME="${XDG_DATA_HOME:-${HOME}/.local/share}/mime"

# 发版公钥：编号和 32 字节的 Ed25519 公钥（base64），同 crates/miyu-source/src/sign.rs 的 RELEASE（测试守着两边一样）。
KEY_ID="ca6918041857843c"
KEY="LOj3CWiaD/hcIp5yRUzy6zAGKivZDP5Dl+5O51kupYs="
if [ -n "${MIYU_INSTALL_TEST_KEY:-}" ]; then
  KEY_ID="${MIYU_INSTALL_TEST_KEY%%:*}"
  KEY="${MIYU_INSTALL_TEST_KEY#*:}"
fi

# .miyu 包文件的类型，同 packaging/mime/miyu.xml（测试守着两边一样）。
MIME_XML='<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-zstd-compressed-tar">
    <glob pattern="*.miyu" weight="80"/>
  </mime-type>
</mime-info>'

case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in
  zh*) ZH=1 ;;
  *) ZH=0 ;;
esac

# say <中文> <英文>：照语言挑一句印出来。
say() {
  if [ "${ZH}" = 1 ]; then printf '%s\n' "$1"; else printf '%s\n' "$2"; fi
}

# die <中文> <英文>：印到标准错误，退出码 1。
die() {
  if [ "${ZH}" = 1 ]; then printf 'miyu 安装：%s\n' "$1" >&2; else printf 'miyu install: %s\n' "$2" >&2; fi
  exit 1
}

usage() {
  say "用法：install.sh [--prerelease] [--version <版本>] [--core] [--home] [--uninstall]" \
      "Usage: install.sh [--prerelease] [--version <version>] [--core] [--home] [--uninstall]"
}

WANT=""
PRE=0
UNINSTALL=0
CORE=0
HOME_ONLY=0
while [ $# -gt 0 ]; do
  case "$1" in
    --prerelease) PRE=1 ;;
    --uninstall) UNINSTALL=1 ;;
    --core) CORE=1 ;;
    --home) HOME_ONLY=1 ;;
    --version)
      [ $# -ge 2 ] || die "--version 后面需要写明版本" "--version needs a version"
      WANT="$2"
      shift
      ;;
    --version=*) WANT="${1#--version=}" ;;
    -h | --help) usage; exit 0 ;;
    *) usage >&2; exit 1 ;;
  esac
  shift
done
WANT="${WANT#v}"

# 这台是哪一种：同 `cargo xtask dist` 的名字。
target() {
  os=$(uname -s)
  arch=$(uname -m)
  case "${os}-${arch}" in
    Linux-x86_64 | Linux-amd64) echo "linux-x86_64" ;;
    Linux-aarch64 | Linux-arm64) echo "linux-aarch64" ;;
    Darwin-arm64 | Darwin-aarch64) macos; echo "macos-aarch64" ;;
    *) die "没有 ${os} ${arch} 的发行包（目前有 Linux x86_64、aarch64 和 macOS Apple 芯片的发行包）" \
           "no release for ${os} ${arch} (there are Linux x86_64 and aarch64, and macOS on Apple silicon)" ;;
  esac
}

# macOS 的发行包照最低系统 12.0 编（施工 MO-6，xtask/src/dist.rs 的 MACOS_MINIMUM）：更老的系统上程序起不来，不装。版本读不出来
# 的不拦，后面照样跑一次新的 miyu --version。
macos() {
  release=$(sw_vers -productVersion 2>/dev/null || true)
  case "${release%%.*}" in
    '' | *[!0-9]*) return 0 ;;
  esac
  [ "${release%%.*}" -ge 12 ] \
    || die "需要 macOS 12 或更新的版本，这台是 macOS ${release}" "needs macOS 12 or later; this Mac runs macOS ${release}"
}

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

