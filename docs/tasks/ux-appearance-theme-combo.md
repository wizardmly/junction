---
id: ux-appearance-theme-combo
title: Settings › Appearance 的主题选择改成 AS 的下拉框加 Sync with OS
features: [主题]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-appearance-theme-combo
pr: 401
claimed: 2026-12-07
files: [src/ui/settings_dialog.rs]
---

## 要做什么

AS（IntelliJ 的 AppearanceConfigurable）的 Appearance 页第一行是 “Theme:” 下拉框，旁边是 “Sync with OS” 勾选框；下面是 “UI Options” 组，里面有 “Compact mode”，说明文字 “UI elements take up less screen space”。我们的是 Dark / Light / Sync with OS 三个单选按钮，Compact mode 直接跟在后面。

## 进度

- 2026-12-07：`settings_dialog.rs` 的 `appearance()` 重写：Theme 用带下拉菜单的按钮做成下拉框（值靠左、箭头靠右、宽 180），选项 Dark / Light，当前项打勾；选了主题就关掉 Sync with OS；Sync with OS 是勾选框；加了 “UI Options” 小标题，Compact mode 的说明照 IntelliJ 的 IdeBundle。搜索关键词加了 “UI Options”。Linux 实测：下拉框选 Light 后点 Apply，整个界面换成亮色。
- 没做：IntelliJ Sync with OS 旁边的齿轮（分别选亮 / 暗时用的主题）、自定义字体、Accessibility、Tool Windows 等其他组（我们没有对应功能）。
