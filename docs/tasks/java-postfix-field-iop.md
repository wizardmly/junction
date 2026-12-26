---
id: java-postfix-field-iop
title: Java 后缀补全 field / iop 和 try、twr 的剩余行为
features: [Live Templates]
status: open
owner:
branch:
pr:
claimed:
files: [src/domain/postfix_templates.rs, src/ui/file_editor/postfix.rs, src/index/postfix.rs]
---

## 要做什么

java-postfix-more 之后，IntelliJ `JavaPostfixTemplateProvider` 里还剩：

- `field`：`IntroduceFieldPostfixTemplate`，要先有 Introduce Field 重构。
- `iop`：Java 25 的 `IO.println`。
- `try` 用在声明语句末尾（`String s = reader.readLine().try`，`TryStatementPostfixTemplate` 对 `PsiDeclarationStatement` 也适用）；现在只在表达式语句上出现。
- `twr`：关闭时抛受检异常的要带 catch 子句（`TryWithResourcesPostfixTemplate`），开了 Introduce Variable 的 “Declare with var” 时类型写 `var`。

## 进度
