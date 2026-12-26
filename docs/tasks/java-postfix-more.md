---
id: java-postfix-more
title: Java 后缀补全补齐 field / try / switch / iop / 转换模板
features: [Live Templates]
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/java-postfix-more
pr: 807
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

- 2026-12-26：做了 `try`、`twr`、`switch`、`castvar`、`toList`、`toSet`、`toLocalDate`、`toSqlDate`。
  - `domain::postfix_templates::Ty` 加了 `ReferenceArray` / `Collection` / `LocalDate` / `UtilDate` / `Switchable` / `Closeable`；`Code::closes` 回答某个类型是不是 `AutoCloseable`（`index::postfix::closes`，索引里没有的类返回 None）。
  - `try` 在 `ui/file_editor/postfix.rs` 里单独处理：补 `;` 后按整行走 Surround With 的语句版（移出后面还要用的声明、按抛出的异常写 catch），不是表达式版。
  - 剩下的见 java-postfix-field-iop。
