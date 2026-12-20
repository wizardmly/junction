---
id: property-getter-to-initializer
title: Kotlin 意图 Convert property getter to initializer
features: [意图（Alt+Enter）]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/property-getter-to-initializer
pr:
claimed: 2026-12-20
files: [src/index/intentions.rs, src/domain/intentions.rs]
---

## 要做什么

上一轮（#696）做了 Convert property initializer to getter，反方向的 Convert property getter to initializer 还没有。照 IntelliJ 的 `ConvertPropertyGetterToInitializerIntention`（plugins/kotlin/code-insight/intentions-k2）和 `ConvertPropertyGetterToInitializerUtil.kt` 做，测试数据在 plugins/kotlin/idea/tests/testData/intentions/convertPropertyGetterToInitializer。

## 进度

### 2026-12-20

- 认领。
