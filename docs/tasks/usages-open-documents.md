---
id: usages-open-documents
title: Find Usages 读所有打开且没保存的文件
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/usages-open-documents
pr:
claimed: 2026-12-18
files: [src/index/nav.rs, src/index/service.rs, src/bench.rs]
---

## 要做什么

接着 #653 / #655：Find Usages 只按编辑器文本读当前文件，别的打开且改过没保存的文件还是 `git grep` 磁盘上的内容，
行号和行文字是旧的；Quick Documentation 的目标在别的没保存文件里时也读磁盘。IntelliJ 搜的是所有 document。
顺带量一下 #655 每次编辑停下同步索引的耗时。

## 进度
