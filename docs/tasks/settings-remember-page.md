---
id: settings-remember-page
title: Settings 记住上次的页面；搜索框有字时 Esc 先清空
features: [M1]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/settings-remember-page
pr:
claimed: 2026-12-31
files: [src/ui/settings_dialog.rs, src/settings.rs]
---

## 要做什么

- 每次打开 Settings 都回到 Appearance。IntelliJ 记住上次选的页面（`settings.editor.selected.configurable`），重启后也在。
- 搜索框里有字时按 Esc 直接关掉对话框。IntelliJ 的 `SettingsEditor.cancel` 先清空过滤词，再按一次才关。

## 进度
