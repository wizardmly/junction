---
id: ux-kotlin-extend-selection
title: Kotlin 的 Extend Selection（Ctrl+W）照 IntelliJ 的 PSI 和 Selectioner 逐级扩大
features: 编辑器 › 基本编辑操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-extend-selection
pr:
claimed: 2026-12-11
files: src/index/kotlin_selection.rs, src/index/mod.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, docs/FEATURES.md
---

## 要做什么

Xvfb 实测：Kotlin 里光标在 `api.fetch(id)` 的 `fetch` 上按 Ctrl+W，依次选出 `fetch` → `.fetch` → `api.fetch` → `api.fetch(id)`，IntelliJ 是 `fetch` → `fetch(id)` → `api.fetch(id)`。原来的做法按 tree-sitter 的节点逐级扩大，而 tree-sitter-kotlin 的树和 Kotlin 的 PSI 形状不一样（`navigation_suffix`、`call_suffix`、lambda 的 `statements`、注释不归声明等），整行、语句组、注释正文这些 IntelliJ 的步骤也都没有。

照 IntelliJ 的 `SelectWordHandler` / `SelectWordUtil` 和 Kotlin 插件 `idea/editor/wordSelection` 下的各个 Selectioner 重写 Kotlin 的 Extend Selection，用 IntelliJ 的测试数据（`plugins/kotlin/idea/tests/testData/wordSelection`，57 组）对照。

## 进度
