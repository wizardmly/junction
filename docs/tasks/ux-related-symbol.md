---
id: ux-related-symbol
title: Related Symbol：Activity / Fragment 和布局互跳
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-related-symbol
pr: 783
claimed: 2026-12-26
files: src/index/related.rs, src/index/{service,hierarchy}.rs, src/ui/file_editor{.rs,/implementations.rs}
---

## 要做什么

Android Studio 的 Go to Related Symbol（Ctrl+Alt+Home）和类名 / 根标签行的 “Related XML file” 图标，Junction 没有。

## 进度

- 2026-12-26：做完。逻辑在 `index/related.rs`；gutter 复用实现标记那一列（`MarkKind::Related`）。没做：Dagger 相关项；资源引用按文本找（`R.layout.x`、`XxxBinding`），import 改名的 `R` 认不出。
