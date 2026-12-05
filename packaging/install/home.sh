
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
