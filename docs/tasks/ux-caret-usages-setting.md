---
id: ux-caret-usages-setting
title: 光标处用处高亮的设置开关
features: [光标处标识符的用处高亮]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-caret-usages-setting
pr: 379
claimed: 2026-12-06
files: [src/settings.rs, src/ui/settings_dialog.rs, src/ui/file_editor/caret_usages.rs]
---

## 要做什么

IntelliJ 的 Settings › Editor › General › Highlight on Caret Movement 有 “Highlight usages of element at caret” 开关（默认开）。ux-caret-usages 做了高亮但不能关。

## 进度

- 2026-12-06：`DiffSettings::highlight_usages_at_caret`（默认 true，存为 `diff_highlight_usages_at_caret`）；设置页 Editor › General 加 “Highlight on Caret Movement” 一节和复选框，搜索关键字也加了；`caret_usages.rs` 的 `show_caret_usages` 关着时不高亮（Highlight Usages in File 不受影响）。Linux 实测：设置里搜 “caret” 定位到这一项。
