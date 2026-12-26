---
id: ux-find-in-files-history
title: Find in Files 的搜索历史，和编辑器查找栏共用
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-in-files-history
pr: 782
claimed: 2026-12-26
files: src/ui/find_popup.rs, src/ui/find_bar.rs
---

## 要做什么

IntelliJ 的 Find in Files 和查找栏共用最近搜索过的字符串（Alt+↓ 或点放大镜），Junction 的 Find in Files 没有历史。

## 进度

- 2026-12-26：做完。`find_bar::History`（列表和存取）两边共用；打开结果、Open in Find Window、替换、Escape 时记入。没做：多行搜索（`text_search` 按行匹配）；历史不跨重启保存。
