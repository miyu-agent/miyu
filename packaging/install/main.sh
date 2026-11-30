
# 照参数走：卸的先看家目录那一份，再看系统包；装的 Linux 上认出包管理器、没加 --home 的装系统包，别的装进家目录。
if [ "${UNINSTALL}" = 1 ]; then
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
    [ -n "${pm}" ] || say "没有认出包管理器（apt、dnf、zypper、pacman），装进家目录" "No package manager found (apt, dnf, zypper, pacman); installing into your home folder"
  fi
  if [ -n "${pm}" ]; then
    install_system "${pm}" "${t}"
  else
    install_home "${t}"
  fi
fi
