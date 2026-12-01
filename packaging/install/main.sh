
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
        advise_run "$(setup_command --version 2026.11.0)"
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
