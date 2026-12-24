---
id: syntax-error-places
title: "语法错误的波浪线画在代码没写完的地方"
features: Problems
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/syntax-error-places
pr:
claimed: 2026-12-24
files: [src/infra/tree_sitter_syntax.rs, src/index/broken_bodies.rs]
---

## 要做什么

Java / Kotlin 打字打到一半时，红色波浪线常画在别的地方：方法写到一半，标在整个类的第一行（`Unexpected tokens: class Foo : …`）；`val x =` 标在下一个声明的 `=` 上；一处没写完还会多标出好几处。IntelliJ 只在没写完的那个地方标一处，提示写缺什么（`';' expected`、`Expression expected`）。

- 位置：解析器第一次读不下去的地方（上一个 token 的结尾），按函数体、声明分开算，互不影响。
- 提示文字照 IntelliJ。
- 用 IntelliJ 自己的解析测试数据（`java-tests/testData/psi/parser-*`）和真实代码里插入没写完的语句核对。

## 进度

### 2026-12-24

- 认领。
