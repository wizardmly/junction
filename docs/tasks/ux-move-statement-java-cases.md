---
id: ux-move-statement-java-cases
title: Move Statement 对照 IntelliJ 的 Java 用例补漏
features: Move Statement Up / Down
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-move-statement-java-cases
pr:
claimed: 2026-12-13
files: src/index/selection.rs, docs/FEATURES.md
---

## 要做什么

拿 IntelliJ `codeInsight/moveStatementAction` 的 Java 用例（每个用例有 `_afterUp` / `_afterDown`）跑 `selection::move_statement`，挑出不一致的、照 IntelliJ 的 `MoveStatementHandler` / `StatementUpDownMover` / `DeclarationMover` 改。

## 进度
