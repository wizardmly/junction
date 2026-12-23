---
id: kotlin-java-properties
title: Kotlin 里用属性写法访问 Java 的 getter / setter
features: 编辑器 / 补全、导航（Go to Declaration）、类型推断
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-java-properties
pr:
claimed: 2026-12-23
files: src/index/java_properties.rs, src/index/kotlin_types.rs, src/index/nav.rs, src/infra/index_code_model.rs, src/domain/completion.rs
---

## 要做什么

- `context.resources`、`view.text = "a"`：补全列成属性（`resources (from getResources())`），不再列 `getResources()`，Ctrl+B 到 getter，赋值时到 setter，后面接 `.` 时类型也对。
- `val r = context.getResources()` 之后 `r.` 有补全。
- Java 方法在 Kotlin 文件里按 Kotlin 的写法显示（`startActivity(intent: Intent!)`、`Unit`）。

## 进度

### 2026-12-23

- 认领。
