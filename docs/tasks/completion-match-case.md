---
id: completion-match-case
title: 补全按 Match case（首字母）区分大小写
features: 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-match-case
pr:
claimed: 2026-12-27
files: [src/domain/completion.rs, src/settings.rs, src/ui/settings_dialog.rs, src/ui/completion.rs]
---

## 要做什么

IntelliJ / Android Studio 默认 Settings › Editor › General › Code Completion › “Match case：First letter only”（`CodeInsightSettings.COMPLETION_CASE_SENSITIVE = FIRST_LETTER`）：小写打头不匹配大写打头的名字。Junction 不分大小写，例如打完 `true` 还列出 `TrustedCertificateEntry`，回车选中项而不换行。要照 AS 加这个设置（默认开）并让补全匹配遵守它。

## 进度
