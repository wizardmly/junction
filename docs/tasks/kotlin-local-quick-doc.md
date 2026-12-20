---
id: kotlin-local-quick-doc
title: Quick Documentation 里 Kotlin 局部变量 / 循环变量照 K2 显示类型
features: [代码索引与跳转]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-local-quick-doc
pr:
claimed: 2026-12-20
files: [src/index/type_info.rs, src/index/service.rs, src/ui/file_editor/type_info.rs]
---

## 要做什么

Kotlin 的局部变量、for 循环变量、lambda 参数上按 Ctrl+Q，Junction 显示的是声明所在的源码（`followableTopic in topics`、`val x = …`），没有类型。IntelliJ K2 显示 `local val v: Type` / `local var v: Type` 和 `name: Type`（testData `plugins/kotlin/idea/tests/testData/editor/quickDoc/misc/locals`），类型没写时推断。

## 进度

### 2026-12-20

- 认领。
