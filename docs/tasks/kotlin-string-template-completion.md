---
id: kotlin-string-template-completion
title: Kotlin 字符串模板 `"$user.name"` 里的补全
features: 编辑器 › 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-string-template-completion
pr: 751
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
- 新增 `src/domain/string_template.rs` 的 `ShortTemplate`（光标前的 `$name.member`、加上花括号后的文本、普通名字要不要花括号）。`complete_code::complete` 把 `"$a.b"` 当成 `"${a.b}"` 去查，再把替换范围挪回来，所以接收者类型、扩展函数、导入都用原来的代码；`Completion::braces` 说明选中时要不要加花括号，`Completions::template` 是哪个模板。
- 类型不知道的值后面不列（`"$name.txt"` 里多半是文字）；关键字只列能开始一个表达式的。
- `ui/completion.rs` 的 `inserted`：选中后写进去的文本和光标位置；声明里没有参数的函数光标放在 `()` 后面。
- `nav::comments_and_strings`：`${…}` 里的字符串和注释也算（之前当代码，Find Usages 和跳转会认错）；Kotlin 反引号里的 `'` 不再当字符开头；Kotlin / Java 没写右引号的 `'a` 到行尾都算字符。
- 前后对比：Kotlin 549 处补全变了 2 处（都是 `"$screenshotName."` 现在有列表），Java 2784 处没有变化；跳转 10143 处变了 1 处（`"${xs.joinToString { "$it.toString()" }}"` 里的文字 `toString` 不再能跳）；耗时和之前一样。
- 坑：`"${|}"` 的光标正好在字符串范围的结尾，`context` 里要当成代码。
- 没做：IntelliJ 的 `[]`（下标）项；语言服务器给出的列表；Dart 的 `"$name"`。
