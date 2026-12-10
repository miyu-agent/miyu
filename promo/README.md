# 宣传片

`miyu-promo.mp4`：60 秒、1920×1080、30 fps。画面用仓库 `assets/` 里的截图和性能图，排版照官网 <https://miyu-agent.github.io/> 的样式：纸面和墨色两种颜色、Martian Mono 配 Noto Sans SC、斜线阴影、硬边卡片。

`miyu-promo-poster.jpg` 是它的封面帧，给文档嵌入用。

## 重新生成

要 python3（Pillow、numpy）、node、ffmpeg，在 `promo/` 里：

```sh
./build.sh            # 官网的浅色配色，输出 miyu-promo.mp4
./build.sh dark       # 官网的深色配色，输出 miyu-promo-dark.mp4
```

全流程半分钟左右。

## 改什么

`timeline.py` 是唯一要改的地方：分镜起止、每句字幕、每个字出现的时刻、跟着字幕触发的画面事件都在里面。改完重跑 `build.sh`，画面和配音会跟着走——配音的时刻是从同一份时间线算出来的。

| 文件 | 做什么 |
|---|---|
| `timeline.py` | 生成 `timeline.json`：字幕的逐字时间、镜头起止、事件 |
| `audio.mjs` | 用 bibibobo 按时间线生成逐字的说话声，写 `blips.wav` |
| `bgm.py` | 用 numpy 合成铺底音并和说话声混音，写 `sound.wav` |
| `render.py` | 逐帧画 1920×1080，直接喂给 ffmpeg，写无声视频 |
| `build.sh` | 上面四步加最后合成音画 |

`render.py --frames 90,300` 只导出那几帧的 PNG，检查画面用；`--theme dark` 换深色配色。

## 数据来源

- 性能数字照 `assets/perf-light-use-zh-dark.webp`：Miyu 内存 20.1 MiB、CPU 0.086%、安装 65.8 MiB，对比的五款也取自同一张图。
- 功能、软件包（`embed`、`ocr`、`render`、`memes`）、安装命令照 `docs/zh/guide/` 和 2026.12.0 的发版说明。
- 截图、Logo 来自 `assets/`。

## 许可证

这些脚本跟仓库一样是 AGPL-3.0-or-later。

- `bibibobo.js` 来自 [hakihakii/bibibobo](https://github.com/hakihakii/bibibobo)，MIT，原文见 `LICENSE-bibibobo.txt`。
- `fonts/MartianMono-VF.ttf` 来自 [google/fonts](https://github.com/google/fonts/tree/main/ofl/martianmono)（2026-12），SIL Open Font License 1.1，原文见 `fonts/OFL.txt`。
