---
id: usages-open-documents
title: Find Usages 读所有打开且没保存的文件
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/usages-open-documents
pr: 656
claimed: 2026-12-18
files: [src/index/nav.rs, src/index/service.rs, src/bench.rs]
---

## 要做什么

接着 #653 / #655：Find Usages 只按编辑器文本读当前文件，别的打开且改过没保存的文件还是 `git grep` 磁盘上的内容，
行号和行文字是旧的；Quick Documentation 的目标在别的没保存文件里时也读磁盘。IntelliJ 搜的是所有 document。
顺带量一下 #655 每次编辑停下同步索引的耗时。

## 进度

- 2026-12-18：
  - `nav::usages_with` 的 `open` 改成按路径的文本表（`HashMap<String, String>`），表里的文件都不用 `git grep` 的结果、改为逐行在文本里找。
  - service.rs `usages` 把 `CodeIndex::documents`（#655）加上当前编辑器的文本传进去；只认同一符号的过滤（`SameSymbol`）读别的文件时也先读 documents；
    `hover` 的目标在别的文件时用 `read_file`（先读 documents）。
  - 量了 #655 编辑停下时的同步耗时（bench.rs 的 `bench_backend` 加了 “index sync edited text”）：nowinandroid 最大的 606 行文件 1.6 ms，
    perfproj 7270 行的 Big.kt 16 ms，都在后台线程，不用改。
  - Linux Xvfb 实测：Usages.kt 加 `fun loadRepo() = demo.data.Repo(1).load()` 不保存，切到 Ref.kt 在 `load` 上 Alt+F7，列出 Usages.kt 第 5 行（以前没有）。
