---
id: kotlin-java-private-in-file
title: 补全不列同一个文件里别的类的 private 成员
features: 编辑器 › 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-java-private-in-file
pr:
claimed: 2026-12-24
files:
  - src/infra/index_code_model.rs
  - src/domain/completion.rs
---

## 要做什么

- 一个文件里有几个类时，在类外面写 `Half().`，补全列出了 `Half` 的 `private val x`，选了编译不过。2026-12-19 做的只管别的文件里的 private 成员，同一个文件里照旧都列。
- 照 IntelliJ（`completion/testData/basic/common/visibility`）：Kotlin 的 private 成员只在声明它的类里面列出，伴生对象的算外面那个类的；protected 在不相关的类和顶层函数里也不列，同一个文件也一样。Java 的 private 在同一个顶层类里都能用，另一个顶层类里不列。

## 进度

### 2026-12-24

- 认领。
