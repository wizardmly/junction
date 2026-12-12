---
id: ux-brace-matcher-pairs
title: 括号配对照 IntelliJ 的 BraceMatcher：`<>`、Kotlin 的 `${}`、混合括号栈、暗色加粗
features: 编辑器 › 括号配对高亮
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-brace-matcher-pairs
pr:
claimed: 2026-12-12
files: src/index/brace_match.rs, src/ui/file_editor/brace_match.rs, docs/FEATURES.md
---

## 要做什么

接 ux-brace-matching。照 IntelliJ 的 `JavaBraceMatcher` / `KotlinPairMatcher` 和 `BraceMatchingUtil.MatchBraceContext.doBraceMatch`：

- Java、Kotlin 的 `<` `>` 也是一对括号（`<=` `>=` `->` `<<` 不算），Kotlin 字符串模板的 `${` 和 `}` 是一对。
- 配对时所有括号进同一个栈，照 doBraceMatch 跳过对不上的反向括号、在栈里有对应括号时一路弹到它。
- `doHighlight` 的边角：光标在 `)` 和 `(` 之间而 `)` 没配对时，`)` 标成 UNMATCHED_BRACE_ATTRIBUTES。
- 新 UI 暗色方案的 MATCHED_BRACE_ATTRIBUTES 是粗体（FONT_TYPE 1），亮色不加粗；UNMATCHED 暗色是红字 #F75464，亮色是 #FFDCDC 底色。

## 进度
