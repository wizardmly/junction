---
id: ux-macos-keymap-find-lag
title: macOS 默认 keymap 的 Go to Class / File / Symbol 照 AS（⌘O / ⇧⌘O / ⌥⌘O），大项目里 Find in Files 弹窗立即出现
features: [Go to File/Class/Symbol, Find in Files]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: claude/project-thread-ylx3uw
pr:
claimed: 2026-12-07
files: [src/ui/workspace/mod.rs, src/ui/workspace/search.rs, src/ui/find_popup.rs, src/ui/file_menus.rs, src/ui/workspace/empty_editor.rs, src/ui/workspace/chrome.rs]
---

## 要做什么

Megan 在 macOS 上反馈：

1. 大项目里按 ⇧⌘F 要卡一会才弹出 Find in Files。
2. ⌃N / ⌘N 唤不出类搜索，macOS 的 keymap 像没生效。

IntelliJ 的 macOS keymap（`platform/platform-resources/src/keymaps/Mac OS X 10.5+.xml`）：Go to Class `meta O`，Go to File `meta shift O`，Go to Symbol `meta alt O`，⌘N 是 Generate。Junction 在 macOS 上把这三个绑成了 Windows keymap 换 ⌘（⌘N / ⇧⌘N / ⌥⇧⌘N），而 ⌘N 在编辑器里被 Generate 先接走，所以编辑器里按 ⌘N 不出类搜索。

## 进度
