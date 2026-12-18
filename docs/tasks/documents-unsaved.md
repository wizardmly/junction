---
id: documents-unsaved
title: Call Hierarchy 和 Structure 跟着没保存的改动走
features: [M8]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/documents-unsaved
pr: 655
claimed: 2026-12-18
files: [src/index/service.rs, src/index/store.rs, src/ui/file_editor.rs, src/ui/structure_view.rs]
---

## 要做什么

接着 #652：Xvfb 实测 Usages.kt 在类里加 `val extra = 2` 和 `fun twice() = inc()` 两行不保存：
- `inc` 上 Ctrl+Alt+H 的调用者是 get()、inc()（recursive call）、reset()，实际只有 twice()：`callers_of` 从磁盘读文件，偏移量却是编辑器的。
- Structure（Alt+7）还是保存时的样子，没有 extra 和 twice。IntelliJ 的 PSI 跟着文档走，结构视图边打字边更新。

## 进度

- 2026-12-18：
  - `CodeIndex` 加 `documents`（打开文件没保存的文本，按路径），`edited(path, Option<text>)` 更新它：有文本时在后台 `sync_editor_text`（#652），
    这个文件的符号变了就发 `IndexEvent::Edited(path)`；`None`（保存后、文本和保存的一样）时删掉。
  - `FileEditor::update_hierarchy`（编辑停下 400 ms 后算 gutter 图标的地方）调 `edited`；`save_now` 保存成功后调 `edited(.., None)`。
  - `read_file` / `file_text` / `member_texts` 先读 `documents`：Call Hierarchy 的 `callers_of` / `callees_of` 和它们读别的文件时都用编辑器文本。
  - `sync_text` 返回是否重建了条目。Structure view 收到当前文件的 `Edited` 就重读（没有用 `Changed`：那会让所有编辑器、Project 视图跟着刷新）。
  - Linux Xvfb 实测：Usages.kt 加 `val extra = 2`、`fun twice() = inc()` 不保存，`inc` 上 Ctrl+Alt+H 只列 twice()（以前是 get()、inc() recursive、reset()），
    Alt+7 的 Structure 里有 extra、twice()。
  - 没做：File Structure 弹窗（Ctrl+F12）是打开时读，本来就会在查询时同步；Find Usages 读别的打开且没保存的文件还走磁盘（`usages_with` 只接当前文件）。
