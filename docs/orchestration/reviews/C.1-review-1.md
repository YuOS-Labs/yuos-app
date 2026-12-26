**C.1 · 独立 R1 · APPROVE**

- 交付提交 `baa8f7da0dacc494d19eab6f28bfe2dc69dc2f43`
- 被审 App 源码 blob `24fde470799e1720caec767d3345fe6665bca7ab`

交付差异仅包含 `C.1.patch`。补丁只新增 `visibility.rs`，App 工作区源码的 blob 哈希与补丁一致，反向应用检查及 `git diff --check` 均通过。

实现按 `(scope, desktop_id)` 精确区分部署，跳过空 ID，选择最小 rank 并在同 rank 时保留首行。先选覆盖赢家，再过滤 Hidden、NoDisplay 和不可启动行，最终按输入顺序返回索引。两次线性遍历，无平方扫描。筛选函数只处理显示资格，卸载授权仍由现有流程决定。

在 WSL Ubuntu 24.04 独立复跑 `bash docs/orchestration/checks/c1.sh`，**8 项通过，0 失败，0 忽略**。验收脚本和测试与指定基线一致。

1. **MINOR** · `tests/installed_visibility.rs` 的 `hidden_masks_lower_entry` 同时将赢家标为 Hidden 和不可启动。即使实现漏掉 Hidden 检查，该用例仍会通过，因为不可启动条件足以排除赢家。独立验证 Hidden 时，预期让隐藏赢家保持可启动，仍断言低优先级条目被遮蔽。源码已明确检查 Hidden，此项是固定验收测试的覆盖缺口。

未核实 rustfmt 输出和完整 Settings 构建。GUI 接线属于后续任务，本次验收范围为独立纯函数。
