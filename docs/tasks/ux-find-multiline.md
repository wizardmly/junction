---
id: ux-find-multiline
title: Find in Files / Replace in Files 多行查找
features: 第 12 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-multiline
pr: 786
claimed: 2026-12-26
files: src/ui/find_popup.rs, src/index/text_search.rs, src/ui/find_view.rs
---

## 要做什么

IntelliJ 的 Find in Files 可以查多行文本（Ctrl+Shift+Enter 换行，或带着多行选区打开）。Junction 的查找栏已经支持，Find in Files 还不行。

## 进度

- 2026-12-26：做完。`find_popup` 的两个框换成 `TextareaState`；`text_search::compile` 把查询里的换行当成 `\r?\n`，`replace` 按文件的换行写入输入的换行（正则替换串里的 `\n` 转义保持原样）。坑：`update_preview` 设光标会让预览抢焦点，原来只把焦点还给查找框。没做：结果行只显示命中的第一行。
