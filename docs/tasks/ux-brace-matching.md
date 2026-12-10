---
id: ux-brace-matching
title: 括号配对高亮和 Move Caret to Matching Brace（Ctrl+Shift+M）
features: 括号配对高亮
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-brace-matching
pr: 476
claimed: 2026-12-10
files: src/index/brace_match.rs（新）, src/ui/file_editor/brace_match.rs（新）, src/ui/file_editor.rs（注册几行）, src/ui/workspace/menu.rs、search.rs、keymap.rs、dialogs/about.rs（注册几行）
---

## 要做什么

Junction 的编辑器没有 AS 的括号配对高亮。照 IntelliJ 的 BraceHighlightingHandler / BraceMatchingUtil：

- 光标挨着 `(` `)` `[` `]` `{` `}` 时，这个括号和配对的括号加背景（新 UI 暗色 #43454A、亮色 #93D9D9，即 MATCHED_BRACE_ATTRIBUTES）。挑哪个括号照 computeHighlightingAndNavigationContext 的顺序：光标前是右括号、光标后是左括号、光标前是左括号、光标后是右括号。光标和括号之间只隔空格 / Tab 时也高亮（updateBraces 的向前 / 向后跳过空白）。注释和字符串里的括号不算。
- Move Caret to Matching Brace（Ctrl+Shift+M，macOS ⌃M，IntelliJ 的 MatchBraceAction）：在括号上就跳到配对的括号（左括号跳到右括号后面，右括号跳到左括号前面），否则跳到包住光标的最近的左括号。放进 Navigate › Navigate in File、keymap、Find Action。

## 进度

- 2026-12-10：做完。`src/index/brace_match.rs`：`Code::new(text, lang)` 用 `nav::comments_and_strings` 标出非代码；`pair_of`（同种括号按深度配对）、`context`（computeHighlightingAndNavigationContext 的四种情况和顺序，返回当前括号和跳转位置）、`highlight`（加上 updateBraces 跳过空白的两步）、`navigation_target`（MatchBraceAction，找不到配对时往回找没闭合的左括号，从光标处的字符开始数）。`src/ui/file_editor/brace_match.rs`：`follow_braces` 挂在编辑器的 observe 上，按（文本长度、光标）去重，后台算完用一个 `RangeDecorationCollection` 画背景；动作 `MatchBrace`（Ctrl+Shift+M / ⌃M）。菜单 Navigate › Navigate in File、keymap、Find Action、Keyboard Shortcuts 列表都加了。
- 测试：`picks_the_brace_next_to_the_caret_in_intellij_order`、`nests_and_skips_comments_and_strings`、`looks_past_blanks`、`move_caret_to_matching_brace`。Linux（Xvfb）实测：OfflineFirstNewsRepository.kt 光标在 56 行 `(` 后面和 58 行 `)` 前面时两个括号都有背景；在 54 行 `{` 后按 Ctrl+Shift+M 跳到 146 行类的 `}` 后面。
- 顺手量了一下：编辑器每次 notify（光标闪烁也算）时 `caret_usages` 等用 `state.value()` 复制整份文本，400KB 的文件一次约 25µs，不值得改。
- 没做：括号加粗（RangeDecoration 只能画背景 / 边框）、没配对的括号标红（UNMATCHED_BRACE_ATTRIBUTES）、Java 泛型 `<>`、XML 标签配对、Highlight current scope。
