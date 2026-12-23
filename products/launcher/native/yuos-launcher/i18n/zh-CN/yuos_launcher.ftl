type-to-search = 搜索 App、文件，或问问 Yu…

category-all = 全部
category-apps = App
category-files = 文件
category-content = 内容
category-commands = 命令
category-recent = 最近使用
category-settings = 设置
category-ai = AI

section-apps = App
section-settings = 设置
section-files = 文件
section-content = 内容

action-open = 打开
action-open-folder = 打开所在文件夹

state-searching = 正在搜索…
state-no-results = 无结果

ask-yu-ai = 问问 Yu AI：{ $query }
ask-yu-ai-hint = AI

ai-card-title = Yu AI
ai-card-thinking = 正在思考…
ai-exit-status = Yu AI 已退出，状态码 { $code }
ai-terminated = Yu AI 进程已终止
ai-start-failed = 无法运行 yu：{ $error }
ai-wait-failed = 等待 yu 时出错：{ $error }

## Preview
folder = 文件夹
modified-now = 刚刚
modified-minutes = { $count } 分钟前
modified-hours = { $count } 小时前
modified-days = { $count } 天前

## Labels of the launcher backend
source-local = 本地
source-system = 系统
source-system-wide = { $name }（系统）
volume-mute = 静音或取消静音
    .desc = 将默认音频输出静音或取消静音
volume-up = 调高音量
    .desc = 将音量调高 5%
volume-down = 调低音量
    .desc = 将音量调低 5%
session-suspend = 睡眠
    .desc = 让电脑进入睡眠
session-power-off = 关机
    .desc = 关闭电脑
session-lock = 锁定
    .desc = 锁定屏幕
session-log-out = 退出登录
    .desc = 退出登录并返回登录界面
session-bios = 进入 BIOS
    .desc = 重启并进入 BIOS
session-restart = 重启
    .desc = 重启电脑
graphics-nvidia = 切换到 NVIDIA 显卡
    .desc = 显示和 App 都使用 NVIDIA GPU
graphics-compute = 切换到计算模式
    .desc = 显示使用集成 GPU，CUDA / OpenCL 使用独立 GPU
graphics-integrated = 切换到集成显卡
    .desc = 显示和 App 都使用集成 GPU
graphics-hybrid = 切换到混合模式
    .desc = 显示使用集成 GPU，App 可以请求使用独立 GPU
help-documents = 文档全文搜索（Recoll）
    .desc =
        语法：docs <搜索内容>
        示例：docs 2025 年季度报告
help-recent = 搜索最近打开的文档
    .desc =
        语法：recent <文件名>
        示例：recent my-document.odt
help-find = 搜索文件
    .desc =
        语法：find <文件名>
        示例：find my-document.odt
help-files = 浏览文件，按 Tab 键自动补全
    .desc =
        语法：{"{"} / | ~/ {"}"}
        示例：~/Documents
help-terminal = 在终端或后台运行命令
    .desc =
        语法：{"{"} run | t: | : {"}"} <命令>
        示例：run sudo apt update
help-web = 网页搜索
    .desc =
        语法：{"{"} ddg | google | … {"}"} <关键词>
        示例：ddg 如何安装 YuOS
help-calculator = 计算器与单位换算（使用 Qalculate! 表达式）
    .desc =
        语法：= <表达式>
        示例：= 10 J / (196x^2) = 4 kW/s
run-in-terminal = 在终端中运行命令
documents-no-results = 文档：无结果
documents-no-matches = 没有匹配的内容
documents-error = 文档：出错
calculator-missing = 未安装 qalc 命令
calculator-manual = Qalculate! 手册
find-missing = 未安装 fdfind 命令
launch-integrated-gpu = 使用集成显卡打开
launch-discrete-gpu = 使用独立显卡打开
launch-gpu = 使用 { $gpu } 打开
launch-default-gpu = 使用 { $gpu } 打开（默认）
web-query = { $site }：{ $query }
web-search = 搜索
web-images = 图片
web-maps = 地图
web-news = 新闻
web-open = 打开网站
