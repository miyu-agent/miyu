#!/usr/bin/env bash
# 桌面版安装包真装的第一步（施工 RL-15，.github/workflows/desktop-install-test.yml）：取安装包、核对，在 macOS 和 Windows（Git Bash）上跑。
#
#   bash packaging/test-desktop/fetch.sh <macos-aarch64|windows-x86_64> <放安装包的目录> <结果表>
#
# 环境变量 TAG、RUN_ID 二选一，都不写的（推送触发的）挑最近一趟成功、安装包还没过期的 release.yml：
# - TAG（例如 v2026.11.0-rc.6）：从公开的 Release 下载这一种的安装包和 SHA256SUMS、SHA256SUMS.sig，先用发版公钥核签名（这台的 openssl
#   认 Ed25519 才核得了，核不了的记「—」），再核 SHA-256；
# - RUN_ID：release.yml 一趟试打的运行编号，下载它传的构建产物 installers-<系统>（试打不写 SHA256SUMS，只记哈希）。
# 版本照安装包的文件名取，写进 $GITHUB_ENV 的 VERSION。每一项往结果表（制表符分开的三列：✓/✗/—、项目、说明）里记一行，
# 不过的停下、退出码 1。
set -euo pipefail

TARGET="$1"
OUT="$2"
ROWS="$3"
REPO="${GITHUB_REPOSITORY:-miyu-agent/miyu}"
HERE="$(cd "$(dirname "$0")" && pwd)"

row() { printf '%s\t%s\t%s\n' "$1" "$2" "$3" >> "${ROWS}"; }
stop() {
  row ✗ "$1" "$2"
  echo "::error::$1：$2"
  exit 1
}

case "${TARGET}" in
  macos-aarch64) SUFFIXES=(macos-aarch64.dmg) ;;
  windows-x86_64) SUFFIXES=(windows-x86_64-zh-CN.msi windows-x86_64-en-US.msi windows-x86_64-ja-JP.msi) ;;
  *) stop "取安装包" "不认识的系统 ${TARGET}" ;;
esac

TAG="${TAG:-}"
RUN_ID="${RUN_ID:-}"
if [ -n "${TAG}" ] && [ -n "${RUN_ID}" ]; then
  stop "取安装包" "tag 和 run_id 只写一个"
elif [ -z "${TAG}" ] && [ -z "${RUN_ID}" ]; then
  # 都没写的（推送触发的）：挑最近一趟成功、这一种的安装包还没过期的 release.yml（试打、推标签的都算）。
  for id in $(gh run list -R "${REPO}" --workflow release.yml --status success -L 30 --json databaseId -q '.[].databaseId'); do
    alive=$(gh api "repos/${REPO}/actions/runs/${id}/artifacts?name=installers-${TARGET}" \
      -q ".artifacts[] | select(.name == \"installers-${TARGET}\" and (.expired | not)) | .name")
    if [ -n "${alive}" ]; then
      RUN_ID="${id}"
      break
    fi
  done
  [ -n "${RUN_ID}" ] || stop "取安装包" "tag、run_id 都没写，最近 30 趟成功的 release.yml 里也没有还没过期的 installers-${TARGET}"
  row — "挑一趟 release.yml" "tag、run_id 都没写，用最近一趟还有安装包的 ${RUN_ID}"
fi

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

mkdir -p "${OUT}"

# 照写在安装脚本里的发版公钥（packaging/install/head.sh，测试守着它和 crates/miyu-source/src/sign.rs 一样）核 SHA256SUMS 的签名。
# 认 Ed25519 的 openssl：macOS 用 Homebrew 的 openssl@3（自带的 LibreSSL 不认），Windows 用 Git 带的。
verify_signature() {
  local key_id key openssl sig_key pem raw
  key_id=$(sed -n 's/^KEY_ID="\(.*\)"$/\1/p' "${HERE}/../install/head.sh" | head -n 1)
  key=$(sed -n 's/^KEY="\(.*\)"$/\1/p' "${HERE}/../install/head.sh" | head -n 1)
  [ -n "${key_id}" ] && [ -n "${key}" ] || stop "SHA256SUMS 的签名" "packaging/install/head.sh 里读不到发版公钥"
  openssl=openssl
  if command -v brew >/dev/null 2>&1 && [ -x "$(brew --prefix)/opt/openssl@3/bin/openssl" ]; then
    openssl="$(brew --prefix)/opt/openssl@3/bin/openssl"
  fi
  sig_key=$(tr ',' '\n' < "${OUT}/SHA256SUMS.sig" | sed -n 's/.*"key"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)
  [ "${sig_key}" = "${key_id}" ] || stop "SHA256SUMS 的签名" "签名的钥匙是 ${sig_key}，不是发版钥匙 ${key_id}"
  pem="${OUT}/release.pem"
  raw="${OUT}/sums.sig"
  {
    echo "-----BEGIN PUBLIC KEY-----"
    # Ed25519 公钥的 DER 前缀（RFC 8410）加上 32 字节的公钥。
    { printf '\060\052\060\005\006\003\053\145\160\003\041\000'; printf '%s' "${key}" | "${openssl}" base64 -d -A; } | "${openssl}" base64 -A
    echo
    echo "-----END PUBLIC KEY-----"
  } > "${pem}"
  tr ',' '\n' < "${OUT}/SHA256SUMS.sig" | sed -n 's/.*"signature"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1 \
    | "${openssl}" base64 -d -A > "${raw}"
  if ! "${openssl}" pkey -pubin -in "${pem}" -noout >/dev/null 2>&1 \
    || ! "${openssl}" pkeyutl -help 2>&1 | grep -q -- '-rawin'; then
    row — "SHA256SUMS 的签名" "这台的 openssl（$("${openssl}" version)）不认 Ed25519，没核"
    return 0
  fi
  "${openssl}" pkeyutl -verify -pubin -inkey "${pem}" -rawin -in "${OUT}/SHA256SUMS" -sigfile "${raw}" >/dev/null 2>&1 \
    || stop "SHA256SUMS 的签名" "核不过（发版钥匙 ${key_id}）"
  row ✓ "SHA256SUMS 的签名" "发版钥匙 ${key_id}，$("${openssl}" version)"
}

if [ -n "${TAG}" ]; then
  VERSION="${TAG#v}"
  names=$(gh release view "${TAG}" -R "${REPO}" --json assets -q '.assets[].name' 2>&1) \
    || stop "找到发布 ${TAG}" "gh release view 没成：${names}"
  row ✓ "找到发布 ${TAG}" "${REPO}"
  patterns=(-p SHA256SUMS -p SHA256SUMS.sig)
  for suffix in "${SUFFIXES[@]}"; do
    name="miyu-agent-desktop-${VERSION}-${suffix}"
    grep -qxF "${name}" <<< "${names}" \
      || stop "找到桌面版安装包" "发布 ${TAG} 里没有 ${name}（rc.6 起才有桌面版的 dmg、msi）"
    patterns+=(-p "${name}")
  done
  row ✓ "找到桌面版安装包" "${#SUFFIXES[@]} 个"
  gh release download "${TAG}" -R "${REPO}" "${patterns[@]}" -D "${OUT}" --clobber
  verify_signature
  for suffix in "${SUFFIXES[@]}"; do
    name="miyu-agent-desktop-${VERSION}-${suffix}"
    want=$(awk -v n="${name}" '$2 == n || $2 == "*" n { print $1 }' "${OUT}/SHA256SUMS")
    [ -n "${want}" ] || stop "SHA-256：${name}" "SHA256SUMS 里没有它"
    got=$(sha256 "${OUT}/${name}")
    [ "${got}" = "${want}" ] || stop "SHA-256：${name}" "算出来 ${got}，SHA256SUMS 写 ${want}"
    row ✓ "SHA-256：${name}" "${got}"
  done
else
  gh run download "${RUN_ID}" -R "${REPO}" -n "installers-${TARGET}" -D "${OUT}" \
    || stop "找到桌面版安装包" "运行 ${RUN_ID} 没有构建产物 installers-${TARGET}（过期了，或者那一趟没打到安装包）"
  first=$(cd "${OUT}" && ls miyu-agent-desktop-*-"${SUFFIXES[0]}" 2>/dev/null | head -n 1)
  [ -n "${first}" ] || stop "找到桌面版安装包" "installers-${TARGET} 里没有 *-${SUFFIXES[0]}"
  VERSION="${first#miyu-agent-desktop-}"
  VERSION="${VERSION%-"${SUFFIXES[0]}"}"
  for suffix in "${SUFFIXES[@]}"; do
    name="miyu-agent-desktop-${VERSION}-${suffix}"
    [ -f "${OUT}/${name}" ] || stop "找到桌面版安装包" "installers-${TARGET} 里没有 ${name}"
  done
  row ✓ "找到桌面版安装包" "运行 ${RUN_ID} 的 installers-${TARGET}，版本 ${VERSION}"
  for suffix in "${SUFFIXES[@]}"; do
    name="miyu-agent-desktop-${VERSION}-${suffix}"
    row — "SHA-256：${name}" "试打没有 SHA256SUMS，只记 $(sha256 "${OUT}/${name}")"
  done
fi

echo "VERSION=${VERSION}" >> "${GITHUB_ENV:-/dev/null}"
ls -la "${OUT}"
