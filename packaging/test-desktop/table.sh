#!/usr/bin/env bash
# 桌面版安装包真装的结果表（施工 RL-15）：每台的最后一步，前面的步骤红了也跑。读 fetch.sh、macos.sh、windows.ps1 记下的结果表
# （制表符分开的三列：✓/✗/—、项目、说明），印成一张表，也写进这一趟的摘要页。有一项 ✗、或者表是空的，退出码 1。
# 「—」是只记不判的（spctl 的结论、试打产物没有 SHA256SUMS 这些）。
#
#   bash packaging/test-desktop/table.sh <结果表> <这台的名字>
set -euo pipefail

ROWS="$1"
NAME="$2"

if [ ! -s "${ROWS}" ]; then
  echo "::error::${NAME}：一项结果都没有记下来"
  exit 1
fi

echo "── ${NAME} 结果 ──"
while IFS=$'\t' read -r mark item note; do
  printf '%s %s　%s\n' "${mark}" "${item}" "${note}"
done < "${ROWS}"

if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  {
    echo "### ${NAME}"
    echo
    echo "| | 项目 | 说明 |"
    echo "|---|---|---|"
    while IFS=$'\t' read -r mark item note; do
      printf '| %s | %s | %s |\n' "${mark}" "${item//|/\\|}" "${note//|/\\|}"
    done < "${ROWS}"
    echo
  } >> "${GITHUB_STEP_SUMMARY}"
fi

# 按字节比：macOS 的 awk 在 UTF-8 下照排序规则比字符串，✓、✗、— 会算成一样。
failed=$(LC_ALL=C awk -F '\t' '$1 == "✗"' "${ROWS}" | wc -l | tr -d ' ')
if [ "${failed}" != 0 ]; then
  echo "::error::${NAME}：${failed} 项没过"
  exit 1
fi
echo "${NAME}：全部通过"
