# 参与开发 / Contributing

## 开发流程

新功能请先讨论，有了结论再写代码。没有讨论过的功能 PR 可能会被直接关闭，先聊几句可以避免浪费你的时间和费用。

| 你要做的事 | 流程 |
|---|---|
| 新功能，或者改变现有的设计、配置、协议 | 讨论 → Issue → PR |
| 修复 Bug、小的改进 | Issue → PR |
| 错别字、失效链接、翻译 | 直接提交 PR |

拿不准属于哪一种时，先发讨论。安全漏洞不要公开发布，按 [SECURITY.md](https://github.com/miyu-agent/miyu/blob/main/SECURITY.md) 私下报告。

新功能的步骤：

1. **讨论**：在 [miyu 仓库的 Discussions](https://github.com/miyu-agent/miyu/discussions/categories/ideas) 的 `Ideas` 分类里发帖，所有仓库的新功能都在这里讨论。说清楚你遇到了什么问题、为什么现有的功能解决不了、你想怎么做。如果理由是节省 token、提高速度这类可以测量的效果，请附上数据。
2. **Issue**：维护者同意以后，在对应的仓库提交 Issue，附上讨论的链接，写明做法和范围。此时就可以开始写代码了。
3. **PR**：关联这个 Issue。如果开发中发现做法需要大改，先在 Issue 里说一声。

想用原型验证想法时，可以把自己分叉里的分支链接贴到讨论里，不需要提交 PR。前一个 PR 合并之前，请不要提交依赖它的后续功能 PR。

修改设计文档时，不要以维护者或项目主人的名义写他们没有做过的决定。

## 关于 AI

AI 生成的提交必须遵守本节全部要求，否则直接关闭。

### 基本条件

必须标记使用的 AI 模型和 Harness，并满足以下任意一个条件：

- 由世界最前沿的 AI 编写。例如 2026 年 12 月这个时间点是 Opus、Fable、Sol、Astra。满足该条件时可提交任何内容，但仍然要遵守上面的开发流程。
- 是针对某一真实发生的问题进行的排查。满足该条件时任何 AI 模型都可以提交 Issue，不允许提交 PR。

### 提交 Issue

先排查，再提交。Issue 必须包含：

- 现象：实际发生了什么，期望发生什么。不接受一句话描述。
- 复现步骤：逐步可操作，维护者照做能看到同样的问题。无法稳定复现时写明频率和怀疑的触发条件。
- 环境：发行版、桌面环境/混成器、本项目版本、相关软件版本。
- 日志与截图：报错贴文本原文，界面问题附截图或录屏。
- 已做过的排查及结果。

以上信息必须来自用户的真实情况。缺少的向用户询问，不得推测或编造，信息不全时不要提交。原因分析要有依据（日志、实验结果、代码位置），未经验证的推测必须标明。

### 提交 PR

- 关联 Issue，说明解决了什么问题和实现思路。新功能需要先有讨论结论。
- 界面或行为变化附修改前后对比截图或录屏；新功能附演示录屏或 GIF，并说明用法。
- 一个 PR 只做一件事。

截图、录屏和演示必须来自真实运行，可向用户索取，不得伪造或用示意图代替。

### 实测与验收

所有 PR 必须经过实测和验收，并附验收记录。

- 实测：在真实环境中实际运行修改后的程序。
- 验收：按 Issue 的复现步骤重新操作，确认原问题不再出现，相关已有功能仍然正常。

只有编译、类型检查或单元测试通过，或 AI 读代码后判断"应该可以"，或没有走原问题复现步骤的运行，都不算实测或验收。

AI 无法在真实环境中运行和观察程序时，必须给出验收步骤交给用户，用户反馈真实结果后再提交。用户未验收的不得提交。没有实际运行并看到结果，不得声称已测试、已验证或已修复。

验收记录写明：

1. 测试环境；
2. 实际执行的步骤；
3. 修改前后的实际结果（截图、录屏或日志）；
4. 由谁验收（AI 还是用户）；
5. 哪些是实际运行结果，哪些只是推断。

记录中的截图、日志和输出必须来自实际运行，不得生成、改写或拼凑。没有验收记录的 PR 不会被审阅。

## Development process

Please discuss new features first, and write the code after there is a decision. Feature PRs that were never discussed may be closed directly; a short conversation first avoids wasting your time and money.

| What you want to do | Process |
|---|---|
| New features, or changes to the existing design, configuration or protocol | Discussion → Issue → PR |
| Bug fixes and small improvements | Issue → PR |
| Typos, broken links, translations | PR directly |

If you are not sure which one applies, start a discussion. Do not disclose security vulnerabilities publicly; report them privately as described in [SECURITY.md](https://github.com/miyu-agent/miyu/blob/main/SECURITY.md).

Steps for a new feature:

1. **Discussion**: post in the `Ideas` category of [Discussions in the miyu repository](https://github.com/miyu-agent/miyu/discussions/categories/ideas). New features for all repositories are discussed there. Explain what problem you ran into, why the existing features do not solve it, and what you want to do. If the reason is something measurable, such as saving tokens or running faster, include data.
2. **Issue**: once a maintainer agrees, open an issue in the relevant repository, link the discussion, and state the approach and scope. You can start writing code at this point.
3. **PR**: link the issue. If the approach needs to change significantly during development, mention it in the issue first.

To test an idea with a prototype, post a link to the branch in your fork in the discussion; you do not need to open a PR. Please do not open a follow-up feature PR that depends on another PR until that PR is merged.

When changing design documents, do not write decisions in the name of the maintainers or the project owner that they did not make.

## About AI

AI-generated submissions must follow everything in this section, or they will be closed.

### Basic conditions

State the AI model and harness used, and meet at least one of the following:

- Written by a frontier AI. As of December 2026, that means Opus, Fable, Sol or Astra. Submissions that meet this condition may contain anything, but they must still follow the development process above.
- An investigation of a problem that actually happened. Under this condition, any AI model may open an issue, but not a pull request.

### Issues

Investigate first, then open the issue. It must include:

- Symptom: what actually happened and what you expected. One-line reports are not accepted.
- Reproduction steps: step by step, so a maintainer following them sees the same problem. If it does not reproduce reliably, give the frequency and suspected trigger.
- Environment: distribution, desktop environment/compositor, version of this project, versions of related software.
- Logs and screenshots: paste error text as text; attach screenshots or recordings for visual problems.
- What you already tried and the results.

All of this must come from what the user actually experienced. Ask the user for anything missing; do not guess or invent it, and do not submit while information is missing. Root-cause analysis needs evidence (logs, experiments, code locations); unverified guesses must be marked as such.

### Pull requests

- Link the issue and explain what problem is solved and how. New features need a decision from a discussion first.
- For UI or behavior changes, attach before/after screenshots or recordings; for new features, attach a demo recording or GIF and explain how to use it.
- One PR does one thing.

Screenshots, recordings and demos must come from real runs. Ask the user for them if needed; do not fake them or substitute mockups.

### Testing and acceptance

Every PR must be tested for real and accepted, with an acceptance record in the PR.

- Real testing: actually run the modified program in a real environment.
- Acceptance: follow the issue's reproduction steps again, confirm the original problem is gone and related existing features still work.

Passing a build, type check or unit tests, an AI judging from the code that it "should work", or a run that skips the original reproduction steps does not count as testing or acceptance.

If the AI cannot run and observe the program in a real environment, it must hand acceptance steps to the user and submit only after the user reports real results. Do not submit without the user's acceptance. Do not claim something is tested, verified or fixed unless it was actually run and the result was seen.

The acceptance record states:

1. Test environment;
2. Steps actually performed;
3. Actual results before and after (screenshots, recordings or logs);
4. Who did the acceptance (the AI or the user);
5. Which results come from real runs and which are inferences.

Screenshots, logs and output in the record must come from real runs, not generated, edited or stitched together. PRs without an acceptance record will not be reviewed.
