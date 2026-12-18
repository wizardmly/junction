---
id: nav-unsaved-text
title: 编辑过没保存的文件里跳转到正确的行
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-unsaved-text
pr: 652
claimed: 2026-12-18
files: [src/index/store.rs, src/index/service.rs]
---

## 要做什么

索引只在保存文件时更新，文件改过还没保存时，Go to Declaration（Ctrl+B）、Quick Definition（Ctrl+Shift+I）、
Find Usages 等按索引里旧的行号跳。Xvfb 实测：在 `fun get()` 下面加一行 `none(1)`，不保存，Ctrl+B 跳到了 `fun reset()`。
IntelliJ 的 PSI 跟着文档走，没保存的改动也算。

## 进度

- 2026-12-18：
  - `ProjectIndex::sync_text(rel, text)`：文件已在索引里、文本和保存的文件不同时，用编辑器文本重新抽符号和桥接，替换这个文件的条目（`unmap` / `map`），
    条目 mtime 记成 0，下次 `scan` 会重新读保存的文件；`indexes_text` 只拿读锁判断（按文本哈希和条目 mtime 记在 `synced` 里，不进缓存）。
    文本和磁盘上一样时只记一下，不重建。索引里没有的文件不加进去。
  - service.rs 的 `sync_editor_text` 在 `go_to`（Go to Declaration、Quick Definition、Type Declaration、Rename 都经过它）、`hover`、`usages`、
    `implementations` 的后台任务开头调用。`super_targets`、`gutter_marks` 本来就从编辑器文本抽符号，不用改。
  - Quick Documentation 顺带修了两处：目标在当前文件时按编辑器文本取声明（以前读磁盘，行号对不上时显示成 `}`）；
    `locals::resolve` 认出的类成员（`member`）不再当局部变量写成 “local variable”，交给索引显示 property。
  - 单测 `follows_unsaved_editor_text`。Linux Xvfb 实测：Usages.kt 在 `fun get()` 下加一行 `none(1)` 不保存，Ctrl+B 到 `fun none`（以前到 `fun reset`），
    Ctrl+Shift+I 显示 `fun none(unused: Int) {}`，Ctrl+Q 显示 `fun none(unused: Int)`，`count` 上 Ctrl+Q 是 property。
  - 没做：其他文件的未保存改动只在对那个文件查询时才同步（IntelliJ 所有打开的文档都算）；Go to Symbol / Search Everywhere 不同步。
