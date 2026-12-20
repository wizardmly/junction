---
id: kotlin-postfix-completion
title: Kotlin 后缀补全（Postfix Completion）
features: [Live Templates]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-postfix-completion
pr:
claimed: 2026-12-20
files: [src/domain/postfix_templates.rs, src/ui/file_editor/postfix.rs, src/ui/completion.rs, src/ui/file_editor/templates.rs]
---

## 要做什么

Junction 没有 IntelliJ 的后缀补全（Settings › Editor › General › Postfix Completion）：`user.nn` 按 Tab 变成 `if (user != null) {}`，`.val` / `.if` / `.for` / `.not` / `.return` 等在 Android Studio 里很常用。先做 Kotlin（`KotlinPostfixTemplateProvider`），Java 另开任务。

## 进度

### 2026-12-20

- 认领。
