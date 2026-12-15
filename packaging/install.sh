#!/bin/sh
# Miyu 的安装脚本，Linux、macOS 用（施工 RL-3；施工 RL-11 改成终端版、走系统包）。Windows 用 install.ps1。
# 这个文件由 `cargo xtask install-script` 照 packaging/install/*.sh 拼出来，别手改；改那几份再拼（测试守着两边一样）。
# 屏幕上的样子（分步打勾，施工 RL-19）见 ui.sh 开头。
#
#   curl -fsSL https://shorin.xyz/miyusetup | sh
#   curl -fsSL https://shorin.xyz/miyusetup | sh -s -- --prerelease      # 也算预发布
#   curl -fsSL https://shorin.xyz/miyusetup | sh -s -- --version 2026.12.0   # 装指定的一版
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


# 呈现（施工 RL-19，主人 2026-12-01 在两个样子里选了「分步打勾」，install.ps1 同一个样子）：
#   - 开头一行加粗的标题；每一步做完印一行「✓ 步骤名  说明」，没做全的（核不了签名）印「! 」；
#   - 装上的印「✓ Miyu <版本> 安装成功」和开始使用、开机启动、升级、卸载的命令，要你自己处理的（PATH）在下面印黄色的「! 」；
#   - 出错印「✗ <哪一步>失败：<为什么>」到标准错误。包管理器这些命令自己的输出不上屏幕，全进日志 ${LOG}（main.sh 建），失败时印
#     最后 10 行和日志在哪；装上的删掉日志。sudo 要问密码的那一下照旧在终端上问（system.sh 的 root_ready）。
# 标准输出、标准错误各自是终端、没设 NO_COLOR 的才带颜色转义。

ESC=$(printf '\033')
OUT_COLOR=0
ERR_COLOR=0
if [ -z "${NO_COLOR:-}" ]; then
  if [ -t 1 ]; then OUT_COLOR=1; fi
  if [ -t 2 ]; then ERR_COLOR=1; fi
fi
# 步骤名后面的说明对齐到哪一列，从步骤名的第一格数起（中文一个字占两格）。
COL=15
if [ "${ZH}" = 0 ]; then COL=25; fi
# 出错时说哪一步失败：main.sh 照装、卸设好，每一步开头 step 换掉。
STEP_ZH=安装
STEP_EN=Install
LOG=""
NOTED=0
# die 在「✗」那一行下面接着印的说明和命令（advise、advise_run 攒的）。
ADVICE=""

# pick <中文> <英文>：照语言挑一句，不换行。
pick() {
  if [ "${ZH}" = 1 ]; then printf '%s' "$1"; else printf '%s' "$2"; fi
}

# say <中文> <英文>：照语言挑一句印出来。
say() {
  printf '%s\n' "$(pick "$1" "$2")"
}

# paint <1 或 0> <SGR 编号> <字>：开着颜色的包上转义。
paint() {
  if [ "$1" = 1 ]; then printf '%s[%sm%s%s[0m' "${ESC}" "$2" "$3" "${ESC}"; else printf '%s' "$3"; fi
}

# 一段字占几格：ASCII 一格，中文和全角标点（UTF-8 三个字节）两格。数不带续字节的字节就是字数，不依赖 locale。
width() {
  bytes=$(printf '%s' "$1" | wc -c | tr -d ' ')
  chars=$(printf '%s' "$1" | LC_ALL=C tr -d '\200-\277' | wc -c | tr -d ' ')
  echo $((chars + (bytes - chars) / 2))
}

# aligned <名字> [<说明>]：名字补齐到 ${COL} 格再接说明；没有说明的只印名字。
aligned() {
  if [ -n "${2:-}" ]; then
    pad=$((COL - $(width "$1")))
    [ "${pad}" -ge 1 ] || pad=1
    printf "%s%${pad}s%s" "$1" '' "$2"
  else
    printf '%s' "$1"
  fi
}

# title：开头那一行。
title() {
  printf '%s\n\n' "$(paint "${OUT_COLOR}" 1 "$(pick 'Miyu 安装程序' 'Miyu installer')")"
}

# step <中文> <英文>：开始做哪一步（出错时说它失败）。
step() {
  STEP_ZH="$1"
  STEP_EN="$2"
}

# done_step <步骤名> [<说明>]：这一步做完了。
done_step() {
  printf '  %s %s\n' "$(paint "${OUT_COLOR}" 32 '✓')" "$(aligned "$1" "${2:-}")"
}

# partly <步骤名> <说明>：这一步做了，但没做全（黄色的 !）。
partly() {
  printf '  %s %s\n' "$(paint "${OUT_COLOR}" 33 '!')" "$(aligned "$1" "$2")"
}

# hint <名字> <命令>：成功那一块下面的一行命令。
hint() {
  printf '  %s\n' "$(aligned "$1" "$2")"
}

# notice <一句> [<命令或者要加的那一行>]…：要你知道、自己处理的，印在成功那一块下面，后面每一条命令一行、比那一句多缩进两格；
# 第一条前面空一行。
notice() {
  if [ "${NOTED}" = 0 ]; then
    echo
    NOTED=1
  fi
  printf '  %s %s\n' "$(paint "${OUT_COLOR}" 33 '!')" "$1"
  shift
  for each in "$@"; do printf '      %s\n' "${each}"; done
}

# setup_command [<参数>]…：运行这个安装脚本的完整命令，照 README 里的写法，能直接复制运行。
setup_command() {
  if [ $# = 0 ]; then
    printf '%s' "curl -fsSL https://shorin.xyz/miyusetup | sh"
  else
    printf '%s' "curl -fsSL https://shorin.xyz/miyusetup | sh -s -- $*"
  fi
}

# again [<参数>]…：照这一次的参数（--prerelease、--version、--core、--home）再加上这几个，重新运行的完整命令。
again() {
  given=""
  if [ "${PRE}" = 1 ]; then given="${given} --prerelease"; fi
  if [ -n "${WANT}" ]; then given="${given} --version ${WANT}"; fi
  if [ "${CORE}" = 1 ]; then given="${given} --core"; fi
  if [ "${HOME_ONLY}" = 1 ]; then given="${given} --home"; fi
  # shellcheck disable=SC2086
  setup_command ${given} "$@"
}

# advise <中文> <英文>：die 在「✗」那一行下面接着印的一句（怎么办）。
advise() {
  ADVICE="${ADVICE}    $(pick "$1" "$2")
"
}

# advise_run <命令>：接着印一条能直接复制运行的命令，比上一句多缩进两格。
advise_run() {
  ADVICE="${ADVICE}      $1
"
}

# finished <版本>：装上了，印成功那一块。
finished() {
  printf '\n%s %s\n\n' "$(paint "${OUT_COLOR}" 32 '✓')" "$(pick "Miyu $1 安装成功" "Miyu $1 installed")"
  hint "$(pick 开始使用 'Get started')" "miyu"
  hint "$(pick 登录时自动启动 'Start at login')" "miyu service enable"
  hint "$(pick 升级 Upgrade)" "miyu upgrade"
  hint "$(pick 卸载 Uninstall)" "$(setup_command --uninstall)"
}

# last_line <记号 ok 或 warn> <中文> <英文>：最后一行（不缩进）。
last_line() {
  mark=$(paint "${OUT_COLOR}" 32 '✓')
  [ "$1" = ok ] || mark=$(paint "${OUT_COLOR}" 33 '!')
  printf '\n%s %s\n' "${mark}" "$(pick "$2" "$3")"
}

# die <中文> <英文>：印「✗ <这一步>失败：…」到标准错误，接着印 advise 攒下的怎么办和命令；日志里有东西的再印最后 10 行和日志
# 在哪；退出码 1。
die() {
  printf '  %s %s\n' "$(paint "${ERR_COLOR}" 31 '✗')" "$(pick "${STEP_ZH}失败：$1" "${STEP_EN} failed: $2")" >&2
  if [ -n "${ADVICE}" ]; then printf '%s' "${ADVICE}" >&2; fi
  if [ -n "${LOG}" ] && [ -s "${LOG}" ]; then
    tail -n 10 "${LOG}" | sed 's/^/    /' >&2
    printf '    %s%s\n' "$(pick '完整日志：' 'Full log: ')" "${LOG}" >&2
  fi
  exit 1
}

# logged <命令>…：跑一个命令，它的输出全进日志（先记一行跑的是什么）；交回它的退出码。
logged() {
  printf '$ %s\n' "$*" >> "${LOG}"
  "$@" >> "${LOG}" 2>&1
}

# tilde <路径>：家目录下的写成 ~/…。
tilde() {
  case "$1" in
    "${HOME}"/*) printf '~%s' "${1#"${HOME}"}" ;;
    *) printf '%s' "$1" ;;
  esac
}

# listed <名字>…：照语言用「、」或「, 」连起来。
listed() {
  sep=$(pick '、' ', ')
  out=""
  for each in "$@"; do
    if [ -n "${out}" ]; then out="${out}${sep}${each}"; else out="${each}"; fi
  done
  printf '%s' "${out}"
}

# size <文件>…：几个文件加起来多大，「28.2 MB」这样。
size() {
  total=0
  for each in "$@"; do
    total=$((total + $(wc -c < "${each}" | tr -d ' ')))
  done
  awk -v b="${total}" 'BEGIN { printf "%.1f MB", b / 1048576 }'
}

# finish <退出码>：退出时清暂存；装、卸成了的、日志是空的删日志，失败的留着（die 已经印了在哪）。
finish() {
  if [ -n "${WORK:-}" ]; then rm -rf "${WORK}"; fi
  if [ -n "${LOG}" ] && { [ "$1" = 0 ] || [ ! -s "${LOG}" ]; }; then rm -f "${LOG}"; fi
}

usage() {
  say "用法：install.sh [--prerelease] [--version <版本>] [--core] [--home] [--uninstall]" \
      "Usage: install.sh [--prerelease] [--version <version>] [--core] [--home] [--uninstall]"
}

# 标准输入是订阅，印出每个 entry 的标签，照订阅的先后，一行一个（同 crates/miyu-cli/src/upgrade/feed.rs）：只认每个 <entry>
# 里第一个 href 带 /releases/tag/ 的 <link>。正文 <content> 是转义过的网页，里面的 <、" 写成了 &lt;、&quot;，不会被认成链接。
# 没有 <feed、没有 </feed> 的（网页、空的、读到一半的）不是订阅，退出码 3。不用 jq、不用 XML 的工具：mawk、macOS 的 awk 都认。
feed_tags() {
  awk '
    { text = text $0 "\n" }
    END {
      if (index(text, "<feed") == 0 || index(text, "</feed>") == 0) exit 3
      rest = text
      while ((at = index(rest, "<entry")) > 0) {
        after = substr(rest, at + 6, 1)
        rest = substr(rest, at + 6)
        # <entries 这样的别的元素不算。
        if (after != ">" && after != " " && after != "\t" && after != "\r" && after != "\n") continue
        stop = index(rest, "</entry>")
        if (stop == 0) stop = length(rest) + 1
        entry = substr(rest, 1, stop - 1)
        rest = substr(rest, stop)
        while ((at = index(entry, "<link")) > 0) {
          entry = substr(entry, at)
          gt = index(entry, ">")
          if (gt == 0) gt = length(entry) + 1
          link = substr(entry, 1, gt - 1)
          entry = substr(entry, gt)
          start = index(link, "href=\"")
          if (start == 0) continue
          href = substr(link, start + 6)
          quote = index(href, "\"")
          if (quote == 0) continue
          href = substr(href, 1, quote - 1)
          start = index(href, "/releases/tag/")
          if (start == 0) continue
          tag = substr(href, start + 14)
          if (tag != "" && index(tag, "/") == 0) { print tag; break }
        }
      }
    }
  '
}

# 标准输入是标签，印出能算的，新的在前，一行一个（同 crates/miyu-cli/src/upgrade/plan.rs 的 candidates）。$1 是 stable（只要
# 正式版）或 any（预发布也算）。
#   - 只认现在的版本号 v<年>.<月>.<第几版>，可以接 -<预发布>（设计 59）：仓库里还留着旧版 Miyu 的发行版（v0.7.x）和早先演练的
#     v0.0.0，它们的包不是这个脚本装得了的，一律跳过（施工 WD-8）。
#   - 订阅里没有「预发布」的标记，照标签认：带 - 的（v2026.11.0-rc.1）是预发布。
#   - 照版本号排（semver）：数字逐段比；带预发布的排在同号正式版前面；预发布逐段比，都是数字的照数字（rc.10 在 rc.9 后面），
#     数字排在字前面，前面都一样的段少的在前。办法是给每个标签拼一个按字节排就对的键，再 sort。同一个版本只算一次。
candidates() {
  awk -v want="$1" '
    function pad(digits) {
      while (length(digits) < 20) digits = "0" digits
      return digits
    }
    /^v[0-9][0-9][0-9][0-9]\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+(\.[0-9A-Za-z]+)*)?$/ {
      version = substr($0, 2)
      dash = index(version, "-")
      if (dash > 0) {
        core = substr(version, 1, dash - 1)
        pre = substr(version, dash + 1)
      } else {
        core = version
        pre = ""
      }
      if (pre != "" && want != "any") next
      split(core, number, ".")
      key = pad(number[1]) "." pad(number[2]) "." pad(number[3])
      if (pre == "") {
        # 正式版的 ~ 排在预发布的 - 后面。
        key = key "~"
      } else {
        key = key "-"
        count = split(pre, field, ".")
        # 每段后面跟一个 !（比数字、字母都小），段少的就排在前面。
        for (i = 1; i <= count; i++) {
          if (field[i] ~ /^[0-9]+$/) key = key "0" pad(field[i]) "!"
          else key = key "1" field[i] "!"
        }
      }
      print key " " $0
    }
  ' | LC_ALL=C sort -r | awk '$1 != last { print $2 } { last = $1 }'
}

# 挑一个能装的发布，印出它的标签，它的 SHA256SUMS 留在 ${WORK}/SHA256SUMS；都不成的什么都不印。$1 同 candidates。
# 同 miyu upgrade（crates/miyu-cli/src/upgrade/flow.rs 的 usable，施工 UP-4）：读订阅，下载地址照标签拼，从新到旧一个一个试，
# SHA256SUMS 回 404 的（作废的 rc.3 那样：订阅里有、没传包）跳过、接着试更旧的；回别的错的停下。
find_release() {
  code=$(curl -sS -L -o "${WORK}/releases.atom" -w '%{http_code}' "${FEED}" 2>> "${LOG}") \
    || die "无法连接 GitHub（${FEED}）" "can't reach GitHub (${FEED})"
  [ "${code}" = 200 ] || die "GitHub 返回 HTTP ${code}（${FEED}）" "GitHub answered ${code} (${FEED})"
  feed_tags < "${WORK}/releases.atom" > "${WORK}/tags" \
    || die "无法读取发行版列表：${FEED} 返回的不是 Atom 订阅，检查网络或代理后重试" \
           "can't read the release list: ${FEED} isn't an Atom feed; check your network or proxy and try again"
  candidates "$1" < "${WORK}/tags" > "${WORK}/candidates"
  while read -r tag; do
    url="${BASE}/${tag}/SHA256SUMS"
    code=$(curl -sS -L -o "${WORK}/SHA256SUMS" -w '%{http_code}' "${url}" < /dev/null 2>> "${LOG}") \
      || die "无法连接 GitHub（${url}）" "can't reach GitHub (${url})"
    case "${code}" in
      200) printf '%s\n' "${tag}"; return 0 ;;
      404) ;;
      *) die "GitHub 返回 HTTP ${code}（${url}）" "GitHub answered ${code} (${url})" ;;
    esac
  done < "${WORK}/candidates"
  rm -f "${WORK}/SHA256SUMS"
}

# 下载 $1 到 $2；不成的停。curl 的报错进日志（die 印出来）。
fetch() {
  curl -fsSL -o "$2" "$1" 2>> "${LOG}" || die "无法下载 $1" "can't download $1"
}

# 下载大文件（压缩包、系统包）$1 到 $2：标准错误是终端的显示 curl 的进度条，下完擦掉那一行；不是终端的（被管道接走、写进文件）
# 同 fetch。
download() {
  if [ -t 2 ] && [ "${TERM:-dumb}" != dumb ]; then
    curl -fL --progress-bar -o "$2" "$1" || die "无法下载 $1" "can't download $1"
    # 进度条下完换一行：回到它那一行、清掉。
    printf '%s[1A%s[2K' "${ESC}" "${ESC}" >&2
  else
    fetch "$1" "$2"
  fi
}

# 照写在这里的公钥核 SHA256SUMS 的签名。核得了却核不过的停；这台的 openssl 不认 Ed25519 的：$3 是 strict（用 root 装系统包，D-7）
# 的停下、说先装 openssl，别的接着装。核过的 SIGNED=1；没核的 SIGNED=0、UNSIGNED 是为什么，「核对」那一步印出来（checked）。
verify_signature() {
  sums="$1"
  sig="$2"
  strict="${3:-}"
  key_of_sig=$(tr ',' '\n' < "${sig}" | sed -n 's/.*"key"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)
  [ "${key_of_sig}" = "${KEY_ID}" ] \
    || die "SHA256SUMS 的签名来自其他密钥（${key_of_sig}），不安装" "SHA256SUMS is signed by another key (${key_of_sig}); not installing"
  if ! command -v openssl >/dev/null 2>&1; then
    [ "${strict}" != strict ] || unverifiable
    SIGNED=0
    UNSIGNED=$(pick "没有核对签名（这台机器没有 openssl），只核对了 SHA-256" "signature not checked (no openssl here); checked SHA-256 only")
    return 0
  fi
  pem="${WORK}/release.pem"
  {
    echo "-----BEGIN PUBLIC KEY-----"
    # Ed25519 公钥的 DER 前缀（RFC 8410）加上 32 字节的公钥。
    { printf '\060\052\060\005\006\003\053\145\160\003\041\000'; printf '%s' "${KEY}" | openssl base64 -d -A; } | openssl base64 -A
    echo
    echo "-----END PUBLIC KEY-----"
  } > "${pem}"
  tr ',' '\n' < "${sig}" | sed -n 's/.*"signature"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1 \
    | openssl base64 -d -A > "${WORK}/sums.sig"
  # 认不认 Ed25519：读得了这把公钥、pkeyutl 有 -rawin（OpenSSL 3 起）。macOS 自带的 LibreSSL 两样都不行。
  if ! openssl pkey -pubin -in "${pem}" -noout >/dev/null 2>&1 \
    || ! openssl pkeyutl -help 2>&1 | grep -q -- '-rawin'; then
    [ "${strict}" != strict ] || unverifiable
    SIGNED=0
    UNSIGNED=$(pick "没有核对签名（这台机器的 openssl 不支持 Ed25519，不是签名有问题），只核对了 SHA-256" \
                    "signature not checked (this machine's openssl doesn't support Ed25519; the signature isn't broken); checked SHA-256 only")
    return 0
  fi
  openssl pkeyutl -verify -pubin -inkey "${pem}" -rawin -in "${sums}" -sigfile "${WORK}/sums.sig" >/dev/null 2>&1 \
    || die "SHA256SUMS 的签名核对失败，不安装" "the signature on SHA256SUMS doesn't match; not installing"
  SIGNED=1
}

# 「核对」那一步做完：核过签名的打勾；没核的印「!」、为什么和怎么自己核。
checked() {
  if [ "${SIGNED}" = 1 ]; then
    done_step "$(pick 核对签名和哈希 'Check signature and hash')"
  else
    partly "$(pick 核对哈希 'Check hash')" "${UNSIGNED}"
    printf '    %s\n' "$(pick "如果要核对签名，运行：gh attestation verify <文件> -R ${REPO}" "To check the signature: gh attestation verify <file> -R ${REPO}")"
  fi
}

# 「找版本」那一步做完：$1 是挑中的版本。
found() {
  if [ -n "${WANT}" ]; then
    done_step "$(pick 找到指定版本 'Find given version')" "$1"
  else
    done_step "$(pick 找到最新版本 'Find latest version')" "$1"
  fi
}


# 装系统包时核不了签名：停下（D-7，主人 2026-11-30 定）。
unverifiable() {
  advise "先安装 openssl（OpenSSL 3），再重新运行：" "Install openssl (OpenSSL 3), then run again:"
  advise_run "$(again)"
  advise "或者装进家目录（只核对 SHA-256）：" "Or install into your home folder (SHA-256 only):"
  advise_run "$(again --home)"
  die "用 sudo 安装系统包之前必须核对 SHA256SUMS 的签名，这台机器没有支持 Ed25519 的 openssl" \
      "the signature on SHA256SUMS must be checked before installing system packages with sudo, and this machine has no openssl that supports Ed25519"
}

# 照 --version、--prerelease 挑一版，印出标签；它的 SHA256SUMS 留在 ${WORK}/SHA256SUMS。
choose_release() {
  if [ -n "${WANT}" ]; then
    # 指定了版本的不读订阅。
    fetch "${BASE}/v${WANT}/SHA256SUMS" "${WORK}/SHA256SUMS"
    printf 'v%s\n' "${WANT}"
  elif [ "${PRE}" = 1 ]; then
    tag=$(find_release any) || exit 1
    [ -n "${tag}" ] || die "未找到可用的发行版" "no release found"
    printf '%s\n' "${tag}"
  else
    tag=$(find_release stable) || exit 1
    if [ -z "${tag}" ]; then
      # 订阅里有预发布的提示加 --prerelease（同 plan::has_pre）。
      if candidates any < "${WORK}/tags" | grep -q -- '-'; then
        advise "如果要安装预发布版，运行：" "To install a pre-release, run:"
        advise_run "$(again --prerelease)"
        die "还没有正式版" "no stable release yet"
      fi
      die "未找到可用的发行版" "no release found"
    fi
    printf '%s\n' "${tag}"
  fi
}

# 照 ${WORK}/SHA256SUMS 核下载好的 $1（文件名 $2）的 SHA-256；清单里没有、对不上的停。
checksum() {
  want=$(awk -v f="$2" '$2 == f || $2 == "*" f { print $1 }' "${WORK}/SHA256SUMS")
  [ -n "${want}" ] || die "SHA256SUMS 里没有 $2" "$2 isn't listed in SHA256SUMS"
  got=$(sha256 "$1")
  [ "${got}" = "${want}" ] || die "$2 的 SHA-256 和清单不一致，不安装" "the SHA-256 of $2 doesn't match; not installing"
}

# 家目录那一份（施工 RL-3；施工 RL-11 起 Linux 上认出包管理器的不走这里，加了 --home 的照旧）。
#
# 版本目录（2026-11-30 主人定，照 Codex 独立安装的样子，`miyu upgrade` 的换法由 UP-8 照同一份布局做）：
#   ~/.local/lib/miyu/releases/<版本>/   压缩包第一层整份放进去，resources/ 在里面
#   ~/.local/lib/miyu/current            相对链接，指向 releases/<版本>
#   ~/.local/lib/miyu/install.toml       装法，在顶层，不进 releases
#   ~/.local/bin/miyu                    指向 ~/.local/lib/miyu/current/miyu
# 只留两份：当前的和上一版。rc.5 以前平铺在 ~/.local/lib/miyu 下的旧布局，装的时候先清掉（发版前不做旧兼容）。

# 家目录里装着的那一份的 miyu（新布局的 current/miyu，旧布局的 miyu）；没装的什么都不印。
home_miyu() {
  if [ -x "${LIB}/current/miyu" ]; then
    printf '%s\n' "${LIB}/current/miyu"
  elif [ -x "${LIB}/miyu" ]; then
    printf '%s\n' "${LIB}/miyu"
  fi
}

# 停下家目录里那一份的服务和核心（卸载、清旧布局以前），印一行；没装的什么都不印。两样的输出进日志。
stop_home() {
  miyu=$(home_miyu)
  [ -n "${miyu}" ] || return 0
  label=$(pick 停止服务和核心 'Stop service and core')
  stopped=1
  if ! logged "${miyu}" service disable; then
    stopped=0
    partly "${label}" "$(pick "无法移除开机启动的服务，继续（之后不能再运行 miyu service disable，需要按 packaging/README.md 手动删除）" \
                              "couldn't remove the startup service; going on (remove it by hand as in packaging/README.md)")"
  fi
  if ! logged "${miyu}" core stop; then
    stopped=0
    partly "${label}" "$(pick "无法停止核心，继续" "couldn't stop the core; going on")"
  fi
  if [ "${stopped}" = 1 ]; then done_step "${label}"; fi
}

# 入口链接 ~/.local/bin/miyu 是不是这个脚本放的（指向新布局或者旧布局）。
our_link() {
  [ -L "${BIN}/miyu" ] || return 1
  case "$(readlink "${BIN}/miyu")" in
    "${LIB}/current/miyu" | "${LIB}/miyu") return 0 ;;
  esac
  return 1
}

# 卸：先停服务、停核心，再删整个安装目录、入口链接、文件类型。数据根不碰。
uninstall_home() {
  if [ ! -e "${LIB}" ]; then
    printf '%s %s\n' "$(paint "${OUT_COLOR}" 33 '!')" "$(pick "未安装 Miyu（$(tilde "${LIB}") 不存在）" "Not installed ($(tilde "${LIB}") doesn't exist)")"
    exit 0
  fi
  grep -q '^channel = "script"' "${LIB}/install.toml" 2>/dev/null \
    || die "${LIB} 不是这个脚本安装的（没有 install.toml），没有修改它" \
           "${LIB} wasn't installed by this script (no install.toml); leaving it alone"
  step 停止服务和核心 "Stopping the service and core"
  stop_home
  step 删除 Removal
  if our_link; then
    rm -f "${BIN}/miyu"
  fi
  rm -rf "${LIB}"
  if [ -f "${MIME}/packages/miyu.xml" ]; then
    rm -f "${MIME}/packages/miyu.xml"
    if command -v update-mime-database >/dev/null 2>&1; then
      logged update-mime-database "${MIME}" || true
    fi
  fi
  done_step "$(pick 删除 Remove)" "$(tilde "${LIB}")"
  kept_data
  last_line ok "已卸载 Miyu" "Miyu is uninstalled"
}

# 卸完说数据根还在（装、卸都不碰它）。
kept_data() {
  done_step "$(pick 保留数据 'Keep data')" "$(pick "$(tilde "${MIYU_HOME:-${HOME}/.miyu}")（如果不再需要，可以自行删除）" \
                                                    "$(tilde "${MIYU_HOME:-${HOME}/.miyu}") (delete it yourself if you don't need it)")"
}

# 现在 current 指的版本（releases/<版本> 的 <版本>）；没有的什么都不印。
current_version() {
  [ -L "${LIB}/current" ] || return 0
  target=$(readlink "${LIB}/current")
  printf '%s\n' "${target#releases/}"
}

# releases/ 里只留 $1、$2 两个版本（当前的和上一版），别的删掉。
prune_releases() {
  for dir in "${LIB}/releases"/*; do
    [ -d "${dir}" ] || continue
    case "${dir##*/}" in
      "$1" | "$2") ;;
      *) rm -rf "${dir}" ;;
    esac
  done
}

# 装进家目录：$1 是这台的系统（target 印的）。--core 的装只有核心的那一份。
install_home() {
  t="$1"
  command -v tar >/dev/null 2>&1 || die "需要 tar" "tar is needed"
  if [ -e "${LIB}" ] && ! grep -q '^channel = "script"' "${LIB}/install.toml" 2>/dev/null; then
    die "${LIB} 已存在，但不是这个脚本安装的，需要先把它移走" "${LIB} exists but wasn't installed by this script; move it away first"
  fi
  if { [ -e "${BIN}/miyu" ] || [ -L "${BIN}/miyu" ]; } && ! our_link; then
    die "${BIN}/miyu 已存在（不是这个脚本创建的），需要先把它移走" "${BIN}/miyu already exists (not placed by this script); move it away first"
  fi

  mkdir -p "${HOME}/.local/lib"
  # 暂存放在 ~/.local/lib 下：和装的地方同一块盘，放进 releases/ 只是改名。main.sh 的 finish 退出时删掉它。
  WORK=$(mktemp -d "${HOME}/.local/lib/.miyu-install.XXXXXX")

  step 查找版本 "Version lookup"
  tag=$(choose_release) || exit 1
  version="${tag#v}"
  found "${version}"
  bundle=agent
  name="miyu-${version}-${t}"
  what=$(pick 终端版 'terminal edition')
  if [ "${CORE}" = 1 ]; then
    bundle=core
    name="miyu-core-${version}-${t}"
    what=$(pick 核心 'core only')
  fi
  archive="${name}.tar.gz"
  release="${LIB}/releases/${version}"
  previous=$(current_version)

  # 这一版已经在 releases/ 里、装的又是同一份（终端版带 miyu-tui，只有核心的不带）：不下载，只换 current。
  have=0
  if [ -x "${release}/miyu" ]; then
    if [ "${bundle}" = agent ] && [ -e "${release}/miyu-tui" ]; then have=1; fi
    if [ "${bundle}" = core ] && [ ! -e "${release}/miyu-tui" ]; then have=1; fi
  fi
  if [ "${have}" = 1 ] && [ "${previous}" = "${version}" ] && [ -L "${LIB}/current" ]; then
    last_line ok "已安装 Miyu ${version}（$(tilde "${LIB}")）；如果要升级，运行 miyu upgrade" \
                 "Miyu ${version} is already installed ($(tilde "${LIB}")); use miyu upgrade to upgrade"
    exit 0
  fi

  if [ "${have}" = 0 ]; then
    step 核对签名和哈希 Check
    fetch "${BASE}/${tag}/SHA256SUMS.sig" "${WORK}/SHA256SUMS.sig"
    verify_signature "${WORK}/SHA256SUMS" "${WORK}/SHA256SUMS.sig"
    awk -v f="${archive}" '$2 == f || $2 == "*" f { found = 1 } END { exit !found }' "${WORK}/SHA256SUMS" \
      || die "SHA256SUMS 里没有 ${archive}" "${archive} isn't listed in SHA256SUMS"
    step 下载 Download
    download "${BASE}/${tag}/${archive}" "${WORK}/${archive}"
    done_step "$(pick 下载 Download)" "$(pick "${what}（$(size "${WORK}/${archive}")）" "${what} ($(size "${WORK}/${archive}"))")"
    step 核对签名和哈希 Check
    checksum "${WORK}/${archive}" "${archive}"
    checked
    step 安装 Install
    mkdir "${WORK}/unpacked"
    logged tar -xzf "${WORK}/${archive}" -C "${WORK}/unpacked" || die "无法解压 ${archive}" "can't unpack ${archive}"
    top="${WORK}/unpacked/${name}"
    [ -x "${top}/miyu" ] && [ -d "${top}/resources" ] || die "${archive} 里缺少文件" "${archive} is missing files"
    reported=$("${top}/miyu" --version 2>/dev/null || true)
    [ "${reported}" = "miyu ${version}" ] \
      || die "新版 miyu --version 报告的是「${reported}」，应为 ${version}" "the new miyu --version says \"${reported}\", not ${version}"
  fi

  # rc.5 以前平铺的旧布局：停下它的服务、核心，整个清掉（发版前不做旧兼容）。
  if [ -e "${LIB}/miyu" ] && [ ! -L "${LIB}/current" ]; then
    step 清掉旧版本 "Old copy removal"
    stop_home
    rm -rf "${LIB}"
    previous=""
    done_step "$(pick 清掉旧版本 'Remove old copy')" "$(pick "以前平铺在 $(tilde "${LIB}") 下的那一份" "the earlier copy laid out flat in $(tilde "${LIB}")")"
  fi
  step 安装 Install
  mkdir -p "${LIB}/releases"
  if [ "${have}" = 0 ]; then
    rm -rf "${release}"
    mv "${top}" "${release}"
  fi
  printf '# 安装脚本装的（施工 RL-3、RL-11）：miyu upgrade 照它认装法；bundle 是装的哪一份；版本在 releases/，current 指着用的那一版。\nchannel = "script"\nbundle = "%s"\n' "${bundle}" > "${LIB}/install.toml"
  ln -sfn "releases/${version}" "${LIB}/current"
  prune_releases "${version}" "${previous}"
  mkdir -p "${BIN}"
  ln -sfn "${LIB}/current/miyu" "${BIN}/miyu"
  if [ "${t#linux}" != "${t}" ]; then
    mkdir -p "${MIME}/packages"
    printf '%s\n' "${MIME_XML}" > "${MIME}/packages/miyu.xml"
    if command -v update-mime-database >/dev/null 2>&1; then
      logged update-mime-database "${MIME}" || true
    fi
  fi
  if [ "${have}" = 1 ]; then
    done_step "$(pick 安装 Install)" "$(pick "$(tilde "${LIB}")（这一版已经下载过，直接换过去）" "$(tilde "${LIB}") (this version was already downloaded; switched to it)")"
  else
    done_step "$(pick 安装 Install)" "$(tilde "${LIB}")"
  fi

  finished "${version}"
  if [ -n "${previous}" ] && [ "${previous}" != "${version}" ]; then
    notice "$(pick "上一版 ${previous} 还留在 $(tilde "${LIB}")/releases/；已经在运行的核心仍然是旧版，运行 miyu core stop 以后下次启动的就是新版" \
                   "The previous version ${previous} is kept in $(tilde "${LIB}")/releases/; a core that is already running is still the old one, so run miyu core stop and the next start uses the new one")"
  fi
  case ":${PATH}:" in
    *":${BIN}:"*) ;;
    *) notice "$(pick "${BIN} 不在 PATH 中，需要在 shell 的配置文件里加一行：" "${BIN} isn't on PATH; add this line to your shell's config:")" \
              "export PATH=\"${BIN}:\$PATH\"" ;;
  esac
  other=$(command -v miyu 2>/dev/null || true)
  if [ -n "${other}" ] && [ "${other}" != "${BIN}/miyu" ]; then
    if tray_link "${other}"; then
      notice "$(pick "PATH 中先找到的是 ${other}，它是桌面版的系统托盘装的命令行工具，不是刚安装的这个版本。要用刚安装的这个版本，在系统托盘的菜单里选「移除命令行工具…」" \
                     "${other} comes first on PATH. The desktop edition's system tray installed it as its command line tool, so it is not the one just installed. To use the one just installed, choose \"Remove Command Line Tool…\" in the system tray's menu")"
    else
      notice "$(pick "PATH 中先找到的是 ${other}，不是刚安装的这个版本" "${other} comes first on PATH, not the one just installed")"
    fi
  fi
}

# tray_link <路径>：macOS 桌面版的系统托盘「安装命令行工具…」放的链接（/usr/local/bin/miyu 直接指向某个 Miyu.app 里的
# miyu，托盘施工 AP-28、AP-29），是的退出码 0。托盘菜单里能移除它，收尾提示照它说怎么让刚装的这一份先被找到。
tray_link() {
  [ -L "$1" ] || return 1
  case "$(readlink "$1")" in
    */Miyu.app/Contents/MacOS/miyu) return 0 ;;
  esac
  return 1
}

# 系统包那一份（施工 RL-11，打包施工单 v2 第四节）：Linux 上认出包管理器的装 Release 里的 deb、rpm、pacman 包（施工 RL-9）。

# 认包管理器：印 apt、dnf、zypper、pacman 之一；都没有的什么都不印。先看命令在不在，/etc/os-release 只在 dnf、zypper 都在时辅助认。
package_manager() {
  if command -v apt-get >/dev/null 2>&1 && command -v dpkg-query >/dev/null 2>&1; then
    echo apt
  elif command -v zypper >/dev/null 2>&1 && grep -qi 'suse' /etc/os-release 2>/dev/null; then
    echo zypper
  elif command -v dnf >/dev/null 2>&1; then
    echo dnf
  elif command -v zypper >/dev/null 2>&1; then
    echo zypper
  elif command -v pacman >/dev/null 2>&1; then
    echo pacman
  fi
}

# <包管理器> <包名>：装着的话印出它的版本，照发版标签的写法（2026.11.0-rc.6）；没装的什么都不印。
installed_version() {
  case "$1" in
    apt)
      dpkg-query -W -f '${Status} ${Version}\n' "$2" 2>/dev/null | sed -n 's/^install ok installed //p' | sed 's/~/-/'
      ;;
    dnf | zypper)
      rpm -q --qf '%{VERSION}\n' "$2" 2>/dev/null | grep -v 'not installed' | sed 's/~/-/'
      ;;
    pacman)
      # 2026.11.0rc6-1：去掉 pkgrel，rc<号> 写回 -rc.<号>。
      # pacman -Q 也认「提供」的名字（桌面版提供 miyu-core），照包名本身挑。
      pacman -Q 2>/dev/null | awk -v name="$2" '$1 == name { print $2 }' | sed -e 's/-[0-9]*$//' -e 's/rc\([0-9][0-9]*\)$/-rc.\1/'
      ;;
  esac
}

# <包管理器>：包的后缀。
package_suffix() {
  case "$1" in
    apt) echo deb ;;
    dnf | zypper) echo rpm ;;
    pacman) echo pkg.tar.zst ;;
  esac
}

# 用 root 跑：已经是 root 的直接跑，不是的经 sudo。
as_root() {
  if [ "$(id -u)" = 0 ]; then
    "$@"
  else
    sudo "$@"
  fi
}

# 包管理器的输出进日志，sudo 要问密码的话先在这里问：不是 root、sudo 又不能不问密码就跑的，先跑一次 sudo -v，它的提示照旧印在终端上。
root_ready() {
  [ "$(id -u)" != 0 ] || return 0
  sudo -n true 2>/dev/null && return 0
  sudo -v || die "sudo 没有通过" "sudo didn't succeed"
}

# <包管理器> <动作 install 或 remove> <包>…：装本地的包文件或者卸掉几个包，输出进日志；不成的停下，说哪个命令、退出码多少。
packages() {
  pm="$1"
  action="$2"
  shift 2
  case "${pm}:${action}" in
    apt:install) set -- apt-get install -y "$@" ;;
    apt:remove) set -- apt-get remove -y "$@" ;;
    dnf:install) set -- dnf install -y "$@" ;;
    dnf:remove) set -- dnf remove -y "$@" ;;
    zypper:install) set -- zypper --non-interactive install --allow-unsigned-rpm "$@" ;;
    zypper:remove) set -- zypper --non-interactive remove "$@" ;;
    pacman:install) set -- pacman -U --noconfirm "$@" ;;
    pacman:remove) set -- pacman -R --noconfirm "$@" ;;
  esac
  root_ready
  code=0
  logged as_root "$@" || code=$?
  [ "${code}" = 0 ] || die "$1 退出码 ${code}" "$1 exited with ${code}"
}

# 从已核验的 SHA256SUMS 里找这个包对应的文件名（施工 IR-4）：
# 优先匹配与核心同版本；组件独立发版时按 <包>-<数字开头的版本>-linux-<架构>.<后缀> 匹配，正好一个才算（同 miyu upgrade）。
resolve_system_file() {
  name="$1"
  version="$2"
  arch="$3"
  suffix="$4"
  if [ "${name}" = "miyu-agent" ]; then
    arches="any"
  elif [ "${name}" = "miyu-agent-desktop" ]; then
    arches="${arch} any"
  else
    arches="${arch}"
  fi
  for eff_arch in ${arches}; do
    exact="${name}-${version}-linux-${eff_arch}.${suffix}"
    if awk -v f="${exact}" '{ n=$2; sub(/^\*/, "", n); if (n == f) found=1 } END { exit !found }' "${WORK}/SHA256SUMS" 2>/dev/null; then
      echo "${exact}"
      return 0
    fi
    found=$(awk -v p="${name}-" -v s="-linux-${eff_arch}.${suffix}" '
      {
        n=$2; sub(/^\*/, "", n);
        if (index(n, p) == 1 && length(n) > length(p) + length(s) && substr(n, length(n) - length(s) + 1) == s) {
          ver = substr(n, length(p) + 1, length(n) - length(p) - length(s));
          if (ver ~ /^[0-9]/ && index(ver, "/") == 0 && index(ver, "-linux-") == 0) {
            hits++; hit = n
          }
        }
      }
      END { if (hits == 1) print hit }
    ' "${WORK}/SHA256SUMS" 2>/dev/null)
    if [ -n "${found}" ]; then
      echo "${found}"
      return 0
    fi
  done
  echo "${name}-${version}-linux-${arch}.${suffix}"
}

# 装系统包：$1 是包管理器，$2 是这台的系统（linux-x86_64 这样）。
install_system() {
  pm="$1"
  arch="${2#linux-}"
  if [ "$(id -u)" != 0 ] && ! command -v sudo >/dev/null 2>&1; then
    advise "没有的话可以装进家目录，不需要 sudo：" "Without them, you can install into your home folder, with no sudo:"
    advise_run "$(again --home)"
    die "安装系统包需要 root 或者 sudo" "installing system packages needs root or sudo"
  fi
  if [ -n "$(home_miyu)" ]; then
    advise "如果要改装系统包，先卸掉家目录的那一份，再重新安装：" "To switch to the system packages, uninstall the home-folder copy first, then install again:"
    advise_run "$(setup_command --uninstall)"
    advise_run "$(again)"
    advise "如果要继续用家目录的那一份：" "To keep using the home-folder copy:"
    advise_run "$(again --home)"
    die "已经用这个脚本装在 $(tilde "${LIB}")（家目录）" "Miyu is already installed in $(tilde "${LIB}") (your home folder) by this script"
  fi

  # 放在别人也读得到的临时目录里：apt 照它的沙箱用户 _apt 读本地的包，读不了家目录。main.sh 的 finish 退出时删掉它。
  WORK=$(mktemp -d "${TMPDIR:-/tmp}/miyu-install.XXXXXX")
  chmod 755 "${WORK}"

  step 查找版本 "Version lookup"
  tag=$(choose_release) || exit 1
  version="${tag#v}"
  found "${version}"
  step 核对签名和哈希 "Check"
  fetch "${BASE}/${tag}/SHA256SUMS.sig" "${WORK}/SHA256SUMS.sig"
  verify_signature "${WORK}/SHA256SUMS" "${WORK}/SHA256SUMS.sig" strict

  # 同时兼容阶段一/二桌面一体包（linux-<arch>）与阶段三桌面无载荷元包（linux-any，施工 IR-4）。
  desktop=$(installed_version "${pm}" miyu-agent-desktop)
  suffix=$(package_suffix "${pm}")
  desktop_file=$(resolve_system_file miyu-agent-desktop "${version}" "${arch}" "${suffix}")
  names="miyu-core miyu-tui miyu-agent"
  what=$(pick 终端版 'terminal edition')
  if [ "${CORE}" = 1 ]; then
    names="miyu-core"
    what=$(pick 核心 'core only')
  fi
  brings=""
  if [ -n "${desktop}" ]; then
    case "${desktop_file}" in
      *-linux-any."${suffix}")
        if [ "${desktop}" != "${version}" ]; then
          brings=$(pick "（顺带将已安装的桌面版 ${desktop} 升至 ${version}）" " (also upgrading installed desktop edition ${desktop} to ${version})")
          for extra in miyu-core miyu-webui miyu-applet miyu-agent-desktop; do
            case " ${names} " in
              *" ${extra} "*) ;;
              *) names="${names} ${extra}" ;;
            esac
          done
        fi
        ;;
      *)
        brings=$(pick "（已安装的桌面版 ${desktop} 带着核心，不再单独安装 miyu-core）" " (the desktop edition ${desktop} is installed and brings the core; not installing miyu-core separately)")
        # shellcheck disable=SC2086
        names=$(printf '%s\n' ${names} | grep -v '^miyu-core$' | tr '\n' ' ')
        [ "${desktop}" = "${version}" ] || names="${names} miyu-agent-desktop"
        ;;
    esac
  fi
  if [ -z "$(printf '%s' "${names}" | tr -d ' ')" ]; then
    done_step "$(pick 安装 Install)" "$(pick "没有要安装的${brings}" "nothing to install${brings}")"
    finished "${version}"
    return 0
  fi

  step 下载 Download
  files=""
  resolved=""
  for name in ${names}; do
    file=$(resolve_system_file "${name}" "${version}" "${arch}" "${suffix}")
    download "${BASE}/${tag}/${file}" "${WORK}/${file}"
    files="${files} ${WORK}/${file}"
    resolved="${resolved} ${file}"
  done
  # shellcheck disable=SC2086
  done_step "$(pick 下载 Download)" "$(pick "${what}（$(size ${files})）" "${what} ($(size ${files}))")"
  step 核对签名和哈希 "Check"
  for file in ${resolved}; do
    checksum "${WORK}/${file}" "${file}"
    chmod 644 "${WORK}/${file}"
  done
  checked

  step 安装 Install
  # shellcheck disable=SC2086
  packages "${pm}" install ${files}
  said=$(/usr/bin/miyu --version 2>/dev/null || true)
  [ "${said}" = "miyu ${version}" ] || die "装完 /usr/bin/miyu --version 报告的是「${said}」，应为 ${version}" "after installing, /usr/bin/miyu --version says \"${said}\", not ${version}"
  # shellcheck disable=SC2086
  done_step "$(pick 安装 Install)" "$(pick "系统包 $(listed ${names})${brings}" "system packages $(listed ${names})${brings}")"
  finished "${version}"
}

# 卸系统包：只卸终端版的几个（miyu-agent、miyu-tui、miyu-core），桌面版留着、说一句。没装的什么都不做、交回 1。
uninstall_system() {
  pm="$1"
  names=""
  for name in miyu-agent miyu-tui miyu-core; do
    [ -n "$(installed_version "${pm}" "${name}")" ] && names="${names} ${name}"
  done
  if [ -z "${names}" ]; then
    return 1
  fi
  step 卸载 Uninstall
  # shellcheck disable=SC2086
  packages "${pm}" remove ${names}
  # shellcheck disable=SC2086
  done_step "$(pick 卸载 Uninstall)" "$(pick "系统包 $(listed ${names})" "system packages $(listed ${names})")"
  if [ -n "$(installed_version "${pm}" miyu-agent-desktop)" ]; then
    partly "$(pick 保留桌面版 'Keep desktop edition')" "$(pick "miyu-agent-desktop 没有动；要卸的话用包管理器卸" "miyu-agent-desktop was left alone; remove it with your package manager")"
  fi
  kept_data
  last_line ok "已卸载 Miyu" "Miyu is uninstalled"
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
      if [ $# -lt 2 ]; then
        advise "例如：" "For example:"
        advise_run "$(setup_command --version 2026.12.0)"
        die "--version 后面需要写明版本" "--version needs a version"
      fi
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

# 命令自己的输出进这份日志（ui.sh 开头）；退出时清暂存，成了的删日志。
LOG=$(mktemp "${TMPDIR:-/tmp}/miyu-install-log.XXXXXX")
trap 'finish $?' EXIT
trap 'exit 1' INT TERM
title

# 照参数走：卸的先看家目录那一份，再看系统包；装的 Linux 上认出包管理器、没加 --home 的装系统包，别的装进家目录。
if [ "${UNINSTALL}" = 1 ]; then
  step 卸载 Uninstall
  pm=""
  [ "$(uname -s)" = Linux ] && pm=$(package_manager)
  if [ ! -e "${LIB}" ] && [ -n "${pm}" ] && uninstall_system "${pm}"; then
    exit 0
  fi
  uninstall_home
else
  command -v curl >/dev/null 2>&1 || die "需要 curl" "curl is needed"
  # 读订阅、挑版本、核哈希都用 awk（openSUSE 的最小镜像里就没有）。
  command -v awk >/dev/null 2>&1 || die "需要 awk" "awk is needed"
  t=$(target) || exit 1
  pm=""
  if [ "${HOME_ONLY}" = 0 ] && [ "${t#linux}" != "${t}" ]; then
    pm=$(package_manager)
    [ -n "${pm}" ] || partly "$(pick "没有认出包管理器（apt、dnf、zypper、pacman），装进家目录" "No package manager found (apt, dnf, zypper, pacman); installing into your home folder")" ""
  fi
  if [ -n "${pm}" ]; then
    install_system "${pm}" "${t}"
  else
    install_home "${t}"
  fi
fi
