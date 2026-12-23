---
id: kotlin-download-sources-multiplatform
title: Download Sources 后找对多平台 Kotlin 库的源文件
features: [反编译存根]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-download-sources-multiplatform
pr:
claimed: 2026-12-23
files: [src/index/sources.rs, src/index/symbols.rs, src/ui/file_editor.rs]
---

## 要做什么

- 在反编译存根上点 Download Sources，下载后按同一路径找源文件。标准库、协程、Compose 这些多平台库的源码在 `commonMain/`、`jvmMain/` 下，门面类 `DurationKt` 的源文件叫 `Duration.kt`，`*.kotlin_builtins` 没有对应的源文件：都要等两分钟，然后提示 “this class isn't in them”。
- 改成在解压出来的源码里按包名和声明找；`expect` / `actual` 两份时打开 `actual`；重载按接收者和参数类型对应，不只看顺序。

## 进度

### 2026-12-23

- 认领。
