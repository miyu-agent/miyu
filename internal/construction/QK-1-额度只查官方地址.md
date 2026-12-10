# QK-1　额度只查官方地址

状态：已完成，等项目主人验收（2026-12-10）。

## 目的

查额度时不再把中转站的 key 发给档案里写的官方地址。opencode Go 的档案写死了查额度的地址 `https://opencode.ai/inference/go/v1/usage`，原来只有 DeepSeek 管说话的地址是不是官方的（QU-2，照 `provider_key::OFFICIAL`）；把 opencode Go 的地址指向别的中转、填了中转的 key 的，查额度时这个 key 照样发给 opencode.ai（排查时沙箱里的假 key 发过去，日志有 `quota unavailable … HTTP 401`）。

## 蓝图改哪几节

- `models.md`「怎么走」第十七条第 2 条加「只在官方地址上查」四个分项：比实际说话的地址的主机和档案认的官方主机（写了 `base_url` 的照它，没写的照 `quota` 地址的主机），只比主机，配置改了查的地址也照这一条，为什么；第 8 条第 2 款改成指向它。
- `models.md`「在哪」`quota.rs` 那一行，「守着它的」三行，「施工时定的」加 QK-1 一节。

## 定了的

1. 带 `quota` 的档案只有两份：DeepSeek（档案写了 `base_url`，官方主机 `api.deepseek.com`，和原来的 `OFFICIAL` 一样）、opencode Go（档案没写地址，照目录；官方主机照 `quota` 地址，`opencode.ai`）。都套同一条，没有特殊的。
2. 只比主机，不比路径前缀：opencode Go 说话的路径（`/zen/go/v1`、`/inference/go/openai/v1`）和查额度的路径（`/inference/go/v1/usage`）本来不一样。主机的比法和交 key 给扩展同一处（`provider_key::host_is`）。

## 不做什么

- 交 key 给扩展（`provider_key::serving`）不动，`OFFICIAL` 照旧只给它用。
- 不改查额度的节奏、头、读法。

## 验收

- 新测试 `miyu-session` 的 `route_quota::a_relay_s_key_is_never_sent_to_the_official_quota_address`：说话的地址指中转站、路径里藏官方主机、环境变量的，改没改查的地址，假服务器都收不到请求。修之前红（收到了 1 次），修了绿；只退源码不退测试，再红。照官方地址的原有测试（`route_quota`、`route_balance`、`session_quota`、`session_balance`）照旧绿。
- `miyu-models` 的 `quota::tests` 照新的比法改：目录推的官方地址、字面官方地址查，中转站、路径里藏官方主机、环境变量的不查，改了查的地址也不查。
- 真核心（沙箱数据根，改前是 debug 构建、改后是 release 构建）：opencode Go 的地址指本机假的中转站、key 是假的，核心的 `HTTPS_PROXY` 指一个记下请求、一律回 403 的代理，说两轮。改前代理收到 `CONNECT opencode.ai:443`，核心日志有 `quota unavailable … tunnel error`（代理拦下，key 没出去）；改后代理什么都没收到，日志里没有查额度的行，两轮照常发到中转站。
- 门禁全过。

## 风险

- 目录把 opencode Go 的地址换到别的主机（例如 `api.opencode.ai`），额度会停查，直到档案的 `quota` 地址跟着换：宁可不查，不把 key 发错地方。
