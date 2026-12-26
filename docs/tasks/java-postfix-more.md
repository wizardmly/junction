---
id: java-postfix-more
title: Java 后缀补全补齐 field / try / switch / iop / 转换模板
features: [Live Templates]
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/java-postfix-more
pr:
claimed: 2026-12-26
files: [src/domain/postfix_templates.rs, src/ui/file_editor/postfix.rs]
---

## 要做什么

java-postfix-templates 做了 Java 后缀模板的大部分，剩下 IntelliJ `JavaPostfixTemplateProvider` 里的：

- `field`：Introduce Field（`IntroduceFieldPostfixTemplate`）。
- `try`：整句包进 try / catch，光标到语句末尾（`TryStatementPostfixTemplate`）；`twr`：try-with-resources。
- `switch`：`switch (expr) {}`（`SwitchStatementPostfixTemplate`，enum / int / String）。
- `iop`、`castvar`，以及 `Arrays.asList` / `List.of` / `new ArrayList` / `new HashSet` / 日期之间的转换模板。

## 进度
