<p align="center">🚧 Under construction</p>

<p align="center">
  <img src="assets/miyu-logo.png" alt="Miyu" width="180">
</p>

<p align="center">
  <a href="https://github.com/miyu-agent/miyu/stargazers"><img src="https://img.shields.io/github/stars/miyu-agent/miyu?style=flat&logo=github&label=Stars" alt="GitHub stars"></a>
  <a href="https://miyu-agent.github.io/"><img src="https://img.shields.io/badge/-Website-8a63d2?style=flat&logo=homeassistantcommunitystore&logoColor=white" alt="Website"></a>
  <a href="https://space.bilibili.com/9202840"><img src="https://img.shields.io/badge/-bilibili-00A1D6?style=flat&logo=bilibili&logoColor=white" alt="bilibili"></a>
  <a href="https://github.com/SHORiN-KiWATA/.github/blob/main/SPONSOR.md"><img src="https://img.shields.io/badge/-Sponsor-ea4aaa?style=flat&logo=githubsponsors&logoColor=white" alt="Sponsor"></a>
</p>

<p align="center">
  <a href="README.md">简体中文</a> | English
</p>

# Miyu

Miyu is an Agent Harness that is simple and easy to pick up, clean and good-looking, extremely lightweight, fast, and extensible and customizable. It is designed the Linux way, and all of its code is written by the world's frontier AI. Memory, knowledge bases, subagents, cross-session messaging, Loop, Skills, MCP and other basic features work out of the box, and you can install extra packages for all kinds of abilities, such as connecting chat platforms, voice input, a voice assistant and more.

If you only use the TUI and want the most extreme lightweight design, I recommend [`litemiyu`](https://github.com/miyu-agent/litemiyu).

## Preview

**Web · in a conversation**

![Web · in a conversation](assets/web-use.webp)

**Terminal · in a conversation**

![Terminal · in a conversation](assets/tui-use.webp)

<details>
<summary>More screenshots (new session, settings)</summary>
<br>

**Web · new session**

![Web · new session](assets/web-new.webp)

**Terminal · new session**

![Terminal · new session](assets/tui-new.webp)

**Web · settings**

![Web · settings](assets/web-settings.webp)

</details>

## High performance

Miyu beats mainstream harnesses in interaction speed, CPU usage, memory usage, disk overhead and more. `litemiyu`, distilled from it, takes lightness to the extreme without giving up any of the experience.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/perf-light-use-en-dark.webp">
  <img alt="Light-use benchmark: memory, CPU and install size of 14 harnesses" src="assets/perf-light-use-en-light.webp" width="860">
</picture>

See the [LiteMiyu benchmark guide](https://github.com/miyu-agent/litemiyu/blob/main/docs/en/guide/benchmark.md) for how it was measured and the full data.

Lightweight does not mean low quality: in benchmarks, Miyu's pass rate and token consumption match or beat mainstream harnesses.



## Quick start

Read the following articles for a quick look at how to install Miyu and the basics of using it.

- [Quick start](docs/en/guide/quickstart.md)
- [Full documentation](docs/en/README.md)

## Contributing

### About AI

AI-generated submissions must state the AI model and the harness used, and must meet at least one of the following conditions:

- Written by a frontier AI. As of December 2026, that means Opus, Fable, Sol, Astra or Neon. Submissions that meet this condition may contain anything.
- An investigation of a problem that actually happened. Under this condition, any AI model may open an issue, but not a pull request.

AI submissions that do not meet these requirements will be closed without review.

## License

AGPL-3.0-or-later, see `LICENSE`.

The list of third-party data kept in the repository and their licenses is in "资源里的第三方数据" in `internal/blueprint/licenses.md`; the fonts, ONNX Runtime and the like shipped in release packages keep their own licenses, with the original text included in the package.

The names and logos of providers and models are trademarks of their respective owners. Miyu only fetches them from models.dev and lobe-icons at run time and caches them on your machine; they are not shipped in the package, and using them does not mean those owners endorse or sponsor Miyu.

The old Miyu (the `legacy-0.7` branch, and the `v0.7.x` and earlier tags and releases) stays under the MIT license, see `LICENSE` on that branch; the fonts bundled with the old version keep their own licenses (OFL-1.1).

## Star history

<a href="https://star-history.com/#miyu-agent/miyu&Date">

  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=miyu-agent/miyu&type=Date&theme=dark">
    <img alt="Star history" src="https://api.star-history.com/svg?repos=miyu-agent/miyu&type=Date">
  </picture>
</a>
