---
id: ux-kotlin-call-on-next-line
title: 体验：Kotlin `when` 分支以 `(` 开头时不再误报语法错误
features: "语法错误检查"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-call-on-next-line
pr: 454
claimed: 2026-12-09
files:
  - src/index/symbols.rs
---

## 要做什么

```kotlin
return when {
    (this.width <= 300.dp) -> PostLayout.VERTICAL
    (this.width <= 700.dp) -> PostLayout.HORIZONTAL_SMALL
```

Kotlin 从不把下一行的 `(` 接成上一行的调用，但 tree-sitter-kotlin-sg 把 `PostLayout.VERTICAL⏎(this.width <= 700.dp)` 读成调用，第二个分支的 `->` 前面没了条件，报语法错误（compose-samples JetNews `glance/ui/Post.kt:57`）。

## 进度

- 2026-12-09：做完。接在 #453 的重读机制上（`index::symbols::kotlin_reread`，原来叫 `kotlin_declarations_reread`）：`misreadings` 现在返回“范围 + 填充字节”，除了误读成表达式的声明（修饰词填空格），还加了 `glued_when_conditions`：逐行找“缩进后第一个字符是 `(`”的行，`glued_call_at` 确认这个 `(` 是某个 `call_expression` 的参数开头、被调用的部分在上面的行、往上能找到 `when_entry`（遇到 function_body / class_body / lambda_literal / source_file 就停）、括号后面是 `->` 或 `,`，就把 `(` 前面那个缩进空格换成 `;` 重新解析。`;` 在 `when` 分支末尾是合法的分隔符，长度不变，所有偏移和行号都不动。
  - 不在 `when` 里的 `val x = foo⏎(bar)` 不动（换成 `;` 后语法会报错），测试里覆盖了。
  - 测试 `kotlin_when_conditions_in_parentheses_are_not_calls`。扫 compose-samples（363 个 .kt）和 nowinandroid：只命中 JetNews `Post.kt:57`，语法错误检查两个仓库都是 0 处。CACHE_VERSION：store 10→11，libraries 11→12。
