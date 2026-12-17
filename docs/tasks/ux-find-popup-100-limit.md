---
id: ux-find-popup-100-limit
title: Find in Files 弹窗像 IntelliJ 一样只列前 100 处
features: [M8]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-popup-100-limit
pr:
claimed: 2026-12-17
files: [src/ui/find_popup.rs, src/index/text_search.rs]
---

## 要做什么

IntelliJ 的 Find in Files 弹窗（`FindPopupPanel`）找到 `ShowUsagesAction.getUsagesPageSize()`（`ide.usages.page.size`，默认 100）处就停，右上角显示 “100+ matches in 12+ files”，要看全部用 Open in Find Window。Junction 的弹窗上限是 1000 行，在大项目里显示成 “1023+ matches in 118+ files”，也多搜了很多。

- 弹窗上限改成 100，截断时显示 “100+ matches in N+ files”；
- Replace All 的确认框以前用弹窗里截断的计数（“Replace 100+ occurrences … in 7+ files?”），改成先在后台数全，显示准确的数（IntelliJ 也是数完全部再问）。

## 进度
