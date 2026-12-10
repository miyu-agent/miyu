## 施工单 PH-1：接手外部 PR #87 的供应商自定义请求头

状态：做完，等合。

### 为什么

外部 PR #87 让自定义供应商也能另配请求头（`providers.<id>.headers`，原作者的提交、作者信息不动）。core1 审查确认了几处问题，项目主人同意由我们接手修。PR 里另一半（换策略快照后的锚）拆到 PH-2（`PH-2-换快照的锚.md`）：

1. 头的值写在 `config.toml` 里是明文。`config.changed` 的留痕原样记新旧值，`config.get` 原样交给头，鉴权令牌会进日志、进界面。`key` 早就只许写 `{ secret = … }`、`{ env = … }`。
2. `headers::check` 的报错写 `found {template:?}`，整个值进了 `NoModel`、`model.called` 和日志，和 PR 说的「不回显值」矛盾。
3. 一条最多 200 个字符放不下 JWT；值只去掉开头的空白；`Host`、`Content-Type` 这些头也能被盖掉。

### 改了什么

1. 模板（`crates/miyu-models/src/headers.rs`）：在 `{session_digest}` 之外认 `{secret:<名字>}`、`{env:<变量>}`，名字照 `miyu_config::secret::Reference::of`（密钥照 `valid_name`，环境变量非空、没有 `=`、NUL；`of` 从私有改公开，复用同一个认法）。模板先切段，`check` 只说「第几个占位认不出」「括号没配对」，不带模板里的任何一段。`fill` 照 key 的取法（`TurnConfig::secret`）取真值，取不到的交回那个引用。
2. `Provider::headers(seed, secret)` 挪进 `provider/written.rs`，交 `Result`：取不到的是 `Unfilled`（供应商、头名、引用），换成 `NoModel` 的原话是 `provider "<编号>" header "<名字>" has no usable {secret:<名字>}`，不带值。四处调用都改：挑候选（`route/choice.rs`）、试一家和远程 embedding（`route/endpoint.rs` 的 `reach` 多收种子，头在这里换好放进 `Reached`，取不到的 `missing` 写 `providers.<编号>.headers`）、查额度（`route/quota.rs`）。
3. 手写的头（`provider/written.rs`）：值去掉前后空白；`host`、`content-length`、`transfer-encoding`、`connection`、`content-type`、`accept` 不许写（不分大小写，`headers::RESERVED`），读配置就报，报错带头名、不带值。
4. `providers.<id>.headers` 一条最多 8192 个字符（`settings.rs`）。
5. 配置文件、`config.changed`、`config.get` 里本来就只有写下的字，令牌换成占位以后它们自然只有占位，这几处不改。HTTP 层把另配的头一律当敏感的（`miyu-http` 的 `send.rs`），照旧。
6. 头模板里的引用和 key 一样有账（core1 定，单独一个提交）：`crates/miyu-models/src/header_refs.rs` 照模板认出引用（`headers::references`），`used` 交 `secret.list` 的 `used_by`（键 `providers.<编号>.headers`），`missing` 照这一层的配置报 `unknown_secret`、`env_not_set` 警告，不带 `got`、只带名字；端点的 `secrets.rs`、`config.rs` 把它们并进 `miyu_config::secret::used`、`missing` 的结果。`miyu-config` 不认头模板：它在下层，不知道哪一项是模板。
7. 文档：蓝图 `models.md`（供应商那张表的 `headers`、「怎么走」第一条第 4 条、第八条第 1 条、代码表）、`config.md`（配置项表、参考文件的样本块）、`docs/zh/guide/config-keys.md`、`docs/en/guide/config-keys.md`（补上这一行）、三种语言的 `resources/core/human/*.json`；样本照 `MIYU_SAMPLE_WRITE=1` 重新生成。

### 不做什么

- 扩展提供的驱动照旧不带另配的头（档案的头本来也不带）。
- 列表写法不改成表写法（`miyu-config` 没有 map 的类型）。

### 验收

- `cargo test -p miyu-models --lib`：新测试 `headers::tests::secrets_and_env_can_be_written_in_braces`、`filling_takes_secrets_and_env_from_the_lookup`、`errors_never_carry_the_value`，`provider::tests::written::values_are_trimmed_at_both_ends`、`transport_headers_cannot_be_written`、`a_long_token_fits`、`references_are_filled_only_when_sending`、`a_bad_placeholder_does_not_leak_the_token`。
- `cargo test -p miyu-models --lib -- header_refs`、`cargo test -p miyu-endpoint --test all -- header_secrets`：头模板里的密钥进 `used_by`，没设的密钥、环境变量报警告、问题里不带原文，设上的、核心环境里有的不报。改之前 `header_secrets` 两条都红。
- `cargo test -p miyu-session --test all -- route_written_headers`：一次性调用带出密钥、环境变量换好的头；密钥没设的 `no_model`、原话不带值、不发请求。
- 退回修复（测试留着）：报错带回模板原文、只去开头空白、去掉不许写的头那一段、上限改回 200、不认 `{secret:…}`/`{env:…}`，对应的测试都红。
- `cargo xtask check` 全过。

### 风险

- 头模板里写字面令牌仍然能用，只是不推荐；配置层的问题（例如一条超过 8192 个字符）报出来的 `got` 是原文，这和别的文字项一样，令牌写成占位就不会出现。
