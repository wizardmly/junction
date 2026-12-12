---
id: ux-brace-matcher-pairs
title: 括号配对照 IntelliJ 的 BraceMatcher：`<>`、Kotlin 的 `${}`、混合括号栈、暗色加粗
features: 编辑器 › 括号配对高亮
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-brace-matcher-pairs
pr: 525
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
- 2026-12-12：做完。
  - `src/index/brace_match.rs`：`Code` 先把代码切成括号记号 `Brace { at, len, kind, open }`（`lex`：`Kind::Paren / Bracket / Curly / Template / Angle`；Kotlin 的 `${` `}` 从 `nav::comments_and_strings` 留下的模板缺口推出来，前一段以 `$` 结尾、中间是名字的 `}` 不算），`match_brace` 照 `MatchBraceContext.doBraceMatch`（非严格模式）配对，`context` 照 `computeHighlightingAndNavigationContext`（光标在记号中间时不看前一个字符），`highlight` 返回 `(范围, 是否配上)` 列表，`do_highlight` 照 `doHighlight` 的 `)(` 边角。`navigation_target` 的兜底照 `tryFindPreviousUnclosedOpeningBraceOffset` 数所有括号记号。
  - `src/ui/file_editor/brace_match.rs`：`BraceLook` 是新 UI 两套方案的 MATCHED / UNMATCHED 样式；底色用 `RangeDecoration`，加粗和红字用 `TextDecoration`（`create_decorations_collection`）。
  - 查源码时发现：IntelliJ 只给配上的括号算上下文，所以单独一个没配对的括号不会标红，原来文档里“没配对的括号不标红”算不上差异。
  - 测试：`angle_brackets_pair_in_java_and_kotlin`、`kotlin_string_templates_pair`、`mixed_braces_share_one_stack`；全部测试 1009 过。Linux Xvfb 实测：`List<Int>>` 第一个 `>` 后高亮 `<` `>` 且加粗，`${name.uppercase()}` 的 `}` 后高亮 `${` 和 `}`。
  - 剩下：行号栏的配对竖线（lineMarkFragment）、屏幕外左括号的范围提示（showScopeHint）、Javadoc / KDoc 里的括号。
