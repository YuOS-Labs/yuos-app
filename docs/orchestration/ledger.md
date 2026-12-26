# Settings 列表与系统组件 · 执行记录

YuOS 项目 C 线，2026-12-26。仅在本地 orch/app-lifecycle 从 origin/main 1e724feda346fcffaba46d783663a0466147dd8e 开展，未批准推送或发布。仅用公开资料。C.1 只解决同一范围内入口的覆盖与可见性，不决定归属、默认浏览器或卸载资格。

| ID | 范围 | 依赖 | 状态 | 审核 |
|---|---|---|---|---|
| C.1 | 列表入口选择与离线测试 | 无 | PASS | R1 |
| C.2 | 列表模型的跨包归属与多实例测试、双语文案 | C.1 | TODO | R1 |
| U.1–U.3 | 新 SDK、实际 Settings 页面与两仓验收 | I.6 | TODO | 按任务分级 |

## 事件

- 先冻结独立 Rust 测试。检查 7 类展示场景及稳定顺序。测试没有包名或显示名输入，不能代替列表调用方、真实管理目标或图形界面验证。
- 09:03Z [C.1 · 为 yuos-app 交付 Settings 显示筛选补丁](t3-thread://v2/3d1057d2-cc1e-4f83-81e6-292cf26fa797/thread:delegated-task:command%3Amcp%3A958c176e-8d57-4322-815b-a90bcf101a12%3Adelegate-task%3A29c9978c-a3e1-435f-9a99-1fb49118132a)。首次两次跨仓派工由平台拒绝，均未创建子任务且已交回租约。改由 Yu-OS 中的隔离工作区 t3-9b485abc-025ffa6db7c7d373 交付单文件补丁，父任务验证后再应用至本仓。Yu-OS 派工基线 e0a1b8c78，本仓基线 12d6efcf36ea22334cf32bddb70c7746d3182b3c，T2A Claude Pro/claude-sonnet-5-6，租约 1beb1050-c276-463f-bfa6-50687fd75622，预定 R1 Codex/gpt-6.2-sol。
- C.1 隔离补丁 baa8f7da0dacc494d19eab6f28bfe2dc69dc2f43，交回租约。主线程核对差异并应用单文件至本仓，WSL 独立编译和测试通过 8 项。[C.1 · Settings 列表筛选补丁独立评审](t3-thread://v2/3d1057d2-cc1e-4f83-81e6-292cf26fa797/thread:delegated-task:command%3Amcp%3A958c176e-8d57-4322-815b-a90bcf101a12%3Adelegate-task%3A5b0feaa1-0b3c-4c62-b901-4727562980d4)，Codex/gpt-6.2-sol，租约 c1470f1d-fa47-4d75-866e-0a423c9e4716，APPROVE，0/0/1，检出 t3-b6af978e-ddee45373f8ca769。提交 afb08ca388fcd54d59306d4e3b4b013af33b90fa 与被审 blob 24fde470799e1720caec767d3345fe6665bca7ab 相符。合入后复跑 8/8，已交回租约。未接入 load。
- 编排者自改验收，修复 MINOR，Hidden 赢家保持可启动也必须遮蔽。额外断言版仍 8/8，临时移除 Hidden 判断时该例失败，证实能检出回归。在 WSL 隔离缓存安装 rustfmt，visibility.rs 格式检查通过。
- 10:38Z 按用户授权，已向 GitHub 的 test/app-lifecycle-p0 推送筛选实现和独立测试，提交 b26851d45479a51a6cd00c33dad4986d004d054c。核对远端提交一致，8 项独立验收和跨仓 700 次回放通过。尚未接入设置页，未更改 main。
