---
id: property-initializer-to-getter
title: Kotlin 意图 Convert property initializer to getter
features: [意图（Alt+Enter）]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/property-initializer-to-getter
pr:
claimed: 2026-12-20
files: [src/index/intentions.rs, src/ui/file_editor/fixes.rs, src/domain/intentions.rs, src/ui/settings_dialog.rs]
---

## 要做什么

AS 在 Kotlin 属性上 Alt+Enter 会列出 “Convert property initializer to getter”，Junction 在 nowinandroid 的 ForYouViewModel.kt 属性名上 Alt+Enter 什么都没有。照 IntelliJ 的 `ConvertPropertyInitializerToGetterIntention`（plugins/kotlin/code-insight/intentions-k2）和 `ConvertPropertyInitializerToGetterUtils.kt` 做，测试数据在 plugins/kotlin/idea/tests/testData/intentions/convertPropertyInitializerToGetter。

## 进度

### 2026-12-20

- 认领。
