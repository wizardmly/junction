---
id: kotlin-it-quick-doc
title: Quick Documentation 里 Kotlin 隐式 it 照 K2 显示类型
features: [代码索引与跳转]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-it-quick-doc
pr:
claimed: 2026-12-20
files: [src/index/type_info.rs, src/index/service.rs]
---

## 要做什么

Kotlin lambda 里的隐式 `it` 上按 Ctrl+Q，Junction 找不到它（没有声明，局部变量解析不到，按名字在索引里也找不到）。IntelliJ K2 显示 `it: Int`（testData `editor/quickDoc/AtImplicitLambdaParameter.kt`、`AtImplicitLambdaParametEnd.kt`）。

## 进度

### 2026-12-20

- 认领。
