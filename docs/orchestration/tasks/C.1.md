# C.1 · Settings 安装入口筛选
复杂模块 T2A，独立 R1。当前目录应为 yuos-app 的专用隔离检出。先核对 git remote get-url origin 和 git rev-parse HEAD，再 git switch -c agent/C.1。若不是指定仓库或基线，立即报 BLOCKED，禁止更改。登记基线 orch/app-lifecycle 从 1e724feda 起，实际派发提交见指令。
只改 products/settings/native/yuos-settings/yuos-settings/src/pages/applications/installed_apps/visibility.rs。读 AGENTS.md、ARCHITECTURE.md、products/settings/MODULE.md、installed_apps.rs 的 load、调用与类型，再看同 crate 的 tests/installed_visibility.rs。禁止修改界面、清单、依赖、验收测试或脚本，不操作真实包，不使用网络，不转派。
实现可独立测试的 std 纯函数 pub(crate) fn visible(entries: &[Entry<'_>]) -> Vec<usize>。字段与 Scope 变体按测试提供。按 (scope, desktop_id) 区分部署，id 不空且精确匹配，rank 越小越优先，同优先级按原次序选第一个。先决定覆盖再过滤 Hidden、NoDisplay、不可启动行，保持所选原行的输入顺序。避免平方扫描，禁止依据显示名、软件包、路径猜测身份或赋予卸载权。不硬编码 Helium、不接入未冻结的 SDK、不改 load。注释说明边界，保留许可证，rustfmt 只作用于新文件。
在 WSL Ubuntu-24.04 从仓库根执行 bash docs/orchestration/checks/c1.sh ，8 项全过，无忽略。git diff --check HEAD~1 HEAD 和 git status --porcelain 干净。仅一个本地提交，不推送。按任务单回报，说明尚未接入界面。

## 回报格式

完成后严格按下面的格式回复，不要加别的内容。

## 回报

- **任务 ID**：
- **状态**：DONE / BLOCKED
- **分支**：`agent/<ID>`
- **最后一个 commit**：

### 做了什么

<三到五行，说明实现思路和关键取舍。>

### 改动的文件

| 文件 | 改动说明 |
|---|---|
| | |

### 验收命令的实际结果

| # | 命令 | 通过 / 不通过 | 输出摘要 |
|---|---|---|---|
| 1 | | | |

### 偏离任务单之处

<任何和任务单不一致的地方，以及原因。没有就写"无"。>

### 没做完或有疑虑的地方

<没覆盖到的情况、不确定的假设、你觉得审核时该重点看的位置。没有就写"无"。>

### 阻塞原因（仅 BLOCKED）

- 卡在哪：
- 试过什么：
- 需要谁决定什么：
