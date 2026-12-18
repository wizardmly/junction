---
id: ux-cyclic-expand-word
title: Cyclic Expand Word（Alt+/、Alt+Shift+/），用文件里的词补全光标前的词
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-cyclic-expand-word
pr:
claimed: 2026-12-18
files: [src/domain/word_expand.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs]
---

## 要做什么

IntelliJ 的 `HippieCompletion` / `HippieBackwardCompletion`（Cyclic Expand Word，$default 键 Alt+/ 和 Alt+Shift+/，macOS ⌥/ 和 ⌥⇧/）：`HippieWordCompletionHandler` 取光标前的半个词作前缀，在文件里找以它开头（驼峰匹配）的词，Alt+/ 先换成光标前最近的那个，再按依次往前；Alt+Shift+/ 先换成光标后最近的，再按依次往后；走完一圈换回原来的前缀。不弹列表，直接替换，多个光标一起换。Junction 现在没有。

## 进度
