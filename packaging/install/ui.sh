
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
