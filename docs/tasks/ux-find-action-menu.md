---
id: ux-find-action-menu
title: Find Action 能搜到主菜单里的命令，支持 IntelliJ 的同义词
features: [Find Action（Ctrl+Shift+A）]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-action-menu
pr: 398
claimed: 2026-12-07
files: [src/ui/workspace/menu.rs, src/ui/workspace/search.rs, src/ui/search_everywhere.rs]
---

## 要做什么

IntelliJ 的 Find Action 能搜到菜单里的所有命令。我们的 Find Action 只有 Git、Navigate、Code、Window 几组手写的条目，主菜单里的 Settings 以外很多命令搜不到：Open…、Get from Version Control…、Project Structure…、SDK Manager、Analyze APK…、Edit Configurations…、View Breakpoints… 等。IntelliJ 里搜 “clone” 能找到 Get from Version Control…（它的 `<synonym>` 是 Clone、Checkout），我们找不到。

## 进度

- 2026-12-07：
  - `menu.rs` 加了 `find_action_entries`：主菜单里 Find Action 还没有的命令（File 的 Open… / Get from Version Control… / Create Git Repository… / Close Project / Local History 的 Show Project History、Recent Changes / Settings… / Project Structure… / Exit，View 的 Hide All Tool Windows，Navigate 的 Recent Locations / Last Edit Location，Build 的 Download Sources / Generate Signed Bundle / APK… / Analyze APK…，Run 的 Apply Changes / Apply Code Changes / Edit Configurations… / View Breakpoints…，Tools 的 SDK Manager，Help 的 Keyboard Shortcuts / About）。分组列显示菜单路径（如 “File | Local History”）。有 gpui action 的条目从 workspace 派发同一个 action（焦点不在 workspace 里时先聚焦），快捷键从当前 keymap 取，不用手写。
  - `ActionEntry` 加了 `synonyms`，搜索时名字和同义词取最高分。Get from Version Control… 的同义词照 IntelliJ ActionsBundle：Clone、Checkout。
  - Settings… 以前在 Find Action 里显示在 Git 组（它来自 VCS 弹窗的列表），改成 File。
  - Linux 实测：搜 “clone” 出 Get from Version Control…，搜 “sett” 出 Settings…（File，Ctrl+Alt+S），搜 “project struct” 回车打开 Project Structure。
  - 没做：Git 菜单里 GitHub / GitLab、Current File、Directory Mappings、Update Submodules 这几项；View › Appearance 的主题和 Compact Mode（IntelliJ 里是带开关的条目）。
