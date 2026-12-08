---
id: ux-quick-doc-full-declaration
title: Quick Documentation 显示完整声明和文档注释
features: [Quick Documentation]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quick-doc-full-declaration
pr:
claimed: 2026-12-08
files: [src/index/quick_doc.rs, src/index/service.rs]
---

## 要做什么

没有语言服务器时（没装 kotlin-language-server 等），悬停和 Ctrl+Q 的文档只显示声明所在的那一行：多行签名被截断成 `fun rememberNavigationState(`，注解和 KDoc / Javadoc 都不显示。IntelliJ 的 Quick Documentation 显示完整声明（注解、多行参数、返回类型），下面是文档注释，`@param`、`@return`、`@throws`、`@see` 放在 Params: / Returns: / Throws: / See Also: 下面。

## 进度
