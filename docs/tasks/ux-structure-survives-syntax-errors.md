---
id: ux-structure-survives-syntax-errors
title: 体验：文件里有一处语法错误时，结构视图、导航和索引不再整片丢失
features: "Structure 工具窗口"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-survives-syntax-errors
pr: 451
claimed: 2026-12-09
files:
  - src/index/symbols.rs
---

## 要做什么

在 nowinandroid 的 NiaAppState.kt 里写一行没写完的 `val broken = (1 + )`，结构视图立刻变成 “No structure”：tree-sitter 的错误恢复把那之后的整段代码吞成一个调用表达式，`function_declaration`、`class_declaration` 都没了，从这棵树抽符号得到 0 个。符号还供索引、Go to Symbol、面包屑等用，打字打到一半时它们都跟着空掉。AS 的 PSI 在有错误时仍保留结构。

## 进度

- 2026-12-09：做完。`index::symbols::extract`：树里有错误时调用 `recovered`，它只在有 ERROR 节点跨过 `SWALLOWED_ROWS`（3）行以上（解析器把代码吞了）时动手：`error_rows` 找出长 ERROR 里最早的短 ERROR（不超过两行），`blank_line` 把这些行换成空格（换行符保留，位置不变），`parse_fresh` 重新解析（不进最近解析树的缓存），直到没有长 ERROR 或做满 `RECOVER_ROUNDS`（5）轮；抽出的符号比直接抽的多才用。`index::presentation::member_texts` 也用恢复后的文本和树，结构视图里的签名不丢。索引缓存版本 store 8→9、libraries 9→10。测试 `a_syntax_error_keeps_the_declarations_around_it` 用的是 NiaAppState.kt 加一行坏代码的真实片段（直接解析得 0 个符号）。
  - 耗时：7000 行（compose-samples 拼起来）的文件，只有短 ERROR 时 `extract` 和原来一样（约 38ms）；真需要恢复时每轮多一次完整解析。
  - 剩下：语法高亮、面包屑以外直接用 `symbols::parse` 的功能（如 Go to Declaration 的局部变量查找）仍看到吞掉后的树。
