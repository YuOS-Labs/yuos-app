yuos-files = 文件
comment = Yu OS 桌面的文件管理器
keywords = 文件;文件夹;目录;管理器;
empty-folder = 空文件夹
empty-folder-hidden = 空文件夹（包含隐藏项目）
empty-tag = 没有项目
empty-trash-view = 废纸篓是空的
no-results = 未找到结果
folder-permission-denied = 你没有查看此文件夹的权限
folder-not-found = 此文件夹不存在或不可用
folder-read-error = 无法读取此文件夹
filesystem = 文件系统
home = 个人文件夹
networks = 网络
notification-in-progress = 文件操作正在进行中
trash = 废纸篓
recents = 最近使用
undo = 撤销
today = 今天 {$time}

# Home dashboard
home-dashboard-welcome = 欢迎回来
home-dashboard-subtitle = 你需要的一切，井井有条，一目了然。
home-dashboard-browse = 浏览个人文件夹
home-dashboard-folders = 你的文件夹
home-dashboard-documents = 文稿
home-dashboard-downloads = 下载
home-dashboard-pictures = 图片
home-dashboard-music = 音乐
home-dashboard-videos = 视频
home-dashboard-ai-summary = AI 智能摘要
home-dashboard-summary = 个人文件夹中有 {$items} 个项目，{$folders} 个常用文件夹已就绪。
home-dashboard-summary-recent = 最近活动：{$name}
home-dashboard-summary-no-recent = 打开文件后，最近活动会显示在这里。
home-dashboard-storage = 储存空间
home-dashboard-storage-used = 已用 {$used}，共 {$total}
home-dashboard-storage-available = 可用 {$available}
home-dashboard-recent-files = 最近使用的文件
home-dashboard-no-recents = 暂无最近使用的文件。
home-dashboard-recents-hidden = 最近使用的文件已在“文件”的设置中隐藏。
home-dashboard-suggestions = 智能建议
home-dashboard-suggestion-organize = 将重要的工作放在“文稿”中，方便查找。
home-dashboard-suggestion-recents = 重新打开最近的文件，从上次离开的地方继续。
home-dashboard-loading = 正在收集个人文件夹信息…
home-dashboard-unavailable = 无法获取储存空间信息

# Desktop view options
auto-arrange-icons = 自动排列图标
desktop-view-options = 桌面视图选项…

# List view
name = 名称
modified = 修改时间
trashed-on = 删除时间
size = 大小

# Progress footer
details = 详细信息
dismiss = 关闭消息
operations-running = 正在进行 { $running } 个操作（{ $percent }%）…
operations-running-finished = 正在进行 { $running } 个操作（{ $percent }%），已完成 { $finished } 个…
pause = 暂停
resume = 继续

# Dialogs

## Compress Dialog
create-archive = 创建归档

## Copy To Dialog
copy-to-title = 选择要复制到的位置
copy-to-button-label = 复制

## Extract Dialog
extract-password-required = 需要密码
extract-to = 解压到…
extract-to-title = 解压到文件夹

## Empty Trash Dialog
empty-trash = 清空废纸篓
empty-trash-title = 要清空废纸篓吗？
empty-trash-warning = 废纸篓中的所有项目都将被永久删除

## Mount Error Dialog
mount-error = 无法访问驱动器
drive-unavailable = 此驱动器已不可用

## Move To Dialog
move-to-title = 选择要移动到的位置
move-to-button-label = 移动

## New File/Folder Dialog
create-new-file = 新建文件
create-new-folder = 新建文件夹
untitled-folder = 未命名文件夹
untitled-file = 未命名
file-name = 文件名称
folder-name = 文件夹名称
file-already-exists = 已有同名文件
folder-already-exists = 已有同名文件夹
name-hidden = 名称以“.”开头的项目会被隐藏
name-invalid = 名称不能是“{ $filename }”
name-no-slashes = 名称不能包含斜杠

## Open/Save Dialog
cancel = 取消
create = 创建
open = 打开
open-file = 打开文件
open-folder = 打开文件夹
open-in-new-tab = 在新标签页中打开
open-in-new-window = 在新窗口中打开
open-item-location = 打开项目位置
open-multiple-files = 打开多个文件
open-multiple-folders = 打开多个文件夹
save = 保存
save-file = 保存文件

## Open With Dialog
open-with-title = 要用什么打开“{ $name }”？
browse-store = 在“{ $store }”中查找
other-apps = 其他 App
related-apps = 相关 App
context-action = 快捷菜单操作
context-action-confirm-title = 要运行“{ $name }”吗？
context-action-confirm-warning = 此操作将应用于 { $items } 个项目。
run = 运行

## Permanently delete Dialog
selected-items = 所选的 { $items } 个项目
selected-item = “{$name}”
uninstall-app = 卸载
uninstall-app-question = 要卸载“{$name}”吗？
uninstall-app-warning = “{$name}”将从这台电脑上移除，且无法从废纸篓恢复。
uninstall-app-failed = 无法卸载“{$name}”
uninstall-app-unknown = 这个 App 不是通过软件包安装的，无法在这里卸载。
uninstall-app-protected = 这个 App 是系统的一部分，无法卸载。
permanently-delete-question = 要永久删除吗？
delete = 删除
permanently-delete-warning = { $target }将被永久删除。此操作无法撤销。

## Rename Dialog
rename-file = 重命名文件
rename-folder = 重命名文件夹
rename-confirm = 重命名

## Replace Dialog
replace = 替换
replace-title = 此位置已存在“{ $filename }”
replace-warning = 要用正在保存的文件替换它吗？替换会覆盖其内容。
replace-warning-operation = 要替换它吗？替换会覆盖其内容。
original-file = 原文件
replace-with = 替换为
apply-to-all = 全部应用
keep-both = 保留两者
skip = 跳过

## Set as Executable and Launch Dialog
set-executable-and-launch = 设为可执行文件并启动
set-wallpaper = 设为壁纸
wallpaper-applied = 壁纸已设置并保存
wallpaper-failed = 无法设置壁纸：{ $error }
set-executable-and-launch-description = 要将“{ $name }”设为可执行文件并启动吗？
set-and-launch = 设置并启动

## Metadata Dialog
open-with = 打开方式
owner = 所有者
group = 用户组
other = 其他用户
mixed = 混合
### Mode 0
none = 无
### Mode 1 (unusual)
execute-only = 仅执行
### Mode 2 (unusual)
write-only = 仅写入
### Mode 3 (unusual)
write-execute = 写入和执行
### Mode 4
read-only = 只读
### Mode 5
read-execute = 读取和执行
### Mode 6
read-write = 读取和写入
### Mode 7
read-write-execute = 读取、写入和执行

## Favorite Path Error Dialog
favorite-path-error = 打开目录时出错
favorite-path-error-description =
    无法打开“{ $path }”
    “{ $path }”可能不存在，或者你没有打开它的权限

    要将它从侧边栏中移除吗？
remove = 移除
keep = 保留

# Context Pages

## About
repository = 仓库
support = 支持

## Add Network Drive
add-network-drive = 添加网络驱动器
connect = 连接
connect-anonymously = 匿名连接
connecting = 正在连接…
domain = 域
enter-server-address = 输入服务器地址
network-drive-description =
    服务器地址由协议前缀和地址组成。
    示例：ssh://192.168.0.1、ftp://[2001:db8::1]
### Make sure to keep the comma which separates the columns
network-drive-schemes =
    可用协议,前缀
    AppleTalk,afp://
    文件传输协议,ftp:// 或 ftps://
    网络文件系统,nfs://
    服务器消息块,smb://
    SSH 文件传输协议,sftp:// 或 ssh://
    WebDAV,dav:// 或 davs://
network-drive-error = 无法访问网络驱动器
password = 密码
remember-password = 记住密码
try-again = 重试
username = 用户名

## Operations
cancelled = 已取消
edit-history = 操作历史记录
history = 历史记录
no-history = 没有历史记录。
pending = 进行中
progress = { $percent }%
progress-cancelled = { $percent }%，已取消
progress-failed = { $percent }%，失败
progress-paused = { $percent }%，已暂停
failed = 失败
complete = 已完成
compressing = 正在将“{ $from }”中的 { $items } 个项目压缩到“{ $to }”（{ $progress }）…
compressed = 已将“{ $from }”中的 { $items } 个项目压缩到“{ $to }”
copy_noun = 副本
pasted-image = 粘贴的图像
pasted-text = 粘贴的文本
pasted-video = 粘贴的视频
creating = 正在“{ $parent }”中创建“{ $name }”
created = 已在“{ $parent }”中创建“{ $name }”
copying = 正在将“{ $from }”中的 { $items } 个项目复制到“{ $to }”（{ $progress }）…
copied = 已将“{ $from }”中的 { $items } 个项目复制到“{ $to }”
deleting = 正在从{ trash }中删除 { $items } 个项目（{ $progress }）…
deleted = 已从{ trash }中删除 { $items } 个项目
emptying-trash = 正在清空{ trash }（{ $progress }）…
emptied-trash = 已清空{ trash }
extracting = 正在将“{ $from }”中的 { $items } 个项目解压到“{ $to }”（{ $progress }）…
extracted = 已将“{ $from }”中的 { $items } 个项目解压到“{ $to }”
setting-executable-and-launching = 正在将“{ $name }”设为可执行文件并启动
set-executable-and-launched = 已将“{ $name }”设为可执行文件并启动
setting-permissions = 正在将“{ $name }”的权限设置为 { $mode }
set-permissions = 已将“{ $name }”的权限设置为 { $mode }
moving = 正在将“{ $from }”中的 { $items } 个项目移动到“{ $to }”（{ $progress }）…
moved = 已将“{ $from }”中的 { $items } 个项目移动到“{ $to }”
permanently-deleting = 正在永久删除 { $items } 个项目
permanently-deleted = 已永久删除 { $items } 个项目
removing-from-recents = 正在从“{ recents }”中移除 { $items } 个项目
removed-from-recents = 已从“{ recents }”中移除 { $items } 个项目
renaming = 正在将“{ $from }”重命名为“{ $to }”
renamed = 已将“{ $from }”重命名为“{ $to }”
restoring = 正在从{ trash }中还原 { $items } 个项目（{ $progress }）…
restored = 已从{ trash }中还原 { $items } 个项目
unknown-folder = 未知文件夹

### Errors
error-no-parent = “{$path}”没有上级文件夹
error-read-folder = 无法读取文件夹“{$path}”：{$error}
error-read-link = 无法读取链接“{$path}”：{$error}
error-file-type = “{$path}”不是文件、文件夹或链接
error-transfer = 无法将“{$from}”传输到“{$to}”：{$error}
error-open-reading = 无法打开“{$path}”进行读取
error-open-writing = 无法打开“{$path}”进行写入
error-reading = 无法读取文件
error-writing = 无法写入文件
error-delete-items = 共 {$count} 个项目，其中 {$failed} 个无法删除
error-archive-type = 不支持 {$kind} 类型的归档
error-file-name = 无法读取此文件的名称
error-stopped = 操作意外停止

## Open with
menu-open-with = 打开方式…
default-app = { $name }（默认）

## Show details
show-details = 显示详细信息
type = 类型：{ $mime }
items = 项目数：{ $items }
item-size = 大小：{ $size }
item-created = 创建时间：{ $created }
item-modified = 修改时间：{ $modified }
item-accessed = 访问时间：{ $accessed }
calculating = 正在计算…

## Finder bars
show-path-bar = 显示路径栏
show-status-bar = 显示状态栏
status-bar-items = { $count } 项
status-bar-selected = 已选择 {$count} 项（共 {$total} 项）
status-bar-available = {$counts}，可用 {$size}
finder-toolbar-search = 搜索

## Settings
settings = 设置
settings-other = 其他
single-click = 点按一次即可打开
show-recents = 在侧边栏中显示“最近使用”文件夹

### Appearance
appearance = 外观
theme = 主题
match-desktop = 跟随桌面
dark = 深色
light = 浅色

### Type to search
type-to-search = 输入时搜索
type-to-search-recursive = 搜索当前文件夹及其所有子文件夹
type-to-search-enter-path = 输入文件夹或文件的路径
type-to-search-select = 选择第一个匹配的文件或文件夹

# Context menu
add-to-sidebar = 添加到侧边栏
clear-recents-history = 清除最近使用记录
compress = 压缩…
copy-to = 复制到…
delete-permanently = 永久删除
eject = 弹出
extract-here = 解压到此处
new-file = 新建文件…
new-folder = 新建文件夹…
open-in-terminal = 在终端中打开
move-to = 移动到…
move-to-trash = 移到废纸篓
restore-from-trash = 从废纸篓中还原
remove-from-sidebar = 从侧边栏中移除
sort-by-name = 按名称排序
sort-by-modified = 按修改时间排序
sort-by-size = 按大小排序
sort-by-trashed = 按删除时间排序
remove-from-recents = 从“最近使用”中移除

## Desktop
add-widgets = 添加小组件…
edit-widgets = 编辑小组件
change-wallpaper = 更改壁纸…
desktop-appearance = 桌面外观…
display-settings = 显示器设置…

# Menu

## File
file = 文件
new-tab = 新建标签页
new-window = 新建窗口
reload-folder = 刷新文件夹
rename = 重命名…
close-tab = 关闭标签页
quit = 退出

## Edit
edit = 编辑
cut = 剪切
copy = 复制
copy-path = 复制路径
paste = 粘贴
select-all = 全选

## View
zoom-in = 放大
default-size = 默认大小
zoom-out = 缩小
view = 视图
grid-view = 网格视图
list-view = 列表视图
show-hidden-files = 显示隐藏文件
list-directories-first = 文件夹排在最前
gallery-preview = 画廊预览
menu-settings = 设置…
menu-about = 关于 Yu OS 文件…

## Sort
sort = 排序
sort-a-z = A-Z
sort-z-a = Z-A
sort-newest-first = 最新优先
sort-oldest-first = 最旧优先
sort-smallest-to-largest = 从小到大
sort-largest-to-smallest = 从大到小

## AI summary
ai-summarize = AI 摘要
ai-summary-title = AI 摘要 — {$name}
ai-summarizing = 正在让 AI 总结这个文件…
ai-summary-error = AI 无法总结这个文件。

## AI explanation
ai-explain = AI 解释
ai-explain-title = AI 解释 — {$name}
ai-explaining = 正在让 AI 解释这个文件…
ai-explain-error = AI 无法解释这个文件。

## AI Assist (sidebar)
ai-assist-title = AI 助手
ai-assist-description = 搜索本地文稿，并对所选文件执行 AI 操作。
ai-assist-search-placeholder = 搜索文稿…
ai-assist-search = 搜索
ai-assist-no-selection = 在当前标签页中选择一个文件，即可使用文件操作。
ai-assist-action-summarize = 总结
ai-assist-action-explain = 解释
ai-assist-action-find-similar = 查找相似文件
ai-assist-loading = 正在搜索…
ai-assist-empty = 在上方输入要搜索的内容，或选择一个文件操作。
ai-assist-empty-results = 没有找到匹配项。
ai-assist-error = AI 搜索失败。

## AI rewrite
ai-rewrite = AI 改写
ai-rewrite-title = AI 改写 — {$name}
ai-rewrite-instruction = 希望 AI 如何改写这个文件？
ai-rewrite-placeholder = 例如：翻译成英文、精简为 3 条要点、改为正式语气…
ai-rewrite-submit = 改写
ai-rewriting = 正在让 AI 改写这个文件…
ai-rewrite-error = AI 无法改写这个文件。
ai-rewrite-copy = 复制

## AI find similar
ai-find-similar = AI 查找相似文件
ai-no-text = AI 的回答中没有文字

close = 关闭

## Sidebar, tags and workspaces
favourites = 个人收藏
applications = App
locations = 位置
yuos-disk = Yu OS 磁盘
tags = 标签
tags-menu = 标签…
new-tag = 新建标签
new-tag-menu = 新建标签…
tag-name = 标签名称
tag-rename = 重命名“{$name}”…
tag-delete = 删除标签“{$name}”
tag-edit-title = 编辑标签“{$name}”
tag-exists = 标签已存在
tag-name-empty = 请输入标签名称
tag-name-long = 标签名称不能超过 64 个字符
tag-name-control = 标签名称不能包含控制字符
tag-not-found = 未找到标签“{$name}”
tag-updates-existing = 将更新现有标签的颜色并应用
tag-add = 添加“{$name}”
tag-remove = 移除“{$name}”
tag-red = 红色
tag-orange = 橙色
tag-yellow = 黄色
tag-green = 绿色
tag-blue = 蓝色
tag-purple = 紫色
tag-gray = 灰色
add-to-workspace-menu = 添加到工作区
add-to-workspace-count = 添加到工作区（{$count}）
added-to-workspace = 已添加到工作区“{$name}”
removed-from-workspace = 已从工作区“{$name}”移除
new-workspace = 新建工作区
new-workspace-menu = 新建工作区…
workspace-name = 工作区名称
workspace-name-empty = 请输入工作区名称
open-in-workspace = 在工作区中打开
workspace-open-failed = 无法打开工作区：{$error}
failed-operation = 操作失败
failed-operations = 多项操作失败
search-title = 搜索“{$term}”：{$name}
loading-higher-resolution = 正在加载更清晰的图像…
image-too-large = 此图像太大，无法显示（{$width} × {$height}）
image-memory = 内存不足：需要 {$needed} MB，可用 {$available} MB。请尝试关闭其他 App。
image-unreadable = 无法读取此图像的尺寸
date-modified = 修改日期
kind = 种类

## File kinds
kind-folder = 文件夹
kind-executable = 可执行文件
kind-generic = 文稿
kind-text = 文本文稿
kind-log = 日志文件
kind-config = 配置文件
kind-disk-image = 磁盘映像
kind-application = App
kind-calendar = 日历
kind-contact = 联系人
kind-torrent = 种子文件
kind-alias = 替身
kind-document = {$format} 文稿
kind-spreadsheet = {$format} 电子表格
kind-presentation = {$format} 演示文稿
kind-book = {$format} 图书
kind-image = {$format} 图像
kind-audio = {$format} 音频
kind-video = {$format} 视频
kind-archive = {$format} 归档
kind-package = {$format} 软件包
kind-reference = {$format} 引用文件
kind-source = {$format} 源代码
kind-script = {$format} 脚本
kind-header = {$format} 头文件
kind-style-sheet = {$format} 样式表
kind-font = {$format} 字体

## Yu Agent drawer
agent-folder-summary = “{$name}”包含 {$total} 个项目（{$folders} 个文件夹，{$files} 个文件）。
agent-step-trashed = 已将 {$count} 个项目移到废纸篓
agent-focused = 当前选中的是“{$name}”。在下方提问，或选择一个快捷操作。
agent-select-hint = 在列表中选择任意项目，或在下方提问。
agent-thinking = 正在思考…
agent-summarize = 总结
agent-explain = 解释
agent-find-similar = 查找相似文件
agent-open = 在 Yu Agent 中打开
agent-ask = 询问 Yu Agent…
agent-summarize-file = 总结“{$path}”
agent-summarize-folder = 总结此文件夹
agent-explain-file = 解释“{$path}”
agent-explain-folder = 解释此文件夹
agent-similar-file = 查找与“{$path}”相关的文件
agent-similar-folder = 查找与此文件夹相关的文件
agent-no-reply = 没有回复。
agent-step-limit = 已停止：达到步骤上限。
agent-stopped = 已停止。
agent-step-listed = 查看了 {$name}
agent-step-read = 读取了 {$name}
agent-step-searched = 搜索了“{$query}”
agent-step-created-folder = 创建了文件夹 {$name}
agent-step-created = 创建了 {$name}
agent-step-moved = 移动了 {$from} → {$to}
agent-step-copied = 复制了 {$from} → {$to}
agent-step-unknown = 未知操作 {$name}
