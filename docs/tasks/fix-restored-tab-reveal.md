---
id: fix-restored-tab-reveal
title: 重新打开工程时，恢复的当前编辑器标签没有滚到可见处
features: [编辑器标签]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-restored-tab-reveal
pr:
claimed: 2026-12-08
files: [src/ui/workspace/tabs.rs, src/ui/workspace/mod.rs]
---

## 要做什么

标签多到一行放不下时，重新打开工程，恢复出来的当前文件（比如 nowinandroid 里排在后面的 NiaAppState.kt）的标签留在右边看不见的地方，标签栏停在最左边，看不出当前是哪个文件；之后再用 Go to File 打开同一个文件也不会滚过去，因为当前标签没变。IntelliJ 选中的标签总在可见范围里。切换标签（Ctrl+E、Go to File 打开别的文件）时是好的。

## 进度
