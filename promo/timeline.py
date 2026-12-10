#!/usr/bin/env python3
"""分镜时间线：字幕（逐字出现时间）、各镜头起止、随字幕触发的画面事件。
渲染器（render.py）和配音（audio.mjs）都读它生成的 timeline.json，保证画面和声音对得上。"""
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
FPS = 30
DUR = 60.0

# 和 bibibobo.js 的 syllables() 同一个规矩：一个汉字一声，一串英文或数字算一声。
TOKEN = re.compile(r"[A-Za-z_/.0-9]+|[\u4e00-\u9fff]")


def make_line(text, start, step=0.12, voice="fish"):
    toks = [(m.group(), m.start(), m.end()) for m in TOKEN.finditer(text)]
    n = len(text)
    char_t = [None] * n
    for k, (tok, s, e) in enumerate(toks):
        for j in range(s, e):
            # 英文/数字一串算一声，这串里的字在一声的时间里匀着出现
            char_t[j] = start + (k + (j - s) / (e - s)) * step
    # 标点和空格不发声，跟着后一个字出现；句末的跟最后一个字
    nxt = None
    for i in range(n - 1, -1, -1):
        if char_t[i] is not None:
            nxt = char_t[i]
        elif nxt is not None:
            char_t[i] = nxt
    prev = start
    for i in range(n):
        if char_t[i] is not None:
            prev = char_t[i]
        else:
            char_t[i] = prev
    return {
        "text": text,
        "start": start,
        "step": step,
        "voice": voice,
        "tokens": [t[0] for t in toks],
        "tok_t": [round(start + k * step, 4) for k in range(len(toks))],
        "char_t": [round(t, 4) for t in char_t],
        "end": round(start + len(toks) * step, 4),
    }


def when(line, sub):
    """字幕里某个词开始被念到的时刻。"""
    i = line["text"].index(sub)
    for k, (tok, s, e) in enumerate(
        [(m.group(), m.start(), m.end()) for m in TOKEN.finditer(line["text"])]
    ):
        if s >= i:
            return line["tok_t"][k]
    raise ValueError(sub)


LINES = {}


def L(key, text, start, step=0.12, voice="fish"):
    LINES[key] = make_line(text, start, step, voice)
    return LINES[key]


# ---- 字幕（也是配音台词）----
L("s1a", "你好，我是 Miyu。", 2.0)
L("s1b", "一个轻量、好看的智能体框架。", 3.1)
L("s2a", "网页和终端，两套界面。", 6.9)
L("s2b", "都好看。", 11.2)
L("s3a", "同一台机器，干同样的活。", 15.9)
L("s3b", "内存只要 20 MiB。", 17.7)
L("s3c", "CPU 几乎不占。", 20.5)
L("s3d", "装完只要 65 MiB。", 23.3)
L("s4a", "记忆、知识库、子代理、跨会话通讯、", 28.0)
L("s4b", "Loop、Skills、MCP，", 29.9)
L("s4c", "开箱即用。", 30.9)
L("s5a", "装个软件包，多一种能力。", 36.9)
L("s5b", "内置语义模型、OCR、渲染、表情包。", 39.3)
L("s6a", "Linux、macOS、Windows，", 44.9, step=0.28)
L("s6b", "装完即用。", 46.3)
L("s7a", "Miyu，现在就试试。", 54.0)

SCENES = {
    "s1": {"start": 0.0, "end": 6.5},
    "s2": {"start": 6.5, "end": 15.5},
    "s3": {"start": 15.5, "end": 27.5},
    "s4": {"start": 27.5, "end": 36.5},
    "s5": {"start": 36.5, "end": 44.5},
    "s6": {"start": 44.5, "end": 52.5},
    "s7": {"start": 52.5, "end": 60.0},
}

EVENTS = {
    # 界面：两张截图各自入场的时刻
    "s2_web": SCENES["s2"]["start"] + 0.1,
    "s2_tui": 10.6,
    # 性能：三块图开始长条的时刻
    "s3_panels": [
        when(LINES["s3b"], "内存") - 0.2,
        when(LINES["s3c"], "CPU") - 0.2,
        when(LINES["s3d"], "装完") - 0.2,
    ],
    # 功能：每个名字被念到时弹出
    "s4_chips": [
        {"name": "记忆", "t": when(LINES["s4a"], "记忆")},
        {"name": "知识库", "t": when(LINES["s4a"], "知识库")},
        {"name": "子代理", "t": when(LINES["s4a"], "子代理")},
        {"name": "跨会话通讯", "t": when(LINES["s4a"], "跨会话")},
        {"name": "Loop", "t": when(LINES["s4b"], "Loop")},
        {"name": "Skills", "t": when(LINES["s4b"], "Skills")},
        {"name": "MCP", "t": when(LINES["s4b"], "MCP")},
    ],
    "s4_stamp": when(LINES["s4c"], "开箱即用"),
    # 软件包：终端命令开始敲、四张卡片弹出的时刻
    "s5_type": 38.2,
    "s5_cards": [
        {"name": "内置语义模型", "id": "embed", "desc": "记忆、知识库按意思搜索", "t": when(LINES["s5b"], "内置")},
        {"name": "OCR 文字识别", "id": "ocr", "desc": "多一个 ocr 工具和 miyu ocr", "t": when(LINES["s5b"], "OCR")},
        {"name": "渲染", "id": "render", "desc": "长回复转成图片", "t": when(LINES["s5b"], "渲染")},
        {"name": "表情包", "id": "memes", "desc": "五个 meme_* 工具", "t": when(LINES["s5b"], "表情包")},
    ],
    "s5_more": when(LINES["s5b"], "表情包") + 0.9,
    # 全平台：三张卡片弹出的时刻、命令开始敲的时刻
    "s6_cards": [
        {"os": "Linux", "sub": "x86_64 · aarch64", "cmd": ["curl -fsSL", "  https://shorin.xyz/miyusetup", "  | sh"], "t": when(LINES["s6a"], "Linux")},
        {"os": "macOS", "sub": "Apple 芯片", "cmd": ["brew install", "  miyu-agent/tap/miyu-agent"], "t": when(LINES["s6a"], "macOS")},
        {"os": "Windows", "sub": "x86_64 · PowerShell", "cmd": ["irm https://shorin.xyz/", "  miyusetupforwindows | iex"], "t": when(LINES["s6a"], "Windows")},
    ],
    "s6_type": when(LINES["s6b"], "装完即用") + 0.5,
    "s7_links": LINES["s7a"]["end"] + 0.3,
}


def main():
    out = {"fps": FPS, "dur": DUR, "lines": LINES, "scenes": SCENES, "events": EVENTS}
    (HERE / "timeline.json").write_text(json.dumps(out, ensure_ascii=False, indent=1))
    n = sum(len(l["tokens"]) for l in LINES.values())
    print(f"timeline.json：{len(LINES)} 句字幕，{n} 声")
    for k, l in LINES.items():
        print(f"  {k} {l['start']:5.1f}–{l['end']:5.2f}  {l['text']}")


if __name__ == "__main__":
    main()
