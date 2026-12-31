---
id: settings-remember-page
title: Settings 记住上次的页面；搜索框有字时 Esc 先清空
features: [M1]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/settings-remember-page
pr: 906
claimed: 2026-12-31
files: [src/ui/settings_dialog.rs, src/settings.rs]
---

## 要做什么

- 每次打开 Settings 都回到 Appearance。IntelliJ 记住上次选的页面（`settings.editor.selected.configurable`），重启后也在。
- 搜索框里有字时按 Esc 直接关掉对话框。IntelliJ 的 `SettingsEditor.cancel` 先清空过滤词，再按一次才关。

## 进度

- 2026-12-31：`Settings.settings_page`（存 `settings_page=`，值是 `Page` 的 Debug 名），对话框 `on_close` 时写入，`SettingsView::new` 读出；`open_page` 指定页面时照旧。根上 `capture_action` 拦 `input::Escape`，搜索框非空就清空并停止传递。
- Linux Xvfb 实测：Cancel 后再开回到 Editor Tabs；搜索 “font” 后 Esc 清空、再 Esc 关闭，重开回到当时的页面。Windows 未实测。
