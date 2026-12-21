---
id: java-postfix-templates
title: Java 后缀补全（JavaPostfixTemplateProvider）
features: [Live Templates]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-postfix-templates
pr: 720
claimed: 2026-12-21
files: [src/domain/postfix_templates.rs, src/ui/file_editor/postfix.rs, src/ui/completion.rs]
---

## 要做什么

Kotlin 的后缀补全已经有了（`expr.nn` 按 Tab），Java 文件里还没有。照 IntelliJ 的 `JavaPostfixTemplateProvider` 加上 Java 的后缀模板：`if` / `else` / `nn` / `notnull` / `null` / `not` / `par` / `assert` / `synchronized` / `while` / `sout` / `serr` / `souf` / `soutv` / `return` / `throw` / `lambda` / `arg` / `format` / `opt` / `reqnonnull` / `stream` / `cast` / `new` / `inst` / `instanceof` / `for` / `iter` / `fori` / `forr` / `var`，按表达式类型过滤，补全弹窗里同样列出。

## 进度

### 2026-12-21

- 认领。
- `domain::postfix_templates`：`JAVA` 表（`Ty` 加 `NotPrimitive` / `Iterable` / `Indexed` / `Throwable` / `Str` / `Array` / `Constructor`），`at_java`（`site` 和 Kotlin 共用，`java_start` 把 `new` 算进表达式，`java_fits` 按类型过滤），`template_java`（`fori` / `forr` 的上限和类型、`soutv` 的副本、`opt` 的类和方法，返回要 import 的类），`java_text`（去掉 `.键名`、语句补 `;` 再推断类型）。
- `ui/file_editor/postfix.rs`：`expand_java_postfix`；`var` 去掉 `.var` 补 `;` 后走 Introduce Variable；`cast` 走 Surround With。`ui/completion.rs`：Java 也列出后缀模板。
- 类型推断：`index::introduce::is_expression` 认单独成句的标识符和增强 for 的被迭代者；`index::types` 认数组的 `length`。
- 单测 4 个；Linux Xvfb 实测见 FEATURES.md。
- 剩下的拆到 java-postfix-more：`field`（Introduce Field）、`try`（整句 try / catch）、`switch`、`iop`、`toList` 等转换。
