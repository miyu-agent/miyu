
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
