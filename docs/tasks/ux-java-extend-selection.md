---
id: ux-java-extend-selection
title: Java 的 Extend Selection（Ctrl+W）照 IntelliJ 的 PSI 和 Selectioner 逐级扩大
features: 编辑器 › 基本编辑操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-java-extend-selection
pr:
claimed: 2026-12-12
files: src/index/kotlin_selection.rs, src/index/java_selection.rs, src/index/select_word.rs, src/index/mod.rs, src/ui/file_editor/editing.rs, docs/FEATURES.md
---

## 要做什么

接 ux-kotlin-extend-selection：Java 文件的 Ctrl+W 也照 IntelliJ 的 `SelectWordHandler` 和 Java 的 Selectioner（`java-frontback-impl/.../wordSelection`：BasicSelectioner、ReferenceSelectioner、MethodCallSelectioner、StatementGroupSelectioner、CodeBlockOrInitializerSelectioner、MethodOrClassSelectioner、FieldSelectioner、IfStatementSelectioner、ListSelectioner、LiteralSelectioner、DocCommentSelectioner、DocTagSelectioner 等）逐级扩大，用 IntelliJ 的测试数据（`java/java-tests/testData/codeInsight/selectWordAction`，77 组）对照。和 Kotlin 共用的部分（逐级找最小候选、整行、空白、单词、注释里的句子）抽到一起。

## 进度
