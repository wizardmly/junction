---
id: java-grammar-gaps
title: "Java 里语法树断开的写法：参数的 `E @NotNull ... types`、带限定名的 record 模式"
features: "编辑器：语法；代码导航；补全"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-grammar-gaps
pr:
claimed: 2026-12-25
files: src/index/symbols.rs、src/index/locals.rs
---

## 要做什么

tree-sitter 的 Java 语法不认识几种合法的写法，语法树在那里断开：

- `String @NotNull ... names`（注解在 `...` 前）：1248 个 IntelliJ 源文件里 41 个有，这个参数不算声明；`PsiTreeUtil.java` 从那里起 81 个方法都不在类里。
- `case A.B(Type x)`、`o instanceof A.B(Type x)`：里面的变量不算声明。

解析前把语法不认识的部分换成空格（位置不变），和 Kotlin 的 `blank_type_annotations` 一样。
用我们自己的 `java_syntax`（和 IntelliJ 一致）说没错、tree-sitter 却有 ERROR 的文件来找漏掉的写法。

## 进度

### 2026-12-25

- 认领。
