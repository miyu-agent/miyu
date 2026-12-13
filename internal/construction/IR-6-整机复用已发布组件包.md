# 施工单 IR-6：整机打包复用已发布组件包

状态：已完成（2026-12-13 审查补全）
设计：`internal/designs/74-组件独立发版.md`（第七节第 3 条 / IR7）

## 目标

为 `cargo xtask dist` 增加可选参数 `--reuse-miyu <目录>`，允许整机发布直接消费已经构建并发布的 `tui`、`webui` `.miyu` 组件包，而不再强制每次整机发版都从源码重新编译所有组件。

## 设计 7.3 核对项与代码/测试对照表

| 设计 7.3 核对项 | 对应实现 (`xtask/src/dist/reuse.rs`) | 对应单元测试 (`xtask/src/dist/reuse/tests.rs`) |
|---|---|---|
| 标签 / 文件名版本一致 | `verify_filename_version`（核对 `<id>-<ver>-<target>.miyu` 与清单 `[package].version` 一致） | `incompatible_protocol_filename_mismatch_and_bad_digest_are_rejected` |
| 清单 `id` 与 `version` 合法 | `verify_manifest`（核对 `[package].id == expected_id` 与非空 `[package].version`） | `valid_miyu_packages_are_unpacked_and_verified` |
| 最低核心版本 `miyu` 满足 | `verify_manifest`（调用 `miyu_config::package::wanted_miyu` + `needs_newer`） | `incompatible_core_floor_or_wrong_id_is_rejected` |
| 协议范围 `protocol` 兼容 | `verify_protocol`（校验 `[min, max]` 覆盖核心协议版本 `CORE_PROTOCOL = 1`） | `incompatible_protocol_filename_mismatch_and_bad_digest_are_rejected` |
| 目标平台匹配与文件齐全 | `find_miyu` + `unpack_and_verify`（按 `<target>` 唯一匹配，核对 `LICENSE`、`THIRD-PARTY-LICENSES.txt`、`bin/<程序>` 与可执行权限） | `valid_miyu_packages_are_unpacked_and_verified`、`incompatible_protocol_filename_mismatch_and_bad_digest_are_rejected` |
| 摘要一致（SHA-256） | `verify_digest`（若复用目录存在 `SHA256SUMS`，核对归档 SHA-256 与清单一致） | `valid_miyu_packages_are_unpacked_and_verified`、`incompatible_protocol_filename_mismatch_and_bad_digest_are_rejected` |

## 延后项说明

- `heads.toml` 演进为记录组件版本/标签并配套独立锁文件（设计第七节第 1 条）未在本 PR 实现，留作后续独立施工单（`IR-7`）处理。

## 验证

- 变异验证 + `cargo fmt --check` + `cargo clippy -p xtask --all-targets -- -D warnings` + `cargo test -p xtask`。
