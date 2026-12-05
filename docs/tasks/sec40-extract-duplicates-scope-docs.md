---
id: sec40-extract-duplicates-scope-docs
title: 文档：Extract Method 不找其他文件的重复片段（同 IntelliJ）；方法引用断点的调研
features: 第 40 节、第 44 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec40-extract-duplicates-scope-docs
pr: https://github.com/wizardmly/junction/pull/352
claimed: 2026-12-02
files: docs/FEATURES.md
---

## 要做什么

查 IntelliJ 源码，确认两条 ⬜ 行的预期行为，写进 FEATURES.md。

## 进度

- 2026-12-02：
  - Extract Method 的重复片段：Java `DuplicatesMethodExtractor.findDuplicates` 的范围是 `method.containingClass ?: method.containingFile`；Kotlin K2 `extractDuplicatesUtil.kt` 的 `findDuplicates` 在 `getOccurrenceContainer()` 里匹配。都不跨文件，Junction 现在的行为一致，改成 ✅。
  - 接口方法断点和方法引用：IntelliJ 在 lambda 代理类准备好时用 `MethodBytecodeUtil.getLambdaMethod` 读字节码找到实际调用的方法，在它入口下断点。Junction 的 lambda 支持靠源码扫描（`domain::debugger::lambda_entries`），方法引用要做到“只在经接口调用时停”需要识别代理类，没做，记在第 44 节。
