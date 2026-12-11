---
id: ux-insert-pair-brace
title: Enter 时补 '}'（Smart Keys › Insert pair '}'）
features: docs/FEATURES.md 第 9 节 Smart Keys 页、第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-insert-pair-brace
pr: 501
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, src/settings.rs, src/ui/settings_dialog.rs, src/ui/file_editor.rs, docs/FEATURES.md
---

## 要做什么

照 IntelliJ 的 `EnterAfterUnmatchedBraceHandler`（Kotlin 的 `KotlinEnterAfterUnmatchedBraceHandler`）：光标紧跟在没配对的 `{` 后面按 Enter 时，在下一行补上 `}`，光标留在中间缩进好的空行（这行后面原有的文字移进块里）。Smart Keys 页的 Enter 组加 “Insert pair '}'”，默认开。

## 进度

- 2026-12-11：做完。
  - vendor `InputBaseState::brace_on_enter`：光标紧跟 `{`（Kotlin 时中间可隔空格，同 `KotlinEnterAfterUnmatchedBraceHandler`），`unmatched_braces_before` 照 `getUnmatchedLBracesNumberBefore` 数整个文件的 `{` / `}`（只算代码里的），还有没关上的就在 `enter()` 里替换成 `\n内缩进 + 移进来的文字 + \n缩进 + }`，一步撤销。`}` 的位置照 `getRBraceOffset`：后面紧跟 `)];,%<?` 时放在它们前面，否则 IntelliJ 按 PSI 取从光标开始的最长元素，这里取到行尾（行里开着的括号跨行时取到它关上的那行末尾），移进来的后续行多缩一级。`{{` 补 `}}`（`generateStringToInsert`）。
  - 性能：每次查语法上下文 `TreeSitterSyntaxContext` 都要把缓存的文本和当前文本整篇比较一遍，整个文件的括号逐个查会是 O(括号数 × 文件长度)。给 `SyntaxContextProvider` 加了批量的 `contexts_at`（默认逐个查，tree-sitter 实现只比较一次），`EditorLanguage::contexts_at`、`LayoutMode::syntax_contexts_at` 跟着加。
  - 设置：`DiffSettings::insert_pair_brace`（`diff_insert_pair_brace`，默认开），Smart Keys 页 Enter 组 Smart indent 下面一行；`apply_smart_keys` 调 `set_insert_pair_brace`。
  - 测试：全量 988 个通过，release 构建 11 个警告（没新增）；vendor `test_insert_pair_brace_on_enter`（11 种情况），原来的 `test_enter_smart_indent_after_brace` 关掉这个选项后测原来的意思；Linux Xvfb 实测 Main.kt：`fun extra() {` 删掉自动补的 `}`、后面输 `println(1)`，光标放回 `{` 后按 Enter 变成三行；设置里搜 “Insert pair” 能找到。
  - 发现的问题（另开任务）：编辑器从没设过 tab size，用的是 vendor 默认的 2，所以 Kotlin / Java 文件里 Enter、Tab 都缩进 2 格，而状态栏显示 “4 spaces”、AS 默认 4 格。补 `}` 的内缩进也跟着是 2 格。
