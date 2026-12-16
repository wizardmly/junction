---
id: ux-xml-sync-tag-names
title: XML / HTML 里改开始标签名时结束标签跟着改（IntelliJ 的 XmlTagNameSynchronizer）
features: 9. 设置（Smart Keys）、49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-sync-tag-names
pr:
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs, vendor/gpui-component/src/input/mod.rs, src/index/xml_typed.rs, src/ui/file_editor.rs, src/settings.rs, src/ui/settings_dialog.rs
---

## 要做什么

照 IntelliJ 的 `XmlTagNameSynchronizerImpl` 和 XmlSyncTagCommunityTest，Smart Keys › HTML/CSS 的 “Simultaneous '<tag></tag>' editing”（默认开）：

- 在开始标签名里输入、删除、选中替换，结束标签名同步改；反过来改结束标签名，开始标签同步改。
- 名字删空后再输入仍然同步（`<a| x></a>` 退格再输 `b` 得到 `<b x></b>`）。
- 输入不是名字字符（空格等）就断开。一次撤销同时撤回两边。
- 设置页加这个选项。

## 进度
