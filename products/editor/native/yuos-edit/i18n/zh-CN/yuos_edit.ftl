text-editor-name = 文本编辑器
new-document = 新建文档
no-open-file = 没有打开的文件
open-project = 打开项目
sidebar-projects = 项目
sidebar-open-files = 打开的文件
sidebar-recent-projects = 最近的项目
edited-indicator = 已编辑
close-panel = 关闭面板
status-position = 第 {$line} 行，第 {$column} 列
status-lines = 行数：{$count}
status-zoom = {$zoom}%

# Context Pages

## About

## Document statistics

document-statistics = 文档统计
word-count = 字数
character-count = 字符数
character-count-no-spaces = 字符数（不含空格）
line-count = 行数

## Git management

git-management = Git 管理
git-management-description = Git 管理是用于版本控制的开发者工具。
git-management-loading = 正在加载 Git 管理…
stage = 暂存
staged-changes = 已暂存的更改
unstage = 取消暂存
unstaged-changes = 未暂存的更改

## Project search

project-search = 项目搜索
project-search-results = {$files} 个文件中有 {$matches} 行匹配

## Prompt save changes

prompt-save-changes-title = 要在关闭前保存更改吗？
prompt-unsaved-changes = 你有未保存的更改。如果不保存就继续，这些更改将会丢失。
cancel = 取消
discard = 放弃更改
save-all = 全部保存

## Settings

settings = 设置

### Appearance

appearance = 外观
theme = 主题
match-desktop = 跟随桌面
dark = 深色
light = 浅色
syntax-dark = 深色语法主题
syntax-light = 浅色语法主题
default-font = 默认字体
default-font-size = 默认字体大小
default-zoom-step = 缩放步长

### Keyboard shortcuts

keyboard-shortcuts = 键盘快捷键
enable-vim-bindings = 启用 Vim 键位
# Find
find-placeholder = 查找…
find-previous = 查找上一个
find-next = 查找下一个
replace-placeholder = 替换…
replace = 替换
replace-all = 全部替换
case-sensitive = 区分大小写
use-regex = 使用正则表达式
wrap-around = 循环搜索

# Menu

## File

file = 文件
new-file = 新建文件
new-window = 新建窗口
open-file = 打开文件…
open-recent-file = 打开最近的文件
file-access-pending = 正在等待系统批准访问受保护的文件（{$count}）。请在系统的批准请求中查看；此窗口仍可使用。
file-access-error = 无法访问文件 {$path}：{$error}
close-file = 关闭文件
menu-open-project = 打开项目…
open-recent-project = 打开最近的项目
close-project = 关闭项目
save = 保存
save-as = 另存为…
revert-all-changes = 还原所有更改
menu-document-statistics = 文档统计…
menu-git-management = Git 管理…
quit = 退出

## Edit

edit = 编辑
undo = 撤销
redo = 重做
cut = 剪切
copy = 复制
paste = 粘贴
select-all = 全选
find = 查找
find-in-project = 在项目中查找…

## View

view = 视图
zoom-in = 放大
default-size = 默认大小
zoom-out = 缩小
indentation = 缩进

### Indentation

automatic-indentation = 自动缩进
tab-width = 制表符宽度：{$tab_width}
word-wrap = 自动换行
show-line-numbers = 显示行号
highlight-current-line = 高亮当前行
menu-settings = 设置…
menu-about = 关于 Yu OS 文本编辑器…
repository = 仓库
support = 支持
comment = Yu OS 桌面的文本编辑器
keywords = 文本;文字;编辑器;记事本;代码;

## AI 集成
ai = AI
ai-summarize = 总结
ai-explain = 解释
ai-rewrite = 改写
ai-ask-yu = 问问 Yu…
ai-custom = 自定义指令…
ai-custom-placeholder = 告诉 Yu 要做什么…
ai-custom-hint = 对所选内容（或整个文档）执行
ai-custom-empty = 请先输入自定义指令。
ai-panel-title = Yu AI
ai-mode-summarize = 总结
ai-mode-explain = 解释
ai-mode-rewrite = 改写
ai-mode-custom = 自定义
ai-mode-idle = AI
ai-idle-hint = 从 AI 菜单选择一个操作，或在上方输入自定义指令，让 Yu AI 处理所选内容（或整个文档）。
ai-loading = 正在询问 AI…
ai-error = AI 请求失败。
ai-worker-failed = AI 任务失败：{ $error }
ai-no-text = AI 没有返回文档内容，请重试。
ai-empty-buffer = 当前文档为空，没有内容可以发送给 AI。
ai-insert = 插入到光标处
ai-replace-selection = 替换所选内容
ai-run = 运行

## Vim status line
vim-insert = -- 插入 --
vim-replace = -- 替换 --
vim-visual = -- 可视 --
vim-visual-line = -- 可视 行 --
