---
id: ux-macos-keymap-find-lag
title: macOS 默认 keymap 的 Go to Class / File / Symbol 照 AS（⌘O / ⇧⌘O / ⌥⌘O），大项目里 Find in Files 弹窗立即出现
features: [Go to File/Class/Symbol, Find in Files]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: claude/project-thread-ylx3uw
pr: 399
claimed: 2026-12-07
files: [src/ui/workspace/mod.rs, src/ui/workspace/search.rs, src/ui/find_popup.rs, src/ui/file_menus.rs, src/ui/workspace/empty_editor.rs, src/ui/workspace/chrome.rs]
---

## 要做什么

Megan 在 macOS 上反馈：

1. 大项目里按 ⇧⌘F 要卡一会才弹出 Find in Files。
2. ⌃N / ⌘N 唤不出类搜索，macOS 的 keymap 像没生效。

IntelliJ 的 macOS keymap（`platform/platform-resources/src/keymaps/Mac OS X 10.5+.xml`）：Go to Class `meta O`，Go to File `meta shift O`，Go to Symbol `meta alt O`，⌘N 是 Generate。Junction 在 macOS 上把这三个绑成了 Windows keymap 换 ⌘（⌘N / ⇧⌘N / ⌥⇧⌘N），而 ⌘N 在编辑器里被 Generate 先接走，所以编辑器里按 ⌘N 不出类搜索。

## 进度

- 2026-12-07：
  - keymap：`ui/workspace/mod.rs` 里 Go to File / Class / Symbol 按平台分开绑：Windows / Linux 仍是 Ctrl+Shift+N / Ctrl+N / Ctrl+Alt+Shift+N，macOS 改成 ⇧⌘O / ⌘O / ⌥⌘O（照 `Mac OS X 10.5+.xml` 的 `GotoFile` / `GotoClass` / `GotoSymbol`）。⌘N 留给编辑器的 Generate（和 AS 一样）。Sync Project with Gradle Files 在 macOS 上不再绑 ⇧⌘O（以前和 Go to File 抢同一个键，后绑的 Sync 赢），标题栏提示、Find Action、Build 窗口空状态的文字跟着改。`file_menus::shortcut_label` 加了 Ctrl+N → ⌘O、Ctrl+Shift+N → ⇧⌘O、Ctrl+Alt+Shift+N → ⌥⌘O、Alt+Insert → ⌘N 的映射（Find Action 列表显示用）；空编辑区的 Go to File 提示改成 ⇧⌘O。
  - Find in Files 卡顿：`Workspace::scope_data` 每次打开弹窗都在 UI 线程上调 `index::store::list_files`（git ls-files、`git::roots::scan_nested` 遍历目录树找嵌套仓库、读排除列表）只为了算 Module 标签的模块列表，大项目上要几百毫秒到几秒。改成 `Workspace::load_find_modules` 在后台列，列完调 `FindPopup::set_modules`；弹窗先用上一次的模块列表。搜索本身原来就在后台（`CodeIndex::find_text`）。
  - Linux 上 `cargo build` 无新增警告、`cargo test` 904 个全过；macOS 的键位需要在 Mac 上验证。
  - 没做：Megan 提到的 Gradle 编译慢由另一个线程处理。
