---
id: quick-doc-library-location
title: Quick Documentation 对库里的符号写库名，不写缓存路径
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/quick-doc-library-location
pr:
claimed: 2026-12-31
files: [src/index/service.rs]
---

## 要做什么

库里符号的 Quick Documentation 最后一行是缓存里反编译文件的绝对路径，很长，看不出来自哪个库。IntelliJ 在这里写库名（`< jbr-21 >`、`Gradle: …`）。

## 进度
