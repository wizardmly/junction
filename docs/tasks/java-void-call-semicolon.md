---
id: java-void-call-semicolon
title: Java 的 void 方法补全后自动加分号
features: 编辑器 › 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-void-call-semicolon
pr: 753
claimed: 2026-12-24
files: src/index/java_semicolon.rs, src/ui/completion.rs
---

## 要做什么

- IntelliJ 里 Java 的 void 方法补全后自动加 `;`（`JavaFrontendCompletionUtil.insertTail`）：`refresh();｜`、有参数时 `setTitle(｜);`，后面已经有 `;` 就跳过去；Junction 只插入 `refresh()`。
- 不加的地方：后面是 `.`、作实参的 lambda 的表达式体、`for` 的更新部分、方法引用。

## 进度

### 2026-12-24

- 认领。
- `index::java_semicolon::after_call(text, start, end)`：名字在 `start..end` 的调用后面要不要分号（`Missing` 要加，`Present` 已经有）；按括号和上一条语句之后的文本判断，不看语法树，因为正在写的语句常常解析不了。`ui/completion.rs` 只对返回类型是 `void` 的 Java 方法用它，Evaluate Expression 的输入框里不加。
- 没做：转型后的 lambda（`(Runnable) () -> refresh()`）IntelliJ 不加，这里会加；语言服务器给出的列表。
- 试的时候发现另一个问题（见 [java-unfinished-statements](java-unfinished-statements.md)）：有一条语句没写分号、下一行又只写了一个词时，整个 Java 类解析不出来，补全、结构都没有了。
