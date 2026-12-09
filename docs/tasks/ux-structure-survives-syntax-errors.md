---
id: ux-structure-survives-syntax-errors
title: 体验：文件里有一处语法错误时，结构视图、导航和索引不再整片丢失
features: "Structure 工具窗口"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-survives-syntax-errors
pr: 451
claimed: 2026-12-09
files:
  - src/index/symbols.rs
---

## 要做什么

在 nowinandroid 的 NiaAppState.kt 里写一行没写完的 `val broken = (1 + )`，结构视图立刻变成 “No structure”：tree-sitter 的错误恢复把那之后的整段代码吞成一个调用表达式，`function_declaration`、`class_declaration` 都没了，从这棵树抽符号得到 0 个。符号还供索引、Go to Symbol、面包屑等用，打字打到一半时它们都跟着空掉。AS 的 PSI 在有错误时仍保留结构。
