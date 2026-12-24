---
id: kotlin-string-template-completion
title: Kotlin 字符串模板 `"$user.name"` 里的补全
features: 编辑器 › 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-string-template-completion
pr:
claimed: 2026-12-24
files: src/domain/string_template.rs, src/usecase/complete_code.rs, src/ui/completion.rs, src/index/nav.rs
---

## 要做什么

- Kotlin 字符串里 `"$user."` 后面现在什么也不列，IntelliJ 把它当 `"${user.}"` 列出成员，选中后自动加花括号：`"${user.name}"`、`"${user.hashCode()}"`（`InsertStringTemplateBracesInsertHandler`）。
- `"$na"` 只该把 `$` 后面的当前缀：变量、属性选中后还是 `"$name"`，函数选中后是 `"${foo()}"`，后面紧跟字母时变量也加花括号（`WrapSingleStringTemplateEntryWithBracesInsertHandler`）。
- 没写右引号的字符 `'a` 里不弹补全。
- 无参函数补全后光标在 `()` 后面，不在括号里。

## 进度

### 2026-12-24

- 认领。
