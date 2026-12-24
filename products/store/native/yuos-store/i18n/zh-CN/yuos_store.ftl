app-name = Yu OS 应用商店
back = 返回
cancel = 取消
check-for-updates = 检查更新
checking-for-updates = 正在检查更新…
close = 关闭
install = 安装
install-as-admin = 以管理员身份安装
no-installed-applications = 没有已安装的 App。
no-updates = 所有已安装的 App 都是最新的。
no-results = 没有找到与“{$search}”匹配的结果。
ai-search-ask-yu = 让 Yu 帮你找 App
ai-search-ask-yu-q = 让 Yu 帮你查找与“{ $query }”相关的 App
ai-search-ask-yu-hint = 描述你想做什么，Yu 会用 AI 在应用商店中搜索。
notification-in-progress = 正在进行安装和更新。
package-status-awaiting-approval = 等待系统批准
package-status-approval-ready = 已批准，请在“操作”中继续
package-status-in-progress = 正在进行，尚未确认
package-status-unconfirmed = 状态未知，请检查系统状态
package-status-failed = 失败，请查看“操作”
open = 打开
see-all = 查看全部
uninstall = 卸载
update = 更新
update-all = 全部更新
place-on-desktop = 放置到桌面
place-applet = 放置小部件
place-applet-desc = 先选择要将小部件添加到哪里，再调整它的位置。
panel = 面板
dock = Dock
place-and-refine = 放置并调整
# Codec dialog
codec-title = 要安装额外的软件包吗？
codec-header = “{$application}”需要额外的软件包来提供“{$description}”。
codec-footer =
    在某些国家或地区，使用这些额外的软件包可能受到限制。
    你必须确认以下任一条件成立：
     • 这些限制不适用于你合法居住的国家或地区
     • 你有权使用此软件（例如拥有专利许可）
     • 你仅将此软件用于研究目的
codec-error = 安装软件包时出错。
codec-installed = 软件包已安装。
# Progress footer
details = 详情
dismiss = 关闭消息
operations-running = {$running} 个操作正在运行（{$percent}%）…
# Repository add error dialog
repository-add-error-title = 无法添加仓库
# Repository remove dialog
repository-remove-title = 要移除仓库“{$name}”吗？
repository-remove-body = 移除此仓库将{ $dependency ->
        [none] 删除
       *[other] 移除“{$dependency}”，并删除
    }以下 App 和项目。如果以后重新添加此仓库，需要重新安装它们。
add = 添加
adding = 正在添加…
remove = 移除
removing = 正在移除…
# Uninstall Dialog
uninstall-app = 要卸载 {$name} 吗？
uninstall-app-warning = 卸载 {$name} 会删除它的数据。
create = 创作
work = 工作
develop = 开发
learn = 学习
game = 游戏
relax = 娱乐
socialize = 社交
utilities = 实用工具
applets = 小部件
installed-apps = 已安装的 App
updates = 更新

## Applets page

enable-applet-sources = 请启用 Flathub 和 Yu OS Flatpak，以查看可用的小部件。
manage-repositories = 管理仓库
# Explore Pages
editors-choice = 编辑推荐
popular-apps = 热门 App
made-for-yuos = 专为 Yu OS 打造
new-apps = 新 App
recently-updated = 最近更新
development-tools = 开发工具
scientific-tools = 科学工具
productivity-apps = 效率 App
graphics-and-photography-tools = 图形与摄影工具
social-networking-apps = 社交 App
games = 游戏
music-and-video-apps = 音乐与视频 App
apps-for-learning = 学习 App
# Details Page
source-installed = { $source }（已安装）
source-system = 系统
source-local = 本地安装包
developer = 开发者
unknown-developer = 未知开发者
app-developers = { $app } 开发者
monthly-downloads = Flathub 月下载量
licenses = 许可证
proprietary = 专有软件

## App URLs

bug-tracker = 问题跟踪
contact = 联系方式
donation = 捐赠
faq = 常见问题
help = 帮助
homepage = 主页
translate = 翻译

# Context Pages

## Operations

operations = 操作
no-operations = 没有操作记录。
pending = 等待中
failed = 失败

## Settings

settings = 设置

## Release notes

latest-version = 最新版本
release-date = { $year }年{ $month }月{ $day }日
no-description = 没有描述。

## Repositories

recommended-flatpak-sources = 推荐的 Flatpak 来源
custom-flatpak-sources = 自定义 Flatpak 来源
import-flatpakrepo = 导入 .flatpakrepo 文件以添加自定义来源
no-custom-flatpak-sources = 没有自定义 Flatpak 来源
import = 导入
no-flatpak = 不支持 Flatpak
software-repositories = 软件仓库

### Appearance

appearance = 外观
theme = 主题
match-desktop = 跟随桌面
dark = 深色
light = 浅色
addons = 附加组件
view-more = 查看更多
delete-app-data = 永久删除 App 数据
uninstall-app-flatpak-warning = 卸载 {$name} 会保留它的文稿和数据。
uninstall-local-appimage = App 文件会被删除，文稿和设置会保留。
uninstall-local-run = 将打开 {$name} 自带的卸载程序。
uninstall-local-directory = 这个 App 的文件夹和其中的所有内容都会被删除：{$directory}
uninstall-local-leftovers = {$name} 没有自带卸载程序。它会从 App Store 和 Launchpad 中消失，但已安装的文件仍会留在电脑上。
version = 版本 {$version}
system-package-updates = 软件包更新
system-packages-summary = { $count } 个软件包
system-packages = 系统软件包
flatpak-runtimes = Flatpak 运行时
comment = Yu OS 桌面的应用商店
keywords = App;软件;应用商店;商店;
search = 搜索
search-results = 找到 {$count} 个与“{$search}”相关的结果
source = 来源
version-label = 版本
about = 简介
links = 链接
release-notes = 更新说明
ask-yu-short = 问问 Yu
ask-yu-placeholder = 询问关于 App 的问题…
ask-yu-send = 发送
ask-yu-question-limit = 问题不能超过 { $limit } 个字符。
ask-yu-permission-denied = 请在“设置 → App”中允许应用商店使用聊天模型。{ $error }
ask-yu-failed = Yu 无法回答：{ $error }
ask-yu-empty-response = 模型没有返回内容。
ask-yu-search-limit = 已达到目录搜索次数上限，请试试更具体的问题。
ask-yu-invalid-tool = 模型请求了应用商店不支持的操作。
categories = 分类
library = 资料库

yuos-apps = Yu App
linux-apps = Linux App
linux-system-updates = Linux App
yuos-version-pair = 已安装：{ $current } → 可用：{ $available }
yuos-update-version = 版本 { $version }
yuos-catalog-loading = 正在加载已签名的 Yu App 目录…
yuos-catalog-unavailable = 已签名的 Yu App 目录不可用：{ $error }
yuos-no-apps = 没有适用于此架构的 Yu App。
yuos-no-updates = 没有找到 Yu App 的更新。
package-requests = 正在安装
package-request-overlap = 另一个相关请求（{$invocation}）尚未完成。请检查系统状态，不要重复此操作。
package-request-submitting = 正在提交另一个相关请求。
codec-installation-unconfirmed = 系统尚未确认安装请求，编解码器还没有安装成功。请检查系统状态，或直接关闭（不会报告安装成功）。

## Operations
operation-installing = 正在从“{ $source }”安装 { $name }（{ $percent }%）…
operation-uninstalling = 正在卸载来自“{ $source }”的 { $name }（{ $percent }%）…
operation-updating = 正在从“{ $source }”更新 { $name }（{ $percent }%）…
operation-adding-repositories = 正在添加仓库 { $names }（{ $percent }%）
operation-removing-repositories = 正在移除仓库 { $names }（{ $percent }%）
install-failed = 无法从“{ $source }”安装 { $name }
uninstall-failed = 无法卸载来自“{ $source }”的 { $name }
update-failed = 无法从“{ $source }”更新 { $name }
add-repositories-failed = 无法添加仓库
remove-repositories-failed = 无法移除仓库
mixed-package-actions = 不能同时安装和移除软件包。请每次只选择一种操作；尚未提交任何请求。
permission-required = 此操作需要权限（{ $error }）。你可以让 Agent 解释这个请求。
inhibit-reason = 应用商店正在安装或移除软件
backend-not-found = 找不到软件包后端 { $name }
package-error = { $details }（代码 { $code }）
unspecified-error = 未知错误
flatpak-replace-failed = 无法将 { $old } 替换为 { $new }：{ $error }

## Installation of Yu Apps
package-waiting = 正在等待批准。
package-approved = 已批准，可以继续。
package-installing = 正在安装…
package-completed = 已完成。
package-failed = 失败：{ $error }
package-not-applied = 无法完成更新。
package-in-progress = 正在进行…
package-checking = 正在检查安装状态…
package-status-unavailable = 无法获取状态：{ $error }
package-select-one = 请选择一个 Yu App
package-no-version = 此官方 App 没有经过验证的发布版本
package-history-full = 等待处理的安装请求过多，请等现有请求完成后再试。
package-no-data = 无法访问应用商店的数据，安装请求未提交
package-no-outcome = 系统没有返回结果
package-not-confirmed = 系统尚未确认此请求的结果

## Importing a repository file
flatpak-repo-file = Flatpak 仓库文件
import-unknown-scheme = 不支持 { $url } 的协议：{ $scheme }
import-failed = 无法导入仓库：{ $error }
import-no-file-name = “{ $path }”没有文件名
import-read-failed = 无法读取“{ $path }”：{ $error }

## .run 安装程序和 AppImage
local-run-about = 这个安装程序会在电脑上运行自己的代码，请只安装来源可信的文件。
local-appimage-about = App Store 会保留一份副本，安装后可以删除这个文件。
local-no-apps = 已安装，没有添加可以打开的 App。
local-not-installed = 这个 App 已经不在电脑上了。
local-not-finished = 安装程序没有完成。
local-exit-code = 安装程序已停止，代码 { $code }。
local-uninstall-incomplete = 卸载程序已关闭，但 App 仍在电脑上。
