---
id: ux-find-popup-100-limit
title: Find in Files 弹窗像 IntelliJ 一样只列前 100 处
features: [M8]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-popup-100-limit
pr: 627
claimed: 2026-12-17
files: [src/ui/find_popup.rs, src/index/text_search.rs]
---

## 要做什么

IntelliJ 的 Find in Files 弹窗（`FindPopupPanel`）找到 `ShowUsagesAction.getUsagesPageSize()`（`ide.usages.page.size`，默认 100）处就停，右上角显示 “100+ matches in 12+ files”，要看全部用 Open in Find Window。Junction 的弹窗上限是 1000 行，在大项目里显示成 “1023+ matches in 118+ files”，也多搜了很多。

- 弹窗上限改成 100，截断时显示 “100+ matches in N+ files”；
- Replace All 的确认框以前用弹窗里截断的计数（“Replace 100+ occurrences … in 7+ files?”），改成先在后台数全，显示准确的数（IntelliJ 也是数完全部再问）。

## 进度

- 2026-12-17：做完。`find_popup::POPUP_LIMIT` 1000 → 100；截断时右上角的数取 `min(occurrences, POPUP_LIMIT)`（`search` 按行截断，但每个文件的出现次数是数全的，不取小会显示成 “130+”）。`replace_all` 在截断时用新的 `text_search::count`（`scan_files` 数出现次数和文件数，不生成预览行）在后台数全，再 `confirm_replace_all` 打开确认框；没截断时直接用弹窗的数。
- 实测：3000 个文件的仓库（本仓库的副本）搜 `self.sel`，弹窗显示 “100+ matches in 20+ files”，Replace All 问 “Replace 1028 occurrences … in 121 files?”，和 `grep -o` 数的一样；取消后文件没变。在这个仓库里输入关键字时 gdb 采样主线程基本空闲，搜索本身没有性能问题。
