---
id: ux-stripe-traffic-light
title: error stripe 顶部的问题计数小部件
features: [编辑器 error stripe]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-stripe-traffic-light
pr: 383
claimed: 2026-12-06
files: [src/ui/file_editor/error_stripe.rs]
---

## 要做什么

IntelliJ 编辑器右上角、error stripe 上面有 inspection 小部件（以前叫 traffic light）：错误、警告各一个图标加数量，没有问题时是绿勾，点击打开 Problems。Junction 的 stripe（#380–#382）没有。

## 进度

- 2026-12-06：`error_stripe.rs` 新加 `render_traffic_light(errors, warnings, cx)`：在 stripe 的 div 里绝对定位到右上角（向左盖住编辑器的右上角，和 IntelliJ 一样），`as_icons::STATUS_ERROR` / `STATUS_WARNING` + 数量，没有问题时 `STATUS_SUCCESS`；悬停提示 “N errors, M warnings. Click to open Problems”（没有问题时 “No problems found”）；点击 dispatch `workspace::ToggleProblemsWindow`（编辑器有焦点时 `shortcut_tool` 只会打开、不会关）；`on_mouse_down` 里 `stop_propagation`，不触发跳行。数量在 `render_error_stripe` 收集问题标记时顺带数出来。标记区移到小部件下面（`TOP = 22px` 起），点击跳行的处理挂在标记区上。nowinandroid 实测：打开 InterestsViewModel.kt 显示绿勾；加一行语法错误后显示红图标和 1，点击打开 Problems（File 页签列出 “Unexpected tokens”）。
- 没做：IntelliJ 小部件里的上一个 / 下一个问题箭头、高亮级别（Highlight: All Problems / Syntax / None）菜单；悬停 stripe 时的代码预览（lens）。
