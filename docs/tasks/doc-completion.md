---
id: doc-completion
title: KDoc / Javadoc 里的代码补全：标签、参数名、[链接] 和 {@link}
features: 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/doc-completion
pr:
claimed: 2026-12-26
files: src/index/doc_completion.rs、src/usecase/complete_code.rs、src/ui/completion.rs、src/domain/completion.rs
---

## 要做什么

文档注释里打 `@pa`、`@param `、`[Main`、`{@link Ma`，按 Ctrl+Space 也什么都不出。照 IntelliJ 的 `JavadocModCompletionItemProvider` 和 Kotlin 插件的 `KDocTagCompletionProvider`、`K2KDocParameterNameContributor`、`K2KDocCallableCompletionContributor` 补上：标签名、参数名、引用的类和成员。

## 进度

### 2026-12-26

- 认领。
