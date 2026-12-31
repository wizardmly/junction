---
id: quick-doc-library-location
title: Quick Documentation 对库里的符号写库名，不写缓存路径
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/quick-doc-library-location
pr: 916
claimed: 2026-12-31
files: [src/index/service.rs]
---

## 要做什么

库里符号的 Quick Documentation 最后一行是缓存里反编译文件的绝对路径，很长，看不出来自哪个库。IntelliJ 在这里写库名（`< jbr-21 >`、`Gradle: …`）。

## 进度

### 2026-12-31

- `index::service::place`：库里的文件按 `ExternalIndex::library_of` 写库名，生成源码和项目文件仍写路径；声明、局部变量、类型参数、隐式 `it` 的文档都走它。
- Linux Xvfb 实测 JDK 字段的文档。Android / 框架资源的文档仍写路径，没改。

