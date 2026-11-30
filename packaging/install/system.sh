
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

# 用 root 跑：已经是 root 的直接跑，不是的经 sudo（会问密码）。
as_root() {
  if [ "$(id -u)" = 0 ]; then
    "$@"
  else
    sudo "$@"
  fi
}

# <包管理器> <文件>…：装这几个本地的包。
install_files() {
  pm="$1"
  shift
  case "${pm}" in
    apt) as_root apt-get install -y "$@" ;;
    dnf) as_root dnf install -y "$@" ;;
    zypper) as_root zypper --non-interactive install --allow-unsigned-rpm "$@" ;;
    pacman) as_root pacman -U --noconfirm "$@" ;;
  esac
}

# 装系统包：$1 是包管理器，$2 是这台的系统（linux-x86_64 这样）。
install_system() {
  pm="$1"
  arch="${2#linux-}"
  if [ "$(id -u)" != 0 ] && ! command -v sudo >/dev/null 2>&1; then
    die "安装系统包需要 root 或者 sudo；没有的话加上 --home 装进家目录" "installing system packages needs root or sudo; add --home to install into your home folder instead"
  fi
  if [ -n "$(home_miyu)" ]; then
    die "已经用这个脚本装在 ${LIB}（家目录）。先运行这个脚本并加上 --uninstall 卸掉它，再装系统包；或者加上 --home，继续用家目录那一份（升级运行 miyu upgrade）" \
        "Miyu is already installed in ${LIB} (your home folder) by this script. Run this script with --uninstall first, then install the system packages; or add --home to keep the home-folder copy (upgrade it with miyu upgrade)"
  fi

  # 放在别人也读得到的临时目录里：apt 照它的沙箱用户 _apt 读本地的包，读不了家目录。
  WORK=$(mktemp -d "${TMPDIR:-/tmp}/miyu-install.XXXXXX")
  chmod 755 "${WORK}"
  trap 'rm -rf "${WORK}"' EXIT INT TERM

  tag=$(choose_release) || exit 1
  version="${tag#v}"
  fetch "${BASE}/${tag}/SHA256SUMS.sig" "${WORK}/SHA256SUMS.sig"
  verify_signature "${WORK}/SHA256SUMS" "${WORK}/SHA256SUMS.sig" strict

  # 桌面版已经带了核心（打包施工单 v2 第四节：终端和桌面同一版）：只送终端和虚包；桌面版不是这一版的一起换成这一版。
  desktop=$(installed_version "${pm}" miyu-agent-desktop)
  names="miyu-core miyu-tui miyu-agent"
  [ "${CORE}" = 1 ] && names="miyu-core"
  if [ -n "${desktop}" ]; then
    say "已安装桌面版 ${desktop}，它带着核心，不再单独安装 miyu-core" "The desktop edition ${desktop} is installed and brings the core; not installing miyu-core separately"
    names=$(printf '%s\n' ${names} | grep -v '^miyu-core$' | tr '\n' ' ')
    [ "${desktop}" = "${version}" ] || names="${names} miyu-agent-desktop"
  fi
  if [ -z "$(printf '%s' "${names}" | tr -d ' ')" ]; then
    say "没有要安装的" "Nothing to install"
    return 0
  fi

  suffix=$(package_suffix "${pm}")
  files=""
  for name in ${names}; do
    file="${name}-${version}-linux-${arch}.${suffix}"
    [ "${name}" = miyu-agent ] && file="${name}-${version}-linux-any.${suffix}"
    say "正在下载 ${file}" "Downloading ${file}"
    fetch "${BASE}/${tag}/${file}" "${WORK}/${file}"
    checksum "${WORK}/${file}" "${file}"
    chmod 644 "${WORK}/${file}"
    files="${files} ${WORK}/${file}"
  done
  # shellcheck disable=SC2086
  install_files "${pm}" ${files} || die "${pm} 没有装上" "${pm} didn't install the packages"

  said=$(/usr/bin/miyu --version 2>/dev/null || true)
  [ "${said}" = "miyu ${version}" ] || die "装完 /usr/bin/miyu --version 报告的是「${said}」，应为 ${version}" "after installing, /usr/bin/miyu --version says \"${said}\", not ${version}"
  say "已安装 Miyu ${version}（系统包：${names}）" "Installed Miyu ${version} (system packages: ${names})"
  say "下一步：运行 miyu 开始使用；如果要开机启动，运行 miyu service enable。升级运行 miyu upgrade，卸载运行这个脚本并加上 --uninstall。" \
      "Next: run miyu to start; run miyu service enable to start it at login. Upgrade with miyu upgrade; uninstall with this script and --uninstall."
}

# 卸系统包：只卸终端版的几个（miyu-agent、miyu-tui、miyu-core），桌面版留着、说一句。没装的印 0 个就回。
uninstall_system() {
  pm="$1"
  names=""
  for name in miyu-agent miyu-tui miyu-core; do
    [ -n "$(installed_version "${pm}" "${name}")" ] && names="${names} ${name}"
  done
  if [ -z "${names}" ]; then
    return 1
  fi
  # shellcheck disable=SC2086
  case "${pm}" in
    apt) as_root apt-get remove -y ${names} ;;
    dnf) as_root dnf remove -y ${names} ;;
    zypper) as_root zypper --non-interactive remove ${names} ;;
    pacman) as_root pacman -R --noconfirm ${names} ;;
  esac || die "${pm} 没有卸掉 ${names}" "${pm} didn't remove ${names}"
  [ -z "$(installed_version "${pm}" miyu-agent-desktop)" ] \
    || say "桌面版 miyu-agent-desktop 没有动；要卸的话用包管理器卸" "The desktop edition miyu-agent-desktop was left alone; remove it with your package manager"
  say "已卸载 Miyu 的系统包：${names}。数据仍然保留在 ${MIYU_HOME:-${HOME}/.miyu}，如果不再需要，可以自行删除。" \
      "Removed the Miyu system packages:${names}. Your data is still in ${MIYU_HOME:-${HOME}/.miyu}; delete it yourself if you don't need it."
}
