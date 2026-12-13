#!/usr/bin/env python3
# 桌面安装包（Windows MSI、macOS DMG）版本号换算（IR-0 方案 A）：
# 安装包版本（Windows MSI ProductVersion、macOS CFBundleShortVersionString）跟随核心发布标签（去掉开头的 v），
# 不再要求和托盘 Cargo.toml 同号；只有 miyu-applet --version 保持托盘自身版本。
# MSI 映射规则沿用 miyu-applet/packaging/version.py：
#   年减 2000、月、第几版×100 + rc（正式版末两位写 99）；
#   2026.12.0 → 26.12.99，2026.12.1-rc.1 → 26.12.101，2026.12.1-rc.10 → 26.12.110，2026.12.1 → 26.12.199。
import argparse, json, pathlib, re, sys

CALENDAR = re.compile(r'^([1-9]\d{3})\.([1-9]|1[0-2])\.(0|[1-9]\d*)(?:-rc\.([1-9]\d*))?$')


def wix(version):
    """年.月.序号(-rc.N) 换算成 MSI ProductVersion（三段数字）。"""
    m = CALENDAR.match(version)
    if not m:
        return None
    year, month, n, rc = int(m[1]), int(m[2]), int(m[3]), m[4]
    if not (2000 <= year <= 2255 and 1 <= month <= 12):
        sys.exit(f'{version}：年要在 2000～2255、月要在 1～12')
    if rc is not None and not 1 <= int(rc) <= 98:
        sys.exit(f'{version}：rc 号要在 1～98（MSI 第三段的末两位，99 留给正式版）')
    build = n * 100 + (int(rc) if rc is not None else 99)
    if build > 65535:
        sys.exit(f'{version}：一个月最多 654 版（MSI 第三段最大 65535）')
    return f'{year - 2000}.{month}.{build}'


def parse_tag(tag):
    """校验核心发布标签 v<年.月.序号> 或 v<年.月.序号>-rc.N。"""
    if not tag.startswith('v'):
        sys.exit(f'标签 {tag} 不对：要以 v 开头（例如 v2026.12.0 或 v2026.12.1-rc.1）')
    version = tag[1:]
    if not CALENDAR.match(version):
        sys.exit(f'标签 {tag} 不对：要 v<年.月.序号>（正式）或 v<年.月.序号>-rc.N（演练），月和序号不补零')
    wix(version)
    return version


def overlay(platform, version):
    if platform == 'windows':
        w = wix(version)
        data = {'version': version}
        if w:
            data['bundle'] = {'windows': {'wix': {'version': w}}}
        return data
    if platform == 'macos':
        return {'version': version}
    sys.exit(f'不支持的平台：{platform}')


def main():
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding='utf-8')
    ap = argparse.ArgumentParser(description='桌面安装包版本号换算（方案 A：安装包版本跟核心标签）')
    ap.add_argument('--tag', required=True, metavar='标签', help='核心发布标签（例如 v2026.12.0、v2026.12.1-rc.1）')
    ap.add_argument('--overlay', choices=['macos', 'windows'], help='输出给 cargo tauri bundle 的叠加配置')
    ap.add_argument('--out', help='--overlay 写到哪')
    ap.add_argument('--expect', choices=['msi', 'macos'], help='输出安装包里预期的版本号（核对用）')
    args = ap.parse_args()
    version = parse_tag(args.tag)
    if args.overlay:
        if not args.out:
            sys.exit('--overlay 要带 --out')
        data = overlay(args.overlay, version)
        pathlib.Path(args.out).write_text(json.dumps(data, ensure_ascii=False) + '\n', encoding='utf-8', newline='\n')
        print(f'{args.out}：{json.dumps(data, ensure_ascii=False)}')
    elif args.expect:
        print(wix(version) if args.expect == 'msi' else version)
    else:
        ap.print_help()


if __name__ == '__main__':
    main()
