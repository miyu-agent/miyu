#!/usr/bin/env python3
"""Miyu 宣传片渲染器（官网风格版）。

视觉规范照 miyu-agent.github.io 的 hero.css / chapters.css：
  只有纸面和墨色两种颜色；Martian Mono 配 Noto Sans SC；颗粒、斜线阴影、硬边卡片、方角按钮；
  首屏左文右图、章节编号、虚线条形图、安装框、代码便签。

用法：
  python3 render.py --theme light               # 渲染全片到 video_silent.mp4
  python3 render.py --theme dark --out x.mp4    # 换成官网的深色配色
  python3 render.py --frames 90,300             # 只导出这几帧的 PNG（检查用）
  python3 render.py --range 15 28 out.mp4       # 只渲染一段
"""
import argparse
import json
import math
import re
import subprocess
import sys
from functools import lru_cache
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent
TL = json.loads((HERE / "timeline.json").read_text())
LINES, SCENES, EVENTS = TL["lines"], TL["scenes"], TL["events"]
W, H, FPS = 1920, 1080, TL["fps"]
DUR = TL["dur"]
NFRAMES = int(round(DUR * FPS))
ASSETS = HERE.parent / "assets"
X0, X1 = 110, 1810  # 版心
CAP_Y = 962

# ---- 配色：官网 :root 里的纸面/墨色两套 ----
THEMES = {
    "light": dict(paper=(246, 247, 248), ink=(13, 14, 16), mute=(111, 115, 122), faint=(180, 183, 188),
                  line=(223, 225, 228), panel=(236, 238, 240), card=(255, 255, 255), edge_a=0.16, hatch=0.50, grain=4.0),
    "dark": dict(paper=(10, 11, 12), ink=(236, 238, 240), mute=(135, 139, 146), faint=(72, 75, 80),
                 line=(34, 36, 40), panel=(21, 22, 24), card=(16, 17, 19), edge_a=0.14, hatch=0.35, grain=7.0),
}
_ap = argparse.ArgumentParser(add_help=False)
_ap.add_argument("--theme", default="light")
THEME = _ap.parse_known_args()[0].theme
T = THEMES[THEME]
T["edge"] = tuple(round(c + (i - c) * T["edge_a"]) for c, i in zip(T["card"], T["ink"]))
T["halo"] = tuple(round(c + (i - c) * 0.07) for c, i in zip(T["paper"], T["ink"]))

MONO = str(HERE / "fonts" / "MartianMono-VF.ttf")
NOTO = "/usr/share/fonts/noto-cjk/NotoSansCJK-%s.ttc"
CJK_NAME = {"r": "Regular", "m": "Medium", "b": "Bold", "k": "Black"}
WGHT = {"r": 400, "m": 500, "b": 700, "k": 800}
CJK_RE = re.compile(r"[\u2e80-\u9fff\u3000-\u303f\uff00-\uffef]")
ARROWS = "↗↓→"


@lru_cache(maxsize=512)
def _arrow_img(ch, size, color):
    ss = 4
    w, h = int(size * 1.0), int(round(1.12 * size)) + 4
    im = Image.new("RGBA", (w * ss, h * ss), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    th = max(2, round(size * 0.085)) * ss
    L = size * 0.56 * ss
    cx, cy = size * 0.36 * ss, (2 + 0.88 * size - 0.34 * size) * ss
    hh = size * 0.24 * ss
    c = tuple(color) + (255,)
    if ch == "↓":
        d.line((cx, cy - L / 2, cx, cy + L / 2), fill=c, width=th)
        d.line((cx - hh, cy + L / 2 - hh, cx, cy + L / 2), fill=c, width=th)
        d.line((cx + hh, cy + L / 2 - hh, cx, cy + L / 2), fill=c, width=th)
    elif ch == "→":
        d.line((cx - L / 2, cy, cx + L / 2, cy), fill=c, width=th)
        d.line((cx + L / 2 - hh, cy - hh, cx + L / 2, cy), fill=c, width=th)
        d.line((cx + L / 2 - hh, cy + hh, cx + L / 2, cy), fill=c, width=th)
    else:  # ↗
        d.line((cx - L * 0.42, cy + L * 0.42, cx + L * 0.42, cy - L * 0.42), fill=c, width=th)
        d.line((cx + L * 0.42 - hh * 1.2, cy - L * 0.42, cx + L * 0.42, cy - L * 0.42), fill=c, width=th)
        d.line((cx + L * 0.42, cy - L * 0.42 + hh * 1.2, cx + L * 0.42, cy - L * 0.42), fill=c, width=th)
    return im.resize((w, h), Image.LANCZOS)


# ---------------------------------------------------------------- 文字
@lru_cache(maxsize=None)
def _mono(size, wght, wdth):
    f = ImageFont.truetype(MONO, size)
    f.set_variation_by_axes([wght, wdth])
    return f


@lru_cache(maxsize=None)
def _cjk(size, w):
    return ImageFont.truetype(NOTO % CJK_NAME[w], size, index=2)


def _runs(text, latin):
    """中文用 Noto Sans SC；英文和数字用 latin 指定的字体；空格跟着前一个字。"""
    runs, cur, buf = [], None, ""
    for ch in text:
        kind = "arrow" if ch in ARROWS else (cur or "cjk") if ch == " " else ("cjk" if CJK_RE.match(ch) else latin)
        if kind != cur and buf:
            runs.append((cur, buf))
            buf = ""
        cur = kind
        buf += ch
    if buf:
        runs.append((cur, buf))
    return runs


@lru_cache(maxsize=16384)
def text_img(text, size, weight, color, latin="mono", tracking=0.0, wdth=112):
    """单行文字图。高度固定为 1.12em，基线在 0.88em 处，所以按图高居中就是按字形居中。"""
    fonts = {"cjk": _cjk(size, weight), "sans": _cjk(size, weight), "mono": _mono(size, WGHT[weight], wdth)}
    pos, x = [], 0.0
    for kind, s in _runs(text, latin):
        f = fonts.get(kind)
        if f is None:  # 箭头
            pos.append((x, kind, s))
            x += size
            continue
        if tracking:
            for ch in s:
                pos.append((x, kind, ch))
                x += f.getlength(ch) + tracking * size
            x -= tracking * size
        else:
            pos.append((x, kind, s))
            x += f.getlength(s)
    im = Image.new("RGBA", (max(1, int(math.ceil(x)) + 4), int(round(1.12 * size)) + 4), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    for px, kind, s in pos:
        if kind == "arrow":
            im.alpha_composite(_arrow_img(s, size, color), (2 + int(round(px)), 0))
        else:
            d.text((2 + px, 2 + round(0.88 * size)), s, font=fonts[kind], fill=tuple(color) + (255,), anchor="ls")
    return im


def tw(text, size, weight="b", latin="mono", tracking=0.0, wdth=112):
    return text_img(text, size, weight, T["ink"], latin, tracking, wdth).width - 4


def txt(frame, text, x, y, size, color=None, weight="b", latin="mono", tracking=0.0, alpha=1.0, anchor="lt", wdth=112):
    if not text:
        return 0
    im = text_img(text, size, weight, tuple(T["ink"] if color is None else color), latin, tracking, wdth)
    put(frame, im, x, y, alpha, anchor)
    return im.width - 4


# ---------------------------------------------------------------- 小工具
def clamp(x, lo=0.0, hi=1.0):
    return lo if x < lo else hi if x > hi else x


def prog(t, start, dur):
    return clamp((t - start) / dur) if dur > 0 else (1.0 if t >= start else 0.0)


def ease_out(x):
    x = clamp(x)
    return 1 - (1 - x) ** 3


def ease_io(x):
    x = clamp(x)
    return 4 * x**3 if x < 0.5 else 1 - (-2 * x + 2) ** 3 / 2


def ease_back(x):
    x = clamp(x)
    c1 = 1.70158
    c3 = c1 + 1
    return 1 + c3 * (x - 1) ** 3 + c1 * (x - 1) ** 2


def rise(t, t0, dur=0.6, dy=18):
    """官网 .rv 的入场：淡入并上移。返回 (不透明度, 纵向偏移)。"""
    p = ease_out(prog(t, t0, dur))
    return p, (1 - p) * dy


def put(frame, img, x, y, alpha=1.0, anchor="lt"):
    if alpha <= 0.004:
        return
    if alpha < 0.996:
        img = img.copy()
        img.putalpha(img.getchannel("A").point(lambda v: int(v * alpha)))
    if anchor == "c":
        x -= img.width / 2
        y -= img.height / 2
    elif anchor == "ct":
        x -= img.width / 2
    elif anchor == "rt":
        x -= img.width
    elif anchor == "rm":
        x -= img.width
        y -= img.height / 2
    elif anchor == "lm":
        y -= img.height / 2
    x, y = int(round(x)), int(round(y))
    sx, sy = max(0, -x), max(0, -y)
    ex, ey = min(img.width, frame.width - x), min(img.height, frame.height - y)
    if ex <= sx or ey <= sy:
        return
    if (sx, sy, ex, ey) != (0, 0, img.width, img.height):
        img = img.crop((sx, sy, ex, ey))
    frame.alpha_composite(img, (x + sx, y + sy))


def scaled(img, s):
    if abs(s - 1) < 1e-3:
        return img
    return img.resize((max(1, int(round(img.width * s))), max(1, int(round(img.height * s)))), Image.BICUBIC)


def pop(frame, img, cx, cy, t, t0, dur=0.45, s0=0.72):
    """硬边卡片的弹出。"""
    p = prog(t, t0, dur)
    if p <= 0:
        return
    put(frame, scaled(img, s0 + (1 - s0) * ease_back(p)), cx, cy, clamp(p * 3), anchor="c")


def panel(w, h, fill, border=None, bw=2, shadow=None, off=0):
    """方角面板，可带硬边投影（官网的 box-shadow: 4px 4px 0）。"""
    im = Image.new("RGBA", (w + off, h + off), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    if shadow is not None:
        d.rectangle((off, off, w + off - 1, h + off - 1), fill=tuple(shadow) + (255,))
    d.rectangle((0, 0, w - 1, h - 1), fill=tuple(fill) + (255,), outline=(tuple(border) + (255,)) if border is not None else None, width=bw)
    return im


@lru_cache(maxsize=256)
def hatch(w, h, color, alpha):
    """135° 斜线（官网截图后面的 repeating-linear-gradient）。"""
    yy, xx = np.mgrid[0:h, 0:w]
    m = ((xx + yy) % 11.2) < 2.2
    arr = np.zeros((h, w, 4), np.uint8)
    arr[..., :3] = color
    arr[..., 3] = m * alpha
    return Image.fromarray(arr, "RGBA")


@lru_cache(maxsize=4096)
def dashes(w, h, color):
    """条形图里别人家的虚线条（官网 .bar）。"""
    yy, xx = np.mgrid[0:h, 0:w]
    m = (xx % 19) < 8
    arr = np.zeros((h, w, 4), np.uint8)
    arr[..., :3] = color
    arr[..., 3] = m * 255
    return Image.fromarray(arr, "RGBA")


@lru_cache(maxsize=128)
def soft_shadow(w, h, blur=40, alpha=90):
    pad = blur * 2
    im = Image.new("RGBA", (w + 2 * pad, h + 2 * pad), (0, 0, 0, 0))
    ImageDraw.Draw(im).rectangle((pad, pad, pad + w, pad + h), fill=(0, 0, 0, alpha))
    return im.filter(ImageFilter.GaussianBlur(blur))


# ---------------------------------------------------------------- 静态素材
@lru_cache(maxsize=None)
def logo(size):
    return Image.open(ASSETS / "miyu-logo.png").convert("RGBA").resize((size, size), Image.LANCZOS)


@lru_cache(maxsize=None)
def background():
    rng = np.random.default_rng(7)
    arr = np.empty((H, W, 4), np.uint8)
    arr[..., :3] = T["paper"]
    arr[..., 3] = 255
    noise = rng.normal(0, T["grain"], (H, W, 1))
    arr[..., :3] = np.clip(arr[..., :3].astype(np.float32) + noise, 0, 255).astype(np.uint8)
    return Image.fromarray(arr, "RGBA")


def cover(im, w, h):
    s = max(w / im.width, h / im.height)
    im = im.resize((int(math.ceil(im.width * s)), int(math.ceil(im.height * s))), Image.LANCZOS)
    x, y = (im.width - w) // 2, (im.height - h) // 2
    return im.crop((x, y, x + w, y + h))


@lru_cache(maxsize=None)
def shot(kind, w, h):
    name = {"web": "web-use.webp", "tui": "tui-use.webp"}[kind]
    return cover(Image.open(ASSETS / name).convert("RGB"), w, h)


def zoomed(im, z):
    if abs(z - 1) < 1e-4:
        return im
    bw, bh = im.size
    cw, ch = bw / z, bh / z
    return im.resize((bw, bh), Image.BILINEAR, box=((bw - cw) / 2, (bh - ch) / 2, (bw + cw) / 2, (bh + ch) / 2))


def framed(im, caption=None, tilt=0.0):
    """截图加细边、左上角的标签、斜线阴影（官网 .frame）。"""
    w, h = im.size
    body = Image.new("RGBA", (w + 4, h + 4), T["card"] + (255,))
    body.paste(im, (2, 2))
    ImageDraw.Draw(body).rectangle((0, 0, w + 3, h + 3), outline=T["edge"] + (255,), width=2)
    tab_h = 0
    if caption:
        cap = text_img(caption, 20, "b", T["paper"], "mono")
        tab = Image.new("RGBA", (cap.width + 22, cap.height + 10), T["ink"] + (255,))
        tab.alpha_composite(cap, (11, 5))
        tab_h = tab.height
    off = 19
    out = Image.new("RGBA", (w + 4 + off, h + 4 + off + tab_h), (0, 0, 0, 0))
    out.alpha_composite(hatch(w + 4, h + 4, T["ink"], int(255 * T["hatch"])), (off, off + tab_h))
    out.alpha_composite(body, (0, tab_h))
    if caption:
        out.alpha_composite(tab, (0, 0))
    if abs(tilt) > 0.02:
        out = out.rotate(tilt, resample=Image.BICUBIC, expand=True)
    return out


# ---------------------------------------------------------------- 组件
@lru_cache(maxsize=512)
def button(label, solid, size=22):
    t = text_img(label, size, "b", T["paper"] if solid else T["ink"], "mono")
    w, h = t.width + 56, t.height + 36
    im = panel(w, h, T["ink"] if solid else T["card"], T["ink"], 2)
    im.alpha_composite(t, (28, 18))
    return im


@lru_cache(maxsize=1024)
def install_box(w, cmd, tabs, label, size=21):
    """官网的安装框：黑底标签 + 页签 + $ 命令 + copy。cmd 是已经敲出来的若干行。"""
    hh = 42
    h = hh + 28 + len(cmd) * 36 + 20
    im = panel(w, h, T["card"], T["line"], 2)
    d = ImageDraw.Draw(im)
    lab = text_img(" ".join(label), 19, "b", T["paper"], "mono")
    lw = lab.width + 30
    d.rectangle((2, 2, lw, hh), fill=T["ink"] + (255,))
    im.alpha_composite(lab, (17, 2 + (hh - 2 - lab.height) // 2))
    x = lw
    for zh, en, sel in tabs:
        t = text_img(f"{zh} {en}" if en else zh, 18, "m", T["ink"] if sel else T["mute"], "mono")
        tw_ = t.width + 36
        if sel:
            d.rectangle((x, 2, x + tw_, hh), fill=T["panel"] + (255,))
        d.line((x + tw_, 2, x + tw_, hh), fill=T["line"] + (255,), width=2)
        im.alpha_composite(t, (x + 18, 2 + (hh - 2 - t.height) // 2))
        x += tw_
    d.line((2, hh, w - 2, hh), fill=T["line"] + (255,), width=2)
    y = hh + 14 + 18
    for i, ln in enumerate(cmd):
        xx = 22
        if i == 0:
            pr = text_img("$", size, "r", T["faint"], "mono", wdth=87.5)
            im.alpha_composite(pr, (xx, y - pr.height // 2))
            xx += pr.width + 12
        t = text_img(ln, size, "m", T["ink"], "mono", wdth=87.5)
        im.alpha_composite(t, (xx, y - t.height // 2))
        y += 36
    cp = text_img("copy", 16, "r", T["mute"], "mono")
    cw = cp.width + 22
    d.rectangle((w - 22 - cw, hh + 18, w - 22, hh + 18 + cp.height + 14), outline=T["line"] + (255,), width=2)
    im.alpha_composite(cp, (w - 22 - cw + 11, hh + 18 + 7))
    return im


TABS_SCRIPT = (("安装脚本", "Script", True), ("Windows", None, False), ("AUR", None, False), ("Homebrew", None, False))
LABEL_TERMINAL = (">_", "终端版", "Terminal")
LABEL_SCRIPT = (">_", "安装脚本", "Script")
LABEL_PKG = (">_", "软件包", "Packages")


def typed(lines, n):
    """按已经敲出的字数截断多行命令。"""
    out = []
    for ln in lines:
        k = min(len(ln), max(0, n))
        out.append(ln[:k])
        n -= len(ln)
    return tuple(out)


@lru_cache(maxsize=512)
def chip(label, size=24, mono=False):
    t = text_img(label, size, "r", T["mute"], "mono" if mono else "sans")
    im = panel(t.width + 40, t.height + 20, T["card"], T["line"], 2)
    im.alpha_composite(t, (20, 10))
    return im


def nav(layer, alpha=1.0):
    put(layer, logo(40), X0, 36, alpha)
    txt(layer, "Miyu", X0 + 52, 40, 24, weight="b", tracking=-0.02, alpha=alpha)
    txt(layer, "2026.12.0", X1, 44, 19, T["mute"], "r", alpha=alpha, anchor="rt")


def chapter_head(layer, t, t0, num, zh, en, h2, h2_en, en_below=False):
    """章节头：细线、编号 + 中英名、900 字重的大标题。"""
    a, dy = rise(t, t0 + 0.05, 0.5)
    d = ImageDraw.Draw(layer)
    d.rectangle((X0, 118, X1, 119), fill=T["line"] + (255,))
    nb = text_img(num, 20, "b", T["paper"], "mono")
    box = Image.new("RGBA", (nb.width + 20, nb.height + 6), T["ink"] + (255,))
    box.alpha_composite(nb, (10, 3))
    put(layer, box, X0, 142 + dy, a)
    x = X0 + box.width + 14
    x += txt(layer, zh, x, 146 + dy, 22, T["mute"], "m", latin="sans", tracking=0.12, alpha=a) + 16
    txt(layer, en.upper(), x, 148 + dy, 20, T["mute"], "r", tracking=0.18, alpha=a)
    a2, dy2 = rise(t, t0 + 0.13, 0.55)
    w = txt(layer, h2, X0, 196 + dy2, 60, weight="k", latin="sans", alpha=a2)
    if en_below:
        txt(layer, h2_en, X0, 276 + dy2, 30, weight="b", latin="sans", alpha=a2)
    else:
        txt(layer, h2_en, X0 + w + 28, 196 + dy2 + 26, 30, weight="b", latin="sans", alpha=a2)


# ---------------------------------------------------------------- 镜头 1：首屏
def scene1(layer, t, sa):
    x = X0
    nav(layer, ease_out(prog(t, 0.2, 0.5)))
    a, dy = rise(t, 0.35)
    d = ImageDraw.Draw(layer)
    d.ellipse((x, 172 + dy, x + 26, 198 + dy), fill=T["halo"] + (255,))
    d.ellipse((x + 6, 178 + dy, x + 20, 192 + dy), fill=T["ink"] + (255,))
    txt(layer, "MIYU AGENT HARNESS", x + 38, 170 + dy, 22, T["mute"], "r", tracking=0.24, alpha=a)

    a, dy = rise(t, 0.43, 0.75)
    size = 200
    h1 = text_img("Miyu", size, "k", T["ink"], "mono", -0.06)
    put(layer, h1, x - 8, 214 + dy, a)
    if (t % 1.06) < 0.53 and t > 0.9:  # 官网标题后面的方块光标
        cx = x - 8 + h1.width + 10
        ImageDraw.Draw(layer).rectangle((cx, 214 + dy + 2 + round(0.12 * size), cx + round(0.42 * size), 214 + dy + 2 + round(0.90 * size)), fill=T["ink"] + (255,))

    a, dy = rise(t, 0.51)
    xx = x
    for i, word in enumerate(["用户友好", "极致轻量", "功能完备"]):
        if i:
            xx += txt(layer, "/", xx + 16, 458 + dy, 40, T["faint"], "r", latin="sans", alpha=a) + 32
        xx += txt(layer, word, xx, 452 + dy, 44, weight="k", latin="sans", alpha=a)
    txt(layer, "User-friendly / Ultra-light / Full-featured", x, 516 + dy, 32, weight="r", latin="sans", alpha=a)

    a, dy = rise(t, 0.59)
    b1, b2 = button("下载 Linux 桌面版 ↓", True), button("快速上手 →", False)
    put(layer, b1, x, 580 + dy, a)
    put(layer, b2, x + b1.width + 16, 580 + dy, a)

    a, dy = rise(t, 0.67)
    put(layer, install_box(780, ("curl -fsSL https://shorin.xyz/miyusetup | sh",), TABS_SCRIPT, LABEL_TERMINAL, 20), x, 690 + dy, a)
    txt(layer, "开源 AGPL-3.0", x, 838 + dy, 19, T["mute"], "r", alpha=a)
    txt(layer, "GitHub ↗", x + 190, 838 + dy, 19, T["mute"], "r", alpha=a)

    # 右栏：两张倾斜的预览图（网页在前、终端在后），飞进来时转正
    vx, vy, vw, vh = 1000, 150, 840, 700
    for kind, cap, wfrac, left, top, tilt, t0, fr, to in (
        ("tui", "终端界面 Terminal UI", 0.74, 0.26, 0.03, 3.5, 0.75, (0.10, -0.14, 12), (0, 0, 0)),
        ("web", "网页界面 Web UI", 0.82, 0.0, 0.40, -3.0, 0.95, (-0.08, 0.22, -12), (0, 0, 0)),
    ):
        p = prog(t, t0, 1.0)
        if p <= 0:
            continue
        e = ease_back(p)
        w = int(vw * wfrac)
        im = framed(shot(kind, w, int(round(w / 1.86))), cap, tilt + (1 - e) * to[2])
        cx = vx + left * vw + w / 2 + (1 - e) * fr[0] * vw
        cy = vy + top * vh + w / 3.72 / 2 + (1 - e) * fr[1] * vh
        put(layer, soft_shadow(w, int(w / 1.86)), cx - w / 2 - 80, cy - w / 3.72 / 2 - 80 + 30, clamp(p * 2) * 0.8)
        put(layer, im, cx, cy, clamp(p * 2.5), anchor="c")
    # 左上角那张硬边小卡片（官网 .card.c1）
    p = prog(t, 1.9, 0.5)
    if p > 0:
        b = text_img("开箱即用", 24, "b", T["ink"], "sans")
        e1 = text_img("Ready out of the box", 16, "r", T["mute"], "mono")
        e2 = text_img("memory · subagents · skills · mcp", 16, "r", T["mute"], "mono")
        cw = max(b.width, e1.width, e2.width) + 40
        c1 = panel(cw, 112, T["card"], T["ink"], 2, T["ink"], 7)
        c1.alpha_composite(b, (20, 14))
        c1.alpha_composite(e1, (20, 52))
        c1.alpha_composite(e2, (20, 78))
        put(layer, scaled(c1, 0.7 + 0.3 * ease_back(p)).rotate(-4, resample=Image.BICUBIC, expand=True), vx - 25 + cw / 2, vy + 77 + 56, clamp(p * 3), anchor="c")


# ---------------------------------------------------------------- 镜头 2：界面
def scene2(layer, t, sa):
    s = SCENES["s2"]
    chapter_head(layer, t, s["start"], "01", "界面", "Interfaces", "网页和终端，两套界面。", "Web and terminal. Two clean interfaces.")
    a, dy = rise(t, s["start"] + 0.25)
    txt(layer, "网页界面在浏览器里，", X0, 330 + dy, 28, T["mute"], "r", latin="sans", alpha=a)
    txt(layer, "终端界面在命令行里。", X0, 374 + dy, 28, T["mute"], "r", latin="sans", alpha=a)
    a, dy = rise(t, s["start"] + 0.35)
    txt(layer, "配色自动切换，", X0, 446 + dy, 28, T["mute"], "r", latin="sans", alpha=a)
    txt(layer, "无缝融入桌面主题。", X0, 490 + dy, 28, T["mute"], "r", latin="sans", alpha=a)
    # 右侧的截图：进场时带着 -2.5° 的倾斜，落位后转正（官网 .rise）
    fw, fh = 1000, 538
    cx, cy = 1290, 585
    t0 = EVENTS["s2_tui"]
    for kind, cap, t_in, t_out, tilt in (("web", "网页界面 Web UI", EVENTS["s2_web"] + 0.2, t0 - 0.1, -2.5), ("tui", "终端界面 Terminal UI", t0, s["end"] + 1, 2.5)):
        p = prog(t, t_in, 1.0)
        if p <= 0 or t >= t_out + 0.5:
            continue
        al = clamp(p * 2.5) * (1 - prog(t, t_out, 0.45))
        if al <= 0:
            continue
        z = 1.0 + 0.045 * prog(t, t_in, max(0.1, s["end"] - t_in))
        im = framed(zoomed(shot(kind, fw, fh), z), cap, tilt * (1 - ease_back(p)))
        put(layer, soft_shadow(fw, fh), cx - fw / 2 - 80, cy - fh / 2 - 80 + 30, al * 0.8)
        put(layer, im, cx, cy + (1 - ease_out(p)) * 48, al, anchor="c")


# ---------------------------------------------------------------- 镜头 3：轻量
PERF = [
    {"title": "内存", "en": "Memory", "fmt": lambda v: f"{v:,.1f} MiB",
     "rows": [("Miyu", 20.1), ("jcode", 97.0), ("Claude Code", 294.9), ("opencode", 461.4), ("ZCode", 2314.5)]},
    {"title": "CPU", "en": "CPU", "fmt": lambda v: f"{v:.3f}%",
     "rows": [("Miyu", 0.086), ("Claude Code", 0.140), ("opencode", 0.244), ("codex", 0.411), ("ZCode", 0.965)]},
    {"title": "安装占用", "en": "Install size", "fmt": lambda v: f"{v:,.1f} MiB",
     "rows": [("Miyu", 65.8), ("jcode", 148.4), ("opencode", 262.9), ("Claude Code", 609.3), ("dsh", 1398.6)]},
]


def scene3(layer, t, sa):
    s = SCENES["s3"]
    chapter_head(layer, t, s["start"], "02", "轻量", "Lightweight", "占用极低，极速运行。", "Tiny footprint. Fast all the way.")
    colw, gap, y0 = 540, 45, 330
    for i, p in enumerate(PERF):
        t0 = EVENTS["s3_panels"][i]
        a, dy = rise(t, t0 - 0.3, 0.5)
        if a <= 0:
            continue
        x, y = X0 + i * (colw + gap), y0 + dy
        w = txt(layer, p["title"], x, y, 28, weight="b", latin="sans", alpha=a)
        txt(layer, p["en"], x + w + 14, y + 6, 20, T["mute"], "r", alpha=a)
        vmax = max(v for _, v in p["rows"])
        bx, maxw, bh = x + 196, 150, 26
        for r, (name, val) in enumerate(p["rows"]):
            ry = y + 62 + r * 62
            me = name == "Miyu"
            g = ease_out(prog(t, t0 + r * 0.1, 1.1))
            txt(layer, name, x, ry, 20, T["ink"] if me else T["mute"], "b" if me else "r", alpha=a)
            bw = max(3, int(maxw * val / vmax * g))
            if me:
                ImageDraw.Draw(layer).rectangle((bx, ry + 2, bx + bw, ry + 2 + bh), fill=T["ink"] + (255,))
            else:
                put(layer, dashes(bw, bh, T["faint"]), bx, ry + 2, a)
            txt(layer, p["fmt"](val * g), bx + bw + 12, ry + 1, 19, T["ink"] if me else T["mute"], "b" if me else "r", alpha=a)
        ay = y + 62 + 5 * 62 + 4
        d = ImageDraw.Draw(layer)
        d.rectangle((x, ay, x + colw - 20, ay + 1), fill=T["line"] + (255,))
        for k in range(3):
            tx = bx + maxw * k / 2
            d.rectangle((tx, ay, tx + 1, ay + 8), fill=T["faint"] + (255,))
            lab = p["fmt"](vmax * k / 2).replace(" MiB", "").replace("%", "")
            txt(layer, lab, tx, ay + 12, 16, T["faint"], "r", alpha=a, anchor="ct")
    a, _ = rise(t, EVENTS["s3_panels"][0] + 0.3, 0.6)
    txt(layer, "14 款 Harness 在同一台机器、同一套条件下，各自照同一段真实的使用记录干 30 分钟活。越少越好。", X0, 826, 20, T["faint"], "r", latin="sans", alpha=a)
    txt(layer, "数据来源：LiteMiyu 基准测试", X0, 858, 18, T["faint"], "r", latin="sans", alpha=a)


# ---------------------------------------------------------------- 镜头 4：开箱即用
FEATURES = [
    ("记忆", "开箱即用，随你一起成长"),
    ("知识库", "一套供 AI 查阅的资料"),
    ("子代理", "把一件事交代给另一个会话"),
    ("跨会话通讯", "别的会话能发话、看忙闲"),
    ("Loop", "每隔几分钟检查一次东西"),
    ("Skills", "一套做事的方法，可以用 $ 点名"),
    ("MCP", "接入一个现成的 MCP 服务"),
]
FW_, FH_ = 400, 170


@lru_cache(maxsize=None)
def feature_grp(i):
    name, desc = FEATURES[i]
    im = panel(FW_, FH_, T["card"], T["line"], 2)
    ImageDraw.Draw(im).rectangle((2, 2, FW_ - 3, 60), fill=T["panel"] + (255,))
    im.alpha_composite(text_img(name, 30, "b", T["ink"], "sans"), (22, 14))
    idx = text_img(f"{i + 1:02d}", 20, "r", T["mute"], "mono")
    im.alpha_composite(idx, (FW_ - 22 - idx.width, 22))
    im.alpha_composite(text_img(desc, 24, "r", T["mute"], "sans"), (22, 92))
    return im


@lru_cache(maxsize=None)
def stamp_img():
    im = panel(FW_, FH_, T["ink"])
    t = text_img("开箱即用", 52, "k", T["paper"], "sans")
    im.alpha_composite(t, (FW_ // 2 - t.width // 2, 30))
    e = text_img("READY OUT OF THE BOX", 17, "r", T["paper"], "mono", 0.14)
    im.alpha_composite(e, (FW_ // 2 - e.width // 2, 112))
    return im


def scene4(layer, t, sa):
    s = SCENES["s4"]
    chapter_head(layer, t, s["start"], "03", "开箱即用", "Ready out of the box", "该有的都有，开箱即用。", "Everything you need, ready out of the box.")
    x0 = (W - (4 * FW_ + 3 * 30)) // 2
    for i, c in enumerate(EVENTS["s4_chips"]):
        cx = x0 + (i % 4) * (FW_ + 30) + FW_ / 2
        cy = 320 + (i // 4) * (FH_ + 30) + FH_ / 2
        pop(layer, feature_grp(i), cx, cy, t, c["t"])
    pop(layer, stamp_img(), x0 + 3 * (FW_ + 30) + FW_ / 2, 320 + FH_ + 30 + FH_ / 2, t, EVENTS["s4_stamp"], dur=0.5, s0=0.6)
    a, dy = rise(t, EVENTS["s4_stamp"] + 0.7, 0.6)
    x = X0 + txt(layer, "还有", X0, 752 + dy, 24, T["mute"], "r", latin="sans", alpha=a) + 18
    for lab in ["后台命令", "定时任务", "人格与预设", "权限与沙盒", "主题包"]:
        c = chip(lab)
        put(layer, c, x, 744 + dy, a)
        x += c.width + 10


# ---------------------------------------------------------------- 镜头 5：软件市场
@lru_cache(maxsize=None)
def pkg_row(i):
    c = EVENTS["s5_cards"][i]
    im = panel(790, 64, T["card"], T["line"], 2)
    im.alpha_composite(text_img(c["name"], 28, "b", T["ink"], "sans"), (22, 14))
    idt = text_img(c["id"], 20, "r", T["mute"], "mono")
    pill = panel(idt.width + 24, idt.height + 10, T["card"], T["line"], 2)
    pill.alpha_composite(idt, (12, 5))
    im.alpha_composite(pill, (292, 16))
    im.alpha_composite(text_img(c["desc"], 22, "r", T["mute"], "sans"), (430, 18))
    return im


SNIP = [
    [("# my_ext.py", "c")],
    [("@ext.tool", "k"), ("(", "m"), ('"hello_greet"', "s"), (",", "m")],
    [("        ", "m"), ('"Greet someone by name."', "s"), (", schema)", "m")],
    [("def ", "k"), ("greet", "m"), ("(args, call):", "m")],
    [("    return ", "k"), ('f"Hello, {args[\'name\']}!"', "s")],
]


@lru_cache(maxsize=None)
def snip_img():
    size = 21
    h = len(SNIP) * 38 + 48
    im = panel(620, h, T["card"], T["ink"], 2, T["ink"], 7)
    for li, parts in enumerate(SNIP):
        x = 26
        for s, kind in parts:
            col = {"k": T["ink"], "s": T["ink"], "m": T["mute"], "c": T["faint"]}[kind]
            t = text_img(s, size, "b" if kind in ("k", "s") else "r", col, "mono", wdth=87.5)
            im.alpha_composite(t, (x, 24 + li * 38))
            x += t.width - 4
    return im


def scene5(layer, t, sa):
    s = SCENES["s5"]
    chapter_head(layer, t, s["start"], "04", "软件市场", "Packages", "高度可自定义，从软件市场发现更多扩展软件。",
                 "Make it yours. Find more extensions in the market, or build your own.", en_below=True)
    cmd = "miyu pkg install embed"
    n = int(len(cmd) * prog(t, EVENTS["s5_type"], 0.9))
    a, dy = rise(t, s["start"] + 0.3, 0.5)
    put(layer, install_box(790, (cmd[:n],), (("安装", "Install", True),), LABEL_PKG), X0, 350 + dy, a)
    for i, c in enumerate(EVENTS["s5_cards"]):
        pop(layer, pkg_row(i), X0 + 395, 500 + i * 74 + 32, t, c["t"], s0=0.85)
    a, dy = rise(t, EVENTS["s5_more"], 0.6)
    txt(layer, "软件包还能接入通讯平台、语音输入、语音助手", X0, 800 + dy, 30, weight="m", latin="sans", alpha=a)
    # 右栏：代码便签（官网 .snip）
    if a > 0:
        put(layer, snip_img().rotate(-1.2, resample=Image.BICUBIC, expand=True), 1330, 480 + dy, a, anchor="c")
        x = 1000
        for lab in ["Python SDK", "Rust SDK"]:
            c = chip(lab, 20, mono=True)
            put(layer, c, x, 640 + dy, a)
            x += c.width + 10
        txt(layer, "几行代码就是一件新工具。", 1000, 706 + dy, 26, T["mute"], "r", latin="sans", alpha=a)


# ---------------------------------------------------------------- 镜头 6：下载
OS_CARDS = [
    ("curl -fsSL", "  https://shorin.xyz/miyusetup", "  | sh"),
    ("brew install", "  miyu-agent/tap/miyu-agent"),
    ("irm https://shorin.xyz/", "  miyusetupforwindows | iex"),
]
PC_W, PC_H = 540, 490


@lru_cache(maxsize=None)
def pcard(i):
    c = EVENTS["s6_cards"][i]
    im = panel(PC_W, PC_H, T["card"], T["line"], 2, T["panel"], 13)
    im.alpha_composite(text_img(c["os"], 56, "k", T["ink"], "mono", -0.04), (38, 34))
    im.alpha_composite(text_img(c["sub"], 24, "r", T["mute"], "sans"), (40, 112))
    b = button("下载 ↓", True, 20)
    im.alpha_composite(b, (38, PC_H - 38 - b.height))
    im.alpha_composite(text_img("GitHub ↗", 20, "r", T["mute"], "mono"), (38 + b.width + 22, PC_H - 38 - b.height // 2 - 14))
    return im


def scene6(layer, t, sa):
    s = SCENES["s6"]
    chapter_head(layer, t, s["start"], "05", "下载", "Download", "三个平台，装完即用。", "Three platforms. Install and go.")
    x0 = (W - (3 * PC_W + 2 * 45)) // 2
    for i, c in enumerate(EVENTS["s6_cards"]):
        p = prog(t, c["t"], 0.45)
        if p <= 0:
            continue
        x = x0 + i * (PC_W + 45)
        put(layer, scaled(pcard(i), 0.85 + 0.15 * ease_back(p)), x + PC_W / 2, 310 + PC_H / 2, clamp(p * 3), anchor="c")
        lines = OS_CARDS[i]
        total = sum(len(l) for l in lines)
        n = int(total * prog(t, EVENTS["s6_type"] + i * 0.35, 1.1))
        put(layer, install_box(PC_W - 76, typed(lines, n), (), LABEL_SCRIPT, 20), x + 38, 310 + 176, clamp(p * 3))
    a, dy = rise(t, EVENTS["s6_type"] + 1.6, 0.6)
    txt(layer, "另有桌面版：系统托盘 + 网页界面，从应用菜单打开", x0, 846 + dy, 26, T["mute"], "r", latin="sans", alpha=a)


# ---------------------------------------------------------------- 镜头 7：收尾
def scene7(layer, t, sa):
    s = SCENES["s7"]["start"]
    p = prog(t, s + 0.2, 0.7)
    if p > 0:
        put(layer, scaled(logo(120), 0.7 + 0.3 * ease_back(p)), 960, 196, clamp(p * 2.5), anchor="c")
    a, dy = rise(t, s + 0.5)
    d = ImageDraw.Draw(layer)
    d.ellipse((960 - 13, 274 + dy, 960 + 13, 300 + dy), fill=T["halo"] + (255,))
    d.ellipse((960 - 7, 280 + dy, 960 + 7, 294 + dy), fill=T["ink"] + (255,))
    txt(layer, "MIYU AGENT HARNESS", 960, 272 + dy, 22, T["mute"], "r", tracking=0.24, alpha=a, anchor="ct")
    a, dy = rise(t, s + 0.6, 0.7)
    size = 190
    h1 = text_img("Miyu", size, "k", T["ink"], "mono", -0.06)
    put(layer, h1, 960, 330 + dy, a, anchor="ct")
    if (t % 1.06) < 0.53:
        cx = 960 + h1.width / 2 + 8
        ImageDraw.Draw(layer).rectangle((cx, 330 + dy + 2 + round(0.12 * size), cx + round(0.42 * size), 330 + dy + 2 + round(0.90 * size)), fill=T["ink"] + (255,))
    a, dy = rise(t, s + 0.8)
    parts = ["用户友好", "极致轻量", "功能完备"]
    widths = [tw(w_, 40, "k", "sans") for w_ in parts]
    total = sum(widths) + 2 * (tw("/", 36, "r", "sans") + 32)
    x = 960 - total / 2
    for i, word in enumerate(parts):
        if i:
            x += txt(layer, "/", x + 16, 566 + dy, 36, T["faint"], "r", latin="sans", alpha=a) + 32
        x += txt(layer, word, x, 560 + dy, 40, weight="k", latin="sans", alpha=a)
    a, dy = rise(t, s + 1.0)
    b1, b2 = button("下载 ↓", True), button("GitHub ↗", False)
    put(layer, b1, 960 - (b1.width + 16 + b2.width) / 2, 650 + dy, a)
    put(layer, b2, 960 - (b1.width + 16 + b2.width) / 2 + b1.width + 16, 650 + dy, a)
    a, dy = rise(t, EVENTS["s7_links"], 0.6)
    txt(layer, "开源 AGPL-3.0 · 2026.12.0 · miyu-agent.github.io", 960, 770 + dy, 20, T["mute"], "r", alpha=a, anchor="ct")


# ---------------------------------------------------------------- 字幕条：硬边卡片 + 说话的小人
AV = 64


@lru_cache(maxsize=1024)
def caption_bg(w):
    return panel(w, 92, T["card"], T["ink"], 2, T["ink"], 7)


def avatar_bob(t):
    b = 0.0
    for l in LINES.values():
        if l["start"] - 0.05 <= t <= l["end"] + 0.6:
            for tt in l["tok_t"]:
                if tt <= t:
                    b = max(b, math.exp(-(t - tt) * 13))
    return b


def draw_caption(frame, t):
    for l in LINES.values():
        a_in = prog(t, l["start"] - 0.14, 0.18)
        if a_in <= 0:
            continue
        nxt = min((x["start"] for x in LINES.values() if x["start"] > l["start"]), default=DUR)
        t_out = min(nxt - 0.28, l["end"] + 1.3)
        a = ease_out(a_in) * (1 - prog(t, t_out, 0.2))
        if a <= 0:
            continue
        full = text_img(l["text"], 42, "k", T["ink"], "mono")
        w = full.width + AV + 64
        x = (W - w) // 2
        y = CAP_Y - 46 + int((1 - ease_out(a_in)) * 14)
        put(frame, caption_bg(w), x, y, a)
        b = avatar_bob(t)
        put(frame, scaled(logo(AV), 1 + 0.13 * b), x + 20 + AV / 2, y + 46 - 5 * b, a, anchor="c")
        n = sum(1 for ct in l["char_t"] if ct <= t)
        tx = text_img(l["text"][:n], 42, "k", T["ink"], "mono")
        put(frame, tx, x + AV + 44, y + 46 - tx.height // 2, a)
        if 0 < n < len(l["text"]):
            cx = x + AV + 44 + tx.width + 3
            ImageDraw.Draw(frame).rectangle((cx, y + 24, cx + 5, y + 68), fill=T["ink"] + (255,))


# ---------------------------------------------------------------- 合成
SCENE_FUNCS = {"s1": scene1, "s2": scene2, "s3": scene3, "s4": scene4, "s5": scene5, "s6": scene6, "s7": scene7}
FADE_IN, FADE_OUT = 0.45, 0.4


def render_frame(f):
    t = f / FPS
    frame = background().copy()
    for name, s in SCENES.items():
        a_in = prog(t, s["start"], FADE_IN)
        a_out = 1.0 if name == "s7" else 1 - prog(t, s["end"], FADE_OUT)
        a = min(a_in, a_out)
        if a <= 0:
            continue
        layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        SCENE_FUNCS[name](layer, t, 1.0)
        if name not in ("s1", "s7"):
            nav(layer)
        if a < 0.999:
            layer.putalpha(layer.getchannel("A").point(lambda v: int(v * ease_io(a))))
        dy = int(round((1 - ease_out(a_in)) * 30 - (1 - ease_io(a_out)) * 30))
        frame.alpha_composite(layer, (0, dy))
    draw_caption(frame, t)
    k = max(1 - prog(t, 0.0, 0.5), prog(t, DUR - 0.8, 0.75))
    if k > 0:
        frame.alpha_composite(Image.new("RGBA", (W, H), (0, 0, 0, int(255 * k))))
    return frame


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--frames")
    ap.add_argument("--range", nargs=3)
    ap.add_argument("--theme", default="light")
    ap.add_argument("--out")
    a = ap.parse_args()
    if a.frames:
        outdir = HERE / "preview"
        outdir.mkdir(exist_ok=True)
        for f in [int(x) for x in a.frames.split(",")]:
            render_frame(f).convert("RGB").save(outdir / f"{THEME}_f{f:04d}.png")
            print("preview", THEME, f, f"{f / FPS:.2f}s")
        return
    f0, f1, out = 0, NFRAMES, a.out or str(HERE / "video_silent.mp4")
    if a.range:
        f0, f1 = int(float(a.range[0]) * FPS), int(float(a.range[1]) * FPS)
        out = a.range[2]
    cmd = ["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
           "-c:v", "libx264", "-preset", "medium", "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", out]
    p = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    for f in range(f0, f1):
        p.stdin.write(render_frame(f).tobytes())
        if f % 300 == 0:
            print(f"frame {f}/{f1}", flush=True)
    p.stdin.close()
    if p.wait() != 0:
        sys.exit("ffmpeg 失败")
    print("写好了", out)


if __name__ == "__main__":
    main()
