#!/usr/bin/env bash
# 一键重做：时间线 → 配音 → 铺底与混音 → 画面 → 合成
# 用法：./build.sh            官网的浅色配色，输出 miyu-promo.mp4
#       ./build.sh dark       官网的深色配色，输出 miyu-promo-dark.mp4
#       ./build.sh light v1   第一版（青绿深色）渲染器 render_v1.py，输出 miyu-promo-v1.mp4
set -euo pipefail
cd "$(dirname "$0")"
THEME="${1:-light}"
RENDERER="render.py"
if [ "${2:-}" = "v1" ]; then RENDERER="render_v1.py"; fi
if [ "$RENDERER" = "render_v1.py" ]; then
  OUT="miyu-promo-v1.mp4"; SILENT="video_silent_v1.mp4"
else
  OUT="miyu-promo.mp4"; SILENT="video_silent.mp4"
  [ "$THEME" = "dark" ] && OUT="miyu-promo-dark.mp4"
fi
python3 timeline.py
node audio.mjs
python3 bgm.py
if [ "$RENDERER" = "render_v1.py" ]; then python3 "$RENDERER" "$SILENT"; else python3 "$RENDERER" --theme "$THEME" --out "$SILENT"; fi
ffmpeg -y -loglevel error -i "$SILENT" -i sound.wav -c:v copy -c:a aac -b:a 192k -shortest -movflags +faststart "$OUT"
echo "好了：$OUT"
