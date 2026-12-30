调度模式：额度优先

# 任务编排路由（产品 + 架构 + 全栈）

YuOS 应用生命周期的 Settings 子项目，仅沿用本次 YuOS 任务原路由和并发授权，公开代码、公开 issue 和本地离线测试。调度分支 orch/app-lifecycle，只在本地。

档位是按模型定位和用户此前的用法给的起步值，没有在这个项目上验证过。每个阶段小结后，按各模型的首轮门禁通过率和首轮审核通过率调整。

## 档位

选哪个池由额度快照决定（SKILL.md 第 4 节）。这张表的先后只在同一个池里有多个同档模型时起作用：排在前面的先用。

| 档位 | 池 | provider | model | 家族 |
|---|---|---|---|---|
| T1 | Claude Team | `claudeAgent` | `claude-mythos-5-2` | Anthropic |
| T1 | Claude Team | `claudeAgent` | `claude-opus-5-6` | Anthropic |
| T1 | Claude Team 2 | `claudeAgent_claude_3` | `claude-opus-5-6` | Anthropic |
| T1 | Claude Pro | `claudeAgent_claude_personal` | `claude-opus-5-6` | Anthropic |
| T1 | Codex | `codex` | `gpt-6.3-astra` | OpenAI |
| T1 备用 | Claude Team | `claudeAgent` | `claude-mythos-5-1`、`claude-opus-5-5` | Anthropic |
| T1 备用 | Claude Team 2 | `claudeAgent_claude_3` | `claude-opus-5-5` | Anthropic |
| T1 备用 | Claude Pro | `claudeAgent_claude_personal` | `claude-opus-5-5` | Anthropic |
| T2A | Claude Team | `claudeAgent` | `claude-sonnet-5-6` | Anthropic |
| T2A | Claude Team 2 | `claudeAgent_claude_3` | `claude-sonnet-5-6` | Anthropic |
| T2A | Claude Pro | `claudeAgent_claude_personal` | `claude-sonnet-5-6` | Anthropic |
| T2A | Codex | `codex` | `gpt-6.2-sol` | OpenAI |
| T2B | GLM | `magpie-codex` | `zai/glm-5.4` | 智谱 |
| T2B | WorkBuddy 免费 | `magpie-codex` | `workbuddy-ai/deepseek-v4.1-flash` | DeepSeek |
| T2B | OpenCode 免费 | `opencode-deepseek` | `opencode/deepseek-v4.1-flash-free` | DeepSeek |
| T3 | WorkBuddy 免费 | `magpie-codex` | `workbuddy-ai/deepseek-v4.1-flash` | DeepSeek |
| T3 | OpenCode 免费 | `opencode-deepseek` | `opencode/deepseek-v4.1-flash-free` | DeepSeek |
| T3 | OpenCode 免费 | `opencode-deepseek` | `opencode/muse-ember-1.1-free` | Muse |
| T3 替代路径 | WorkBuddy Credits | `magpie-codex` | `workbuddy-ai/deepseek-v4.1-flash-sg` | DeepSeek |

- **备用**：只有 Claude 的三个池有。排在前面的模型报"模型不可用"这类非额度错误时才用。
- **DeepSeek 的调用路径**：同一个模型有三条路。两条免费的（WorkBuddy 免费、OpenCode 免费）先用，轮着派。SG 仅作 T3 替代路径，走 Magpie 里的 WorkBuddy，扣 Credits，三种情况下用：免费路径都用不了（耗尽、报错或并发已满）；Credits 的进度落后 10 点以上；有赠送的 Credits 在 7 天内过期。换路径不算换模型，审核安排不用动。
- **不纳入调度**：`claude-haiku-5-5`、`gpt-6-luna`、`zai/glm-5.3-flashx`，以及隐藏的模型和 Magpie 里没勾选的模型。前两个和同池的其他模型共用额度，不用它们不会让任何额度作废；第三个套餐不包含。
- **编排者**：用户开这条线程时选的模型，放在 Claude Team 或 Codex 上。不要放在 Claude Pro 或 Claude Team 2 上，这两个实例没有用户的全局规则和 skills。

## 敏感内容

敏感范围：凭据、账号和额度信息、未公开设计、客户数据。本仓库的代码、文档和 GitHub 上公开的 issue、PR 不算敏感（用户 2026-12-25 确认）。`docs/orchestration/` 里有账号池名称，只留在本地分支，不推送。

| 池 | sensitive_ok | 说明 |
|---|---|---|
| Claude Team | 待确认 | |
| Claude Team 2 | no | 本次 C 线只用公开资料 |
| Claude Pro | 待确认 | |
| Codex | 待确认 | |
| GLM | 待确认 | |
| WorkBuddy 免费 | 待确认 | 数据怎么处理没有查到说明 |
| WorkBuddy Credits | 待确认 | 同上 |
| OpenCode 免费 | 待确认 | `muse-ember-1.1-free` 的数据保留 30 天 |

填 `yes` 或 `no`。涉及敏感范围的任务只派给 `yes` 的池，`待确认` 按 `no` 处理。各池的数据说明见 skill 的 `references/pools.md`。

## 路由

| 任务类 | 最低档位 | 审核者 | 审核级别 | 单任务上限 |
|---|---|---|---|---|
| 核心实现 | T1 | 另一家 T1 | R2 | 约 600 行、10 个文件 |
| 架构 | T1 | 另一家 T1 | 设计评审 | 一份文档或一组接口 |
| 产品 | T1 | 另一家 T1 | 设计评审 | 一份文档 |
| 复杂模块 | T2A | 另一家 T2A 以上 | R1 | 约 800 行、15 个文件 |
| 标准模块 | T2B | 另一家 T2B 以上 | R1 | 约 500 行、10 个文件 |
| 测试 | T2B，和实现者不同家 | 另一家 T2B 以上 | R1 | 约 500 行、10 个文件 |
| 简单开发 | T3 | T2B 以上 | R1 | 约 150 行、3 个文件 |
| 调研 | T3；代码审计 T2B | 无，编排者抽查 | R0 | 一份报告 |
| 机械 | T3 | 无 | R0 | 约 300 行、30 个文件 |

任务类的判定见 SKILL.md 第 3 节。核心实现的上限故意比复杂模块小，因为每一行都要过 R2。

各档能做什么，一张表看清。审核者要哪一档按任务类定，不按实际做这个任务的模型定。● 是这一档的本职；○ 是只在它的池 `快作废`、或本职那一档全都用不了时才接；空白是不能做。

| 任务类 | T1 | T2A | T2B | T3 |
|---|---|---|---|---|
| 核心实现、架构、产品 | ● | | | |
| 复杂模块 | ○ | ● | | |
| 标准模块、测试 | ○ | ○ | ● | |
| 简单开发 | ○ | ○ | ○ | ● |
| 调研（资料整理、盘点） | ○ | ○ | ○ | ● |
| 调研（代码审计） | ○ | ○ | ● | |
| 机械 | ○ | ○ | ○ | ● |
| 审核核心实现、架构、产品 | ● | | | |
| 审核复杂模块 | ● | ● | | |
| 审核标准模块、测试、简单开发 | ● | ● | ● | |
| 加码的第二审 | ● | ● | ● | |

家族的情况：

- T1 只有 Anthropic 和 OpenAI 两家，核心实现、架构、产品总是 Claude 写就 Codex 审，Codex 写就 Claude 审。
- T2A 也只有这两家。复杂模块同理。
- T2B 由智谱和 DeepSeek 承担。Flash 在 T2B 只走表内两条免费路径，与 T3 共用池和并发。换通道仍属同一家，不能互审，也不算升档。测试和实现须分属不同家族。
- T3 任务需要审核时，选另一家 T2B 以上模型。DeepSeek 实现可由 GLM 审核。
- Codex 配置 T1 和 T2A，按 SKILL.md 第 4 节保留高档额度。

R2 清单：skill 的 `references/review-checklist.md`。

## 核心路径

以下为应用仓的核心路径。跨层、权限或事务仍按 T1。
```
yuos-sdk/**
tools/native_payload.py
packaging/**
```

## 并发

按池计，实现、审核、加码任务都算在内。是起步值：

| 池 | 上限 | 说明 |
|---|---|---|
| Claude Team | 2 | 不含编排线程本身 |
| Claude Team 2 | 2 | |
| Claude Pro | 2 | 5 小时窗口小，T1 模型同时只跑 1 个 |
| Codex | 3 | |
| GLM | 3 | |
| WorkBuddy 免费 | 3 | |
| WorkBuddy Credits | 2 | |
| OpenCode 免费 | 3 | |

总并发上限 8 个，各池加起来不超过它。机器吃不消或者合并冲突变多就往下调；跑得顺、作废记录里数字大就往上调。`快作废` 的池跑只读任务时，这个池的上限可以临时加到 4。

## 自动调度

- 自动调度：关
- 间隔：30 分钟
- 夜间（00:00 到 08:00）只派不需要人决定的任务：只读审计、补测试、已冻结接口的模块、简单开发、机械。

"关"的时候只在用户发话和子任务回来时调度。用户 2026-12-25 确认本项目保持关。

## 替补授权

用户预先批准，在下面范围内自动换，不用再问：

- 同档位、不同池之间互换。
- 高档位的模型做低档位的任务。
- 同一个池里，备用模型顶替报"模型不可用"的主模型。
- 任务被额度打断、原来的池 30 分钟内恢复不了时，换池接着做。
- 实现者门禁返工 2 轮不过时，升一档重做，每个任务一次。
- T3 的几个池之间换，包括 DeepSeek 从免费路径换到 SG 路径（扣免费账号里的 Credits）。先后按 SKILL.md 第 4 节和第 8 节。

下面这些不在授权范围内，要问用户：

- 低档位顶替高档位。
- 换人之后找不到合规的审核者：先等原来的池恢复，要等 5 小时以上再问怎么安排。
- 花钱、充值、使用重置机会、签到等要用户本人操作的事。

任何情况下都不做、也不列进选项的：审核者和被审的一方同家；用不纳入调度的模型当替补。

### 替代记录

| 时间 | 任务 | 从 | 到 | 原因 | 谁决定 | 生效范围 |
|---|---|---|---|---|---|---|
| | | | | | | |

"谁决定"写"替补授权"或"用户"。

## 本项目的补充约定

- 仅在本地分支执行，不推送。C 线不随主仓分支发布。
- 测试不调用付费或在线模型（AGENTS.md）。文档任务允许只读访问公开网页核对服务商接口。
- Rust 的构建和测试在 WSL 里跑（AGENTS.md）。纯文档任务不需要。
- 文档任务的机器检查脚本放在 `docs/orchestration/checks/`，属于验收，子任务不能改。
