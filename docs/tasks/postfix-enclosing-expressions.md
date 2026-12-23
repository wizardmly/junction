---
id: postfix-enclosing-expressions
title: 后缀模板认整个表达式（`a == b.if` 得到 `if (a == b) {}`，多个可选时弹 Expressions）
features: [Live Templates]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/postfix-enclosing-expressions
pr: 726
claimed: 2026-12-23
files: [src/domain/postfix_templates.rs, src/index/postfix.rs, src/index/kotlin_types.rs, src/index/types.rs, src/ui/file_editor/postfix.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

- 现在后缀模板只取点号前最里面的一段：`a == b.if` 看的是 `b`，不是整条语句，所以不展开；`!ok.val`、`a + b.par` 也只包 `b`。
- IntelliJ（`allExpressions` / `collectExpressions`、Java 的 `selectorTopmost` / `selectorAllExpressionsWithCurrentOffset`）把所有在点号处结束的表达式都拿来按模板的条件筛：剩一个直接展开，剩几个弹 “Expressions” 选。
- 取反照 `KotlinPostfixTemplatePsiInfo.getNegatedExpression` 和 Java 的 `BoolUtils.getNegatedExpressionText`：`a == b.not` → `a != b`，`!ok.not` → `ok`，`else` / `unless` 同样。
- `if (a) b.sout`、`when` 分支里的表达式也算语句。

## 进度

### 2026-12-23

- 认领。
- 收集：`src/index/postfix.rs` 的 `operands` 在去掉 `.键名` 的代码的语法树里，从最里面的表达式往上走，收集所有同一位置结束的运算符表达式，并说明各自是不是语句（`Operand`）；语法树说不清时仍按前面的文字判断。`src/domain/postfix_templates.rs` 的 `applied` 对每个模板筛出适用的表达式（`Applied`）：有类型确实符合的就只留这些，类型都推不出时键名打全仍展开。
- 取反：`Negation`（Kotlin 照 `negateExpression`，Java 照 `getNegatedExpressionText`）。
- UI：`expand_postfix` 剩几个时先删 `.键名`，再用 `choose_postfix_expression` 弹出和 Introduce Variable 一样的 Expressions，选中后 `expand_postfix_on`。
- 类型：Kotlin / Java 的加减乘除按数值提升（`kotlin_types::arithmetic`、`types::resolve`）；Java 常用 JDK 方法的返回类型（`types::jdk_method`）。
- 和 IntelliJ 不同（有意）：Kotlin 的 `all` / `none` 不互换；Java 的赋值、Kotlin 的 `throw e` 不当作候选。
- 耗时：nowinandroid 27245 个点号处各问一次共 14.0 秒，平均约 0.5 毫秒，最慢 39 毫秒（后台线程）。
- 剩下：`if` / `when` / `try` 表达式的类型推不出，所以 `if (a) x else y.not` 只取 `y`；`x++.par`（点号前是 `++`）不展开。
