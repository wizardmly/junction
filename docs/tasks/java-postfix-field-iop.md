---
id: java-postfix-field-iop
title: Java 后缀补全 field / iop 和 try、twr 的剩余行为
features: [Live Templates]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-postfix-field-iop
pr: 821
claimed: 2026-12-27
files: [src/domain/postfix_templates.rs, src/ui/file_editor/postfix.rs, src/index/postfix.rs]
---

## 要做什么

java-postfix-more 之后，IntelliJ `JavaPostfixTemplateProvider` 里还剩：

- `field`：`IntroduceFieldPostfixTemplate`，要先有 Introduce Field 重构。
- `iop`：Java 25 的 `IO.println`。
- `try` 用在声明语句末尾（`String s = reader.readLine().try`，`TryStatementPostfixTemplate` 对 `PsiDeclarationStatement` 也适用）；现在只在表达式语句上出现。
- `twr`：关闭时抛受检异常的要带 catch 子句（`TryWithResourcesPostfixTemplate`），开了 Introduce Variable 的 “Declare with var” 时类型写 `var`。

## 进度

- 2026-12-27：`field`（`Action::IntroduceField`）、声明语句末尾的 `try`（`Operand::declaration`）、`twr` 的 `catch` 子句（`index::catches::unhandled_closer_exceptions`）做完，Linux 实测。
  - 顺带修了 Introduce Field / Variable：Java 构造函数体（tree-sitter 的 `constructor_body`）里以前报 “Cannot refactor in this place”；字段名和参数重名时以前会写出 `arg = arg`。
  - 没做 `iop`：要先识别项目的 Java 语言级别（25+），Android 项目用不到；`twr` 的 `var` 写法要先给 Java 的 Introduce Variable 加 “Declare with var”。
  - 其他地方还只认 `block` 不认 `constructor_body` 的（`unwrap.rs`、`selection.rs`、`java_selection.rs` 等）没有逐个核对。
