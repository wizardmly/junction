---
id: kotlin-postfix-completion
title: Kotlin 后缀补全（Postfix Completion）
features: [Live Templates]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-postfix-completion
pr: 702
claimed: 2026-12-20
files: [src/domain/postfix_templates.rs, src/ui/file_editor/postfix.rs, src/ui/completion.rs, src/ui/file_editor/templates.rs]
---

## 要做什么

Junction 没有 IntelliJ 的后缀补全（Settings › Editor › General › Postfix Completion）：`user.nn` 按 Tab 变成 `if (user != null) {}`，`.val` / `.if` / `.for` / `.not` / `.return` 等在 Android Studio 里很常用。先做 Kotlin（`KotlinPostfixTemplateProvider`），Java 另开任务。

## 进度

### 2026-12-20

- 认领。
- 做完 Kotlin 的大部分模板。`domain::postfix_templates`：`KOTLIN` 列出键名、示例、动作（`Action::Template(live template 文本，表达式是 $SELECTION$)` 或 `Action::Introduce(var)`）、是否只在语句位置、是否要求 Boolean；`expression_start(text, end)` 往回找 `.` 前的表达式（名字 / 调用 / 下标 / lambda / 泛型调用用 `.` `?.` `!!` 连起来，可以跨行，字符串字面量）；`at(text, cursor)` 判断光标前是不是 `expr.键名` 且适用；`template(p, expr)` 生成 `live_templates::Template`（`NAME` 按 `item_name` 取单数，`INDEX`、`CALL` 是停留变量）。
- 编辑器：`ui::file_editor::postfix::expand_postfix` 用 `expand_around` 和 `insert_template` 展开（和 Live Templates 同一套停留、缩进），`.val` / `.var` 删掉 `.val` 后调 `introduce_for`，`.var` 再 `declare_var_in_place`。Tab 走 `expand_template`（先试后缀模板），补全弹窗里的项用 `POSTFIX_COMMAND` 命令触发。补全项在 `ui::completion::postfix_item`，只在输入的词等于键名时出现，放在最前。
- 单元测试 4 个（表达式边界、适用位置、循环变量名、键名匹配）。Linux Xvfb 实测见 FEATURES.md 第 29 节。
- 剩下的：`when` / `try` / `itor` / `for destructuring` / 数字循环；按表达式类型过滤；多个候选表达式的选择弹窗；Java 的后缀模板（`JavaPostfixTemplateProvider`：`.var`、`.if`、`.nn`、`.for`、`.fori`、`.sout`、`.return`、`.cast` 等）；Postfix Completion 设置页（开关、每个模板的启用）。
