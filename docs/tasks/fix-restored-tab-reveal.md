---
id: fix-restored-tab-reveal
title: 重新打开工程时，恢复的当前编辑器标签没有滚到可见处
features: [编辑器标签]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-restored-tab-reveal
pr: 428
claimed: 2026-12-08
files: [src/ui/workspace/tabs.rs, src/ui/workspace/mod.rs]
---

## 要做什么

标签多到一行放不下时，重新打开工程，恢复出来的当前文件（比如 nowinandroid 里排在后面的 NiaAppState.kt）的标签留在右边看不见的地方，标签栏停在最左边，看不出当前是哪个文件；之后再用 Go to File 打开同一个文件也不会滚过去，因为当前标签没变。IntelliJ 选中的标签总在可见范围里。切换标签（Ctrl+E、Go to File 打开别的文件）时是好的。

## 进度

- 2026-12-08：原因是 `render_tab_bar` 只在当前标签或标签数变化后的那一帧调一次 `ScrollHandle::scroll_to_item`，而它用的是上一帧布局里子元素的位置；重开工程的第一帧还没有布局，这一次就落空了，之后当前标签不再变化也不会再试。改为 `tab_revealed` 记住每组的（当前标签、标签数、剩余次数）：每帧检查当前标签是否已在可见区（`bounds_for_item` 加上滚动偏移），不在就 `scroll_to_item` 并通过 `cx.defer` 再要一帧，最多 4 次；看到后剩余次数归零，之后用户用滚轮滚走也不会被拉回来。实测（Xvfb、nowinandroid、16 个标签）：重启后 NiaAppState.kt 标签直接可见；滚轮横向滚动正常；Project 窗口聚焦时空闲 CPU 10 tick/10 s，没有持续重绘。
