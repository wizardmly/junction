---
id: ux-complete-statement
title: Complete Current Statement（Ctrl+Shift+Enter / ⇧⌘Enter）
features: [Complete Current Statement]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-statement
pr: 374
claimed: 2026-12-06
files: [src/domain/complete_statement.rs, src/domain/surround.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/workspace/search.rs, src/ui/dialogs/about.rs]
---

## 要做什么

IntelliJ / Android Studio 的 Complete Current Statement（Ctrl+Shift+Enter，macOS ⇧⌘Enter）：补全光标所在的语句（括号、分号、条件、代码块），然后把光标放到接着写的地方。Junction 没有。

## 进度

- 2026-12-06：`src/domain/complete_statement.rs` 的 `complete(style, text, caret, unit) -> Edited`，按光标所在的一行处理（IntelliJ 是按 PSI，这里是文本规则）：`code_end` 去掉行尾 `//` 注释，`} else` / `} catch` 的 `}` 留在前面；`if` / `while` / `for` / `switch` / `when` / `catch`（Java 加 `synchronized`）走 `condition`，`else` / `try` / `finally` / `do` / `init`（Java 的 `static {`）走 `bare_block`，Kotlin 的 `fun` 和 Java 的方法（`java_method`：括号前至少两个词、没有 `=` / `.`，去掉泛型和注解）走 `function`（`abstract` / `native` / `external`、接口里（`in_interface` 往上找第一个缩进更浅、以 `{` 结尾的行）不补函数体），`class` / `interface` / `object` / `enum` / `record` 走 `class`，其余走 `simple`（`close_open` 关括号和字符串，Java `needs_semicolon` 加 `;`，`case` 加 `:`；下一行以 `)` / `.` / 运算符开头或本行以 `(` / `,` 结尾时视为没写完，只开新行）。行末 `{` 用 `brace_closed` 判断块是否已关（往下第一行缩进不深于本行的是同缩进的 `}`）。单元测试照 IntelliJ Kotlin `AbstractSmartEnterTest` 的用例（IfCondition1–6、IfThenOneLine、When、FunBody、ValueArgumentList、ClassBody、EmptyLine 等）和 Java 的分号、方法、接口、case。编辑器里 `editing.rs` 加动作 `CompleteStatement`（`FileEditor > Input` 上下文，比 vendor 输入框的 `secondary-shift-enter` 优先），非 Java / Kotlin 文件等同 Start New Line；Find Action、快捷键表加条目。
- 顺手修了 `surround::indent_unit`：文件头是 `/* … */` 许可证注释时 ` * ` 的一个空格被当成缩进单位，Live Template、Surround With、Override Methods 都会缩进 1 格；现在跳过以 `*` 开头的行。
- nowinandroid 实测：InterestsViewModel.kt 里输入 `if (followed` 按 Ctrl+Shift+Enter 得到 `if (followed) {` 和块，光标在块里；输入 `when` 再按得到 `when {` 块。
- 没做：Kotlin `when` 分支 `1` → `1 -> {}`、跨多行的语句（只看光标所在行）、`do … while` 的条件、Kotlin 父类型补 `()`。
