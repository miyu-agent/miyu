#!/bin/sh
# 发行页最上面的「下载」一节（施工 RL-24）：桌面版照系统一行一格、点了就下；终端版给安装脚本的命令。
# release.yml 建草稿时拼在说明最前面，发版的人整理说明时照样留着。
#
#   sh packaging/release-notes.sh <标签> <仓库> <文件所在的目录>
#
# 表里的每一个文件都要在 <文件所在的目录> 里：少了的停下报错，不发一个点不开的链接。
set -eu

tag="$1"
repo="$2"
dir="$3"
version="${tag#v}"
base="https://github.com/${repo}/releases/download/${tag}"

# 预发布的安装命令要带上预发布的参数，不然装到的是上一个正式版（还没有正式版时会报错）。
case "$tag" in
  *-*) sh_flag=" -s -- --prerelease"; ps_flag=" -Prerelease" ;;
  *) sh_flag=""; ps_flag="" ;;
esac

# 一个文件的链接：`[说明](地址)`；文件不在就停下。
link() {
  name="$1"
  label="$2"
  if [ ! -f "${dir}/${name}" ]; then
    printf '下载表里的 %s 不在 %s 里\n' "$name" "$dir" >&2
    exit 1
  fi
  printf '[%s](%s/%s)' "$label" "$base" "$name"
}

desktop="miyu-agent-desktop-${version}"
msi=$(link "${desktop}-windows-x86_64.msi" "下载 .msi")
dmg=$(link "${desktop}-macos-aarch64.dmg" "下载 .dmg")
deb="$(link "${desktop}-linux-x86_64.deb" "x86_64 .deb") · $(link "${desktop}-linux-aarch64.deb" "aarch64 .deb")"
rpm="$(link "${desktop}-linux-x86_64.rpm" "x86_64 .rpm") · $(link "${desktop}-linux-aarch64.rpm" "aarch64 .rpm")"
pkg="$(link "${desktop}-linux-x86_64.pkg.tar.zst" "x86_64 .pkg.tar.zst") · $(link "${desktop}-linux-aarch64.pkg.tar.zst" "aarch64 .pkg.tar.zst")"

cat <<EOF
## 下载

**桌面版**：装好以后从应用菜单打开，带网页界面和托盘（Windows、macOS 的还带终端界面）。安装包没有签名，第一次打开时怎么放行见[安装文档](https://github.com/${repo}/blob/main/docs/zh/guide/install.md)。

| 系统 | 下载 |
|---|---|
| Windows | ${msi} |
| macOS（Apple 芯片） | ${dmg} |
| Debian、Ubuntu | ${deb} |
| Fedora、openSUSE | ${rpm} |
| Arch Linux | ${pkg} |

**终端版**：在终端里使用，带核心和终端界面。Linux、macOS 运行：

\`\`\`sh
curl -fsSL https://shorin.xyz/miyusetup | sh${sh_flag}
\`\`\`

Windows 在 PowerShell 里运行：

\`\`\`powershell
& ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows)))${ps_flag}
\`\`\`

也可以用 Homebrew（\`brew install miyu-agent/tap/miyu-agent\`，桌面版是 \`brew install --cask miyu-agent/tap/miyu-agent-desktop\`）或者 AUR（\`paru -S miyu-agent\`，桌面版是 \`paru -S miyu-agent-desktop\`）。

EOF
