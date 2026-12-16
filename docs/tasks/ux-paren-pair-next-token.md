---
id: ux-paren-pair-next-token
title: Java / Kotlin 输 ( [ 时照 IntelliJ 看后面的符号决定补不补，注释开头算注释外
features: 49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-paren-pair-next-token
pr: 601
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs, vendor/gpui-component/src/input/syntax_context.rs, src/bench.rs
---

## 要做什么

- 照 IntelliJ 的 `TypedParenImpl.afterLParenTyped` + `JavaBraceMatcher` / `KotlinPairMatcher.isPairedBracesAllowedBeforeType`：Java、Kotlin 里输 `(` `[` 时，光标后面是空白、注释、`;` `,` `)` `]` `}` `{`（Java 另有 `.`，Kotlin 另有 `:`）才补右括号。现在用的是通用的 `;:.,=}])>`，所以 `foo|{`、`foo|// x` 不补，Kotlin 的 `foo|.bar`、`a|= 1` 却补了。
- 光标正好在注释开头（`|// x`、`|/* x */`）时按注释外面处理，同字符串开头。

## 进度

- 2026-12-16：`InputBaseState::kotlin_typed_pair` 加了 `(` `[` 分支（Java、Kotlin），按 IntelliJ 的两个 `isPairedBracesAllowedBeforeType` 看光标后的字符；新增 `typed_bracket_has_match`（`findLeftmostLParen` + 严格的 `matchBrace`，括号的语境按 32 个一批问，前后各 8 KiB）。坑：一开始用 64 KiB，大 Kotlin 文件顶层输 `(` 要问 4000 个括号、12 ms，改成 8 KiB。
- `syntax_context.rs` 的 `context_in`：偏移正好在注释节点开头时跳到父节点（按注释外处理）。`state.rs` 里行注释 Enter 找 `//` 的地方原来问 `//` 本身的语境，改成问 `//` 的第二个字符；测试用的 `CStyleComments` 也照这个改。
- 测试：gpui-base 的 `test_paren_pairs_before_tokens_like_intellij`；app 的 `syntax_context_across_languages` 加了注释开头的 `§C`。
- 没做：其他语言仍用通用的 `auto_close_before`；引号的配对规则没动。
