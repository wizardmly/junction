---
id: java-postfix-templates
title: Java 后缀补全（JavaPostfixTemplateProvider）
features: [代码补全]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-postfix-templates
pr:
claimed: 2026-12-21
files: [src/domain/postfix_templates.rs, src/ui/file_editor/postfix.rs, src/ui/completion.rs]
---

## 要做什么

Kotlin 的后缀补全已经有了（`expr.nn` 按 Tab），Java 文件里还没有。照 IntelliJ 的 `JavaPostfixTemplateProvider` 加上 Java 的后缀模板：`if` / `else` / `nn` / `notnull` / `null` / `not` / `par` / `assert` / `synchronized` / `while` / `sout` / `serr` / `souf` / `soutv` / `return` / `throw` / `lambda` / `arg` / `format` / `opt` / `reqnonnull` / `stream` / `cast` / `new` / `inst` / `instanceof` / `for` / `iter` / `fori` / `forr` / `var`，按表达式类型过滤，补全弹窗里同样列出。

## 进度

### 2026-12-21

- 认领。
