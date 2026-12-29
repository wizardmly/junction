---
id: completion-reads-buffer
title: 改过文件后仍给同文件函数的具名实参补全
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-reads-buffer
pr:
claimed: 2026-12-29
files: [src/ui/completion.rs]
---

## 要做什么

具名实参补全按索引里的位置去读磁盘上的文件；当前文件有没保存的改动时两边对不上，同文件函数的 `name =` 建议整个没有了。

## 进度
