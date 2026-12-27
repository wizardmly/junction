---
id: completion-match-case
title: 补全按 Match case（首字母）区分大小写
features: 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-match-case
pr: 814
claimed: 2026-12-27
files: [src/domain/completion.rs, src/settings.rs, src/ui/settings_dialog.rs, src/ui/completion.rs]
---

## 要做什么

IntelliJ / Android Studio 默认 Settings › Editor › General › Code Completion › “Match case：First letter only”（`CodeInsightSettings.COMPLETION_CASE_SENSITIVE = FIRST_LETTER`）：小写打头不匹配大写打头的名字。Junction 不分大小写，例如打完 `true` 还列出 `TrustedCertificateEntry`，回车选中项而不换行。要照 AS 加这个设置（默认开）并让补全匹配遵守它。

## 进度

- 2026-12-27：做完。`domain::completion::MatchCase` 和 `set_match_case`（启动和 `Settings::update` 时设），`match_score`
  按它匹配；设置页 `Page::CodeCompletion`。受影响的旧单测改成新行为（小写前缀不再列大写打头的名字）。
  没做：IntelliJ 对 HTML 等不区分大小写的语言另按不区分处理。

