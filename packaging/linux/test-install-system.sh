#!/bin/sh
# install.sh 走系统包那条路的实测（施工 RL-11）：在干净的容器里（root）跑，别在自己的机器上跑。release.yml 的 linux-packages-test
# 在每种发行版的容器里、装包测试之后跑它。
#
#   sh packaging/linux/test-install-system.sh <apt|dnf|zypper|pacman> <install.sh> <包目录> <压缩包目录> <版本>
#
# 照这一趟打的包和压缩包在本机起一个下载处、写一份订阅，SHA256SUMS 用当场生成的钥匙签（MIYU_INSTALL_TEST_KEY 换掉发版公钥）：
#   1. --prerelease：认出包管理器，装 miyu-core、miyu-tui、miyu-agent，/usr/bin/miyu --version 报这一版；
#   2. --uninstall：卸掉这三个；
#   3. 先装了桌面版：只送 miyu-tui、miyu-agent，核心还是桌面版那一份；
#   4. --core：只装 miyu-core；
#   5. 核不了签名（不认 Ed25519 的 openssl）：停下、说先装 openssl，什么都不装；
#   6. 认不出包管理器（PATH 里只放要用的几样）：退回家目录，装终端版的压缩包；
#   7. 先用 --home 装在家目录、再不加 --home 装：停下、给出卸掉它和继续用它的完整命令。
set -eu

KIND="$1"
SCRIPT="$2"
PKGS="$3"
ARCHIVES="$4"
VERSION="$5"
LANG=C
LC_ALL=C
export LANG LC_ALL

fail() {
  printf 'FAIL: %s\n' "$1" >&2
  exit 1
}

# dnf 平常低到每秒 1 kB 也接着等同一个镜像，发 2026.12.5 时两趟都在取软件列表上卡了十分钟以上、超时被取消：低于每秒 100 kB
# 满 15 秒的换下一个镜像。只改这个测试容器里的配置。
case "${KIND}" in
  apt) apt-get update -qq && apt-get install -y -q curl openssl python3 >/dev/null ;;
  dnf) printf 'minrate=100k\ntimeout=15\n' >>/etc/dnf/dnf.conf && dnf install -y -q curl openssl python3 gawk >/dev/null ;;
  zypper) zypper --non-interactive install curl openssl python3 tar gzip gawk >/dev/null ;;
  pacman) pacman -Sy --noconfirm --needed curl openssl python >/dev/null ;;
esac
case "$(uname -m)" in
  x86_64) arch=x86_64 ;;
  *) arch=aarch64 ;;
esac
ext=deb
channel=deb
case "${KIND}" in dnf | zypper) ext=rpm channel=rpm ;; pacman) ext=pkg.tar.zst channel=pacman ;; esac

# 下载处：v<版本>/ 下放这一趟的包、终端版的压缩包、SHA256SUMS 和它的签名。
srv=$(mktemp -d)
tag="v${VERSION}"
mkdir -p "${srv}/${tag}"
cp "${PKGS}"/*."${ext}" "${srv}/${tag}/"
cp "${ARCHIVES}/miyu-${VERSION}-linux-${arch}.tar.gz" "${srv}/${tag}/"
(cd "${srv}/${tag}" && sha256sum -- * > SHA256SUMS)
openssl genpkey -algorithm ed25519 -out "${srv}/key.pem"
public=$(openssl pkey -in "${srv}/key.pem" -pubout -outform DER | tail -c 32 | openssl base64 -A)
signature=$(openssl pkeyutl -sign -inkey "${srv}/key.pem" -rawin -in "${srv}/${tag}/SHA256SUMS" | openssl base64 -A)
printf '{"key":"test","signature":"%s"}\n' "${signature}" > "${srv}/${tag}/SHA256SUMS.sig"
printf '<?xml version="1.0" encoding="UTF-8"?>\n<feed xmlns="http://www.w3.org/2005/Atom">\n  <entry>\n    <link rel="alternate" type="text/html" href="https://github.com/miyu-agent/miyu/releases/tag/%s"/>\n  </entry>\n</feed>\n' "${tag}" > "${srv}/releases.atom"
port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
python3 -m http.server "${port}" --bind 127.0.0.1 --directory "${srv}" >/dev/null 2>&1 &
server=$!
trap 'kill "${server}" 2>/dev/null || true' EXIT
sleep 1
MIYU_INSTALL_FEED="http://127.0.0.1:${port}/releases.atom"
MIYU_INSTALL_BASE="http://127.0.0.1:${port}"
MIYU_INSTALL_TEST_KEY="test:${public}"
export MIYU_INSTALL_FEED MIYU_INSTALL_BASE MIYU_INSTALL_TEST_KEY

installed() {
  case "${KIND}" in
    apt) dpkg-query -W -f '${Status}' "$1" 2>/dev/null | grep -q 'install ok installed' ;;
    dnf | zypper) rpm -q "$1" >/dev/null 2>&1 ;;
    pacman) pacman -Qq | grep -qx "$1" ;;
  esac
}
owner() {
  case "${KIND}" in
    apt) dpkg -S /usr/lib/miyu/miyu | cut -d: -f1 ;;
    dnf | zypper) rpm -qf --qf '%{NAME}\n' /usr/lib/miyu/miyu ;;
    pacman) pacman -Qqo /usr/lib/miyu/miyu ;;
  esac
}
clean() {
  names=""
  for name in miyu-agent miyu-tui miyu-agent-desktop miyu-applet miyu-webui miyu-core; do
    installed "${name}" && names="${names} ${name}"
  done
  [ -z "${names}" ] && return 0
  # shellcheck disable=SC2086
  case "${KIND}" in
    apt) apt-get purge -y -q ${names} >/dev/null ;;
    dnf) dnf remove -y -q ${names} >/dev/null ;;
    zypper) zypper --non-interactive remove ${names} >/dev/null ;;
    pacman) pacman -R --noconfirm ${names} >/dev/null ;;
  esac
}

echo "== 1. the terminal edition as system packages"
out=$(sh "${SCRIPT}" --prerelease 2>&1) || fail "没装上：${out}"
printf '%s\n' "${out}" | grep -q 'Check signature and hash' || fail "该核过签名：${out}"
for name in miyu-core miyu-tui miyu-agent; do installed "${name}" || fail "没装上 ${name}：${out}"; done
[ "$(/usr/bin/miyu --version)" = "miyu ${VERSION}" ] || fail "miyu --version 不对"
grep -q "^channel = \"${channel}\"" /usr/lib/miyu/install.toml || fail "install.toml 不对：$(cat /usr/lib/miyu/install.toml)"
[ ! -e "${HOME}/.local/lib/miyu" ] || fail "不该装进家目录"

echo "== 2. uninstall"
sh "${SCRIPT}" --uninstall
for name in miyu-core miyu-tui miyu-agent; do installed "${name}" && fail "${name} 没卸掉"; done

echo "== 3. the desktop edition is already there"
case "${KIND}" in
  apt) apt-get install -y -q "${PKGS}/miyu-agent-desktop-${VERSION}-linux-${arch}.deb" >/dev/null ;;
  dnf) dnf install -y -q "${PKGS}/miyu-agent-desktop-${VERSION}-linux-${arch}.rpm" >/dev/null ;;
  zypper) zypper --non-interactive install --allow-unsigned-rpm "${PKGS}/miyu-agent-desktop-${VERSION}-linux-${arch}.rpm" >/dev/null ;;
  pacman) pacman -U --noconfirm "${PKGS}/miyu-agent-desktop-${VERSION}-linux-${arch}.pkg.tar.zst" >/dev/null ;;
esac
out=$(sh "${SCRIPT}" --prerelease 2>&1) || fail "桌面版在的时候没装上：${out}"
printf '%s\n' "${out}" | grep -q 'brings the core' || fail "该说桌面版带着核心：${out}"
installed miyu-core && fail "不该装 miyu-core"
installed miyu-tui || fail "没装上 miyu-tui"
[ "$(owner)" = miyu-agent-desktop ] || fail "核心该归桌面版：$(owner)"
clean

echo "== 4. --core"
sh "${SCRIPT}" --prerelease --core >/dev/null
installed miyu-core || fail "没装上 miyu-core"
installed miyu-tui && fail "--core 不该装终端"
clean

echo "== 5. no openssl that can check the signature"
# 假的 openssl：base64 照真的，别的（读 Ed25519 的公钥、验签名）都不成，同 macOS 的 LibreSSL。
fake=$(mktemp -d)
printf '#!/bin/sh\ncase "$1" in base64) exec %s "$@" ;; esac\nexit 1\n' "$(command -v openssl)" > "${fake}/openssl"
chmod +x "${fake}/openssl"
out=$(PATH="${fake}:${PATH}" sh "${SCRIPT}" --prerelease 2>&1) && fail "核不了签名却装上了：${out}"
printf '%s\n' "${out}" | grep -q 'must be checked before installing system packages' || fail "该说先装 openssl：${out}"
printf '%s\n' "${out}" | grep -q 'miyusetup | sh -s -- --prerelease --home$' || fail "该给出加 --home 的完整命令：${out}"
installed miyu-core && fail "停下的不该装东西"

echo "== 6. no package manager: the home folder"
for tool in sh curl tar gzip awk sed grep mktemp cut head tail wc tr uname id readlink ln mv rm mkdir chmod sha256sum openssl cat sort env dirname basename; do
  found=$(command -v "${tool}") || continue
  ln -sf "${found}" "${fake}/${tool}"
done
out=$(PATH="${fake}" sh "${SCRIPT}" --prerelease 2>&1) || fail "退回家目录没装上：${out}"
printf '%s\n' "${out}" | grep -q 'No package manager found' || fail "该说没认出包管理器：${out}"
[ -x "${HOME}/.local/lib/miyu/current/miyu" ] || fail "没装进家目录"
grep -q '^bundle = "agent"' "${HOME}/.local/lib/miyu/install.toml" || fail "install.toml 该写 bundle"

echo "== 7. already in the home folder"
out=$(sh "${SCRIPT}" --prerelease 2>&1) && fail "家目录有一份时不该装系统包：${out}"
printf '%s\n' "${out}" | grep -q 'already installed in' || fail "该说家目录已经有一份：${out}"
printf '%s\n' "${out}" | grep -q 'miyusetup | sh -s -- --uninstall$' || fail "该给出卸掉家目录那一份的完整命令：${out}"
printf '%s\n' "${out}" | grep -q 'miyusetup | sh -s -- --prerelease --home$' || fail "该给出继续用家目录那一份的完整命令：${out}"
PATH="${fake}" sh "${SCRIPT}" --uninstall >/dev/null
rm -rf "${fake}" "${srv}"
echo "install.sh with ${KIND}: all checks passed"
