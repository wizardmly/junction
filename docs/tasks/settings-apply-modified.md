---
id: settings-apply-modified
title: "Settings 的 Apply 按钮没有改动时置灰"
features: [Settings 对话框结构]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/settings-apply-modified
pr: 910
claimed: 2026-12-31
files: [src/ui/settings_dialog.rs, src/ui/keymap_page.rs, src/ui/sdk_manager.rs]
---

## 要做什么

IntelliJ 的 Settings 里 Apply 只在有改动时可点；Junction 里一直可点。

## 进度

- 2026-12-31：做完。`SettingsView::modified`：把 Apply 会写的东西（`edited()` 经 `copy_options` 落到现有设置上、Live Templates 草稿和正在编辑的模板字段、`KeymapPage::modified`、`SdkManagerView::modified`）和现状比，没区别就置灰。改回原值也会重新置灰。以后给 `apply` 加新内容时要同时加进 `modified`。GitHub / GitLab 账号和 Directory Mappings 页本来就是即时生效，不参与。Linux Xvfb 实测：打开时置灰；勾选项、字号、换 keymap 后可点，Apply 或改回后置灰；Gradle、Android SDK 页打开时置灰。
