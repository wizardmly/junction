---
id: postfix-enclosing-expressions
title: 后缀模板认整个表达式（`a == b.if` 得到 `if (a == b) {}`，多个可选时弹 Expressions）
features: [Live Templates]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/postfix-enclosing-expressions
pr:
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
