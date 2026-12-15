#!/bin/sh
# Release 里的 pacman 包（施工 RL-9，打包施工单 v2 第四节）：在 Arch 的容器里（root）照 `cargo xtask linux-packages` 填好的 PKGBUILD 打。
#
#   sh packaging/linux/makepkg.sh <填好的 pacman 目录> <零件目录> <放包的目录> <版本>
#
# 每份 PKGBUILD：语法对、出得了 .SRCINFO、namcap 只报已知的那一种（source_x86_64 里写 x86_64 的误报）；照 .SRCINFO 的 arch 一种一种打：
# 源文件（名字::地址）照地址最后一段从零件目录拷进来，makepkg 见到已经在的就不下载（Release 还没公开也打得了）；aarch64 在这台
# x86_64 的容器里照改了 CARCH 的 makepkg.conf 打（包里只拷现成的程序，不编、不剥符号；没有官方的 Arch ARM 容器，只打不测）。
# 依赖不装（-d）：这里只打包。打好的照我们的名字放进 <放包的目录>：<包>-<版本>-linux-<架构>.pkg.tar.zst（不分架构的写 any）。
# 文件名里的版本照这个包自己的版本（PKGBUILD 里的 `_version`，终端、网页独立发版时和核心不同，同 deb、rpm 与压缩包，施工 IR-3）；
# 没有 `_version` 的（终端版虚包）照 <版本>。
set -eu

SRC="$1"
DIST="$2"
OUT="$3"
VERSION="$4"

fail() {
  printf 'FAIL: %s\n' "$1" >&2
  exit 1
}

pacman -Sy --noconfirm --needed base-devel namcap >/dev/null
id builder >/dev/null 2>&1 || useradd -m builder
work=/home/builder/pacman
rm -rf "${work}"
cp -r "${SRC}" "${work}"
chown -R builder "${work}"
mkdir -p "${OUT}"
sed -e 's/^CARCH=.*/CARCH="aarch64"/' -e 's/^CHOST=.*/CHOST="aarch64-unknown-linux-gnu"/' /etc/makepkg.conf > /etc/makepkg-aarch64.conf
tab=$(printf '\t')

for dir in "${work}"/*; do
  name=$(basename "${dir}")
  own=$(sed -n 's/^_version=//p' "${dir}/PKGBUILD")
  [ -n "${own}" ] || own="${VERSION}"
  bash -n "${dir}/PKGBUILD" || fail "${name}：PKGBUILD 语法不对"
  su builder -c "cd '${dir}' && makepkg --printsrcinfo > .SRCINFO" || fail "${name}：出不了 .SRCINFO"
  # 照字面滤掉那一句（里面的 $CARCH 是原文，不是变量）。
  # shellcheck disable=SC2016
  warnings=$(namcap "${dir}/PKGBUILD" | grep -v -F 'Reference to x86_64 should be changed to $CARCH' || true)
  [ -z "${warnings}" ] || fail "${name}：namcap 报了 ${warnings}"
  for arch in $(sed -n "s/^${tab}arch = //p" "${dir}/.SRCINFO"); do
    if [ "${arch}" != any ] && [ ! -f "${DIST}/miyu-core-${VERSION}-linux-${arch}.tar.gz" ]; then
      echo "${name} ${arch}: 零件目录里没有这种架构，跳过"
      continue
    fi
    config=/etc/makepkg.conf
    [ "${arch}" = aarch64 ] && config=/etc/makepkg-aarch64.conf
    sed -n -e "s/^${tab}source = //p" -e "s/^${tab}source_${arch} = //p" "${dir}/.SRCINFO" | while IFS= read -r entry; do
      case "${entry}" in
        *::*) cp "${DIST}/${entry##*/}" "${dir}/${entry%%::*}" || fail "${name}：零件目录里没有 ${entry##*/}" ;;
      esac
    done
    chown -R builder "${dir}"
    su builder -c "cd '${dir}' && makepkg --config '${config}' --noconfirm --nodeps --force" || fail "${name} ${arch}：makepkg 没成"
    built=$(ls "${dir}"/*-"${arch}".pkg.tar.zst)
    suffix="${arch}"
    [ "${arch}" = any ] && suffix=any
    namcap "${built}" || true
    mv "${built}" "${OUT}/${name}-${own}-linux-${suffix}.pkg.tar.zst"
    echo "${name} ${arch}: built"
  done
done
ls -l "${OUT}"/*.pkg.tar.zst
