---
id: documents-unsaved
title: Call Hierarchy 和 Structure 跟着没保存的改动走
features: [M8]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/documents-unsaved
pr:
claimed: 2026-12-18
files: [src/index/service.rs, src/index/store.rs, src/ui/file_editor.rs, src/ui/structure_view.rs]
---

## 要做什么

接着 #652：Xvfb 实测 Usages.kt 在类里加 `val extra = 2` 和 `fun twice() = inc()` 两行不保存：
- `inc` 上 Ctrl+Alt+H 的调用者是 get()、inc()（recursive call）、reset()，实际只有 twice()：`callers_of` 从磁盘读文件，偏移量却是编辑器的。
- Structure（Alt+7）还是保存时的样子，没有 extra 和 twice。IntelliJ 的 PSI 跟着文档走，结构视图边打字边更新。

## 进度
