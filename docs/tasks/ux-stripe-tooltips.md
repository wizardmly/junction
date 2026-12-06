---
id: ux-stripe-tooltips
title: error stripe 标记的悬停提示
features: [编辑器 error stripe]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-stripe-tooltips
pr: 382
claimed: 2026-12-06
files: [src/ui/file_editor/error_stripe.rs]
---

## 要做什么

IntelliJ 鼠标停在 error stripe 的标记上会弹出提示（各高亮的 `errorStripeTooltip`：问题的描述、书签等）。Junction 的 stripe（#380、#381）只能点，不能看是什么。

## 进度

- 2026-12-06：`render_error_stripe` 在画标记的同时收集 `tips: Vec<(行, 颜色, 文字)>`：改动 “Added / Modified / Deleted lines”，书签 “Bookmark”（有助记符时 “Bookmark 3”），Find 命中 “Search result”，用处 “Usage” / “Write usage”，问题 “Error: …” / “Warning: …”。`buckets` 把标记按行在文件中的位置分进 200 个悬停槽（`SLOTS`），每个有标记的槽是一个绝对定位、高 1/200（至少 4px）的透明 div，带 `tooltip`；提示内容 `tip_content` 在悬停时才生成：每行先是行号和该行文字（超过 80 字截断），下面每个标记一行带颜色块，最多 4 行，多的写 “N more lines”。点击仍由外层 div 处理（子 div 不拦截）。单元测试 `marks_group_into_hover_slots`。nowinandroid 实测：Ctrl+Shift+F7 后停在粉色标记上显示 “53 private val selectedTopicId = … / Write usage”，停在绿色细条上显示 “31 // added line one / Added lines”。
- 没做：IntelliJ stripe 顶部的问题计数小部件（红黄图标 + 数字，点开 Problems）；悬停时的代码预览（lens）。
