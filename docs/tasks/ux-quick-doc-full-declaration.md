---
id: ux-quick-doc-full-declaration
title: Quick Documentation 显示完整声明和文档注释
features: [Quick Documentation]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quick-doc-full-declaration
pr: 429
claimed: 2026-12-08
files: [src/index/quick_doc.rs, src/index/service.rs]
---

## 要做什么

没有语言服务器时（没装 kotlin-language-server 等），悬停和 Ctrl+Q 的文档只显示声明所在的那一行：多行签名被截断成 `fun rememberNavigationState(`，注解和 KDoc / Javadoc 都不显示。IntelliJ 的 Quick Documentation 显示完整声明（注解、多行参数、返回类型），下面是文档注释，`@param`、`@return`、`@throws`、`@see` 放在 Params: / Returns: / Throws: / See Also: 下面。

## 进度

- 2026-12-08：新模块 `src/index/quick_doc.rs`：`declaration(source, line)` 从声明名所在行往上带上紧挨着的注解行，往下逐字符扫，括号深度为 0 时遇到 `{`、`;`、单独的 `=` 就停（跳过字符串和 `//` 注释；行尾深度为 0 时，下一行以 `:`、`where`、`throws`、`extends`、`implements`、`,`、`->` 开头才继续，最多 30 行），再去掉公共缩进；`doc_comment(source, line)` 取注解上方的 `/** … */`，转成 Markdown：描述里的 Javadoc 内联标签和 HTML 段落、KDoc 的 `[X]` 变成代码文字，标签按 IntelliJ 的标题分组成列表（`@param x - 说明` 里的短横去掉，跟 IntelliJ 一样）。`IndexService::hover` 的无 LSP 分支用它们代替原来的单行。实测（Xvfb、nowinandroid、没有 kotlin-language-server）：在 NiaAppState.kt 里 Ctrl+Q `rememberNavigationState` 显示 `@Composable`、四行参数、`): NavigationState`、说明和三个参数。
- 没做：命名参数（`topLevelKeys = …`）悬停时解析到同名属性而不是参数，是跳转解析的问题，另开任务再看。
