---
id: expression-type-info
title: View › Type Info（Ctrl+Shift+P，表达式类型）
features: [代码索引与跳转]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/expression-type-info
pr:
claimed: 2026-12-20
files: [src/index/type_info.rs, src/ui/file_editor/type_info.rs, src/ui/file_editor/fixes.rs, src/ui/file_editor.rs, src/ui/keymap.rs]
---

## 要做什么

Ctrl+Shift+P（View › Type Info）在 Junction 里没有实现。照 IntelliJ 的 `ShowExpressionTypeHandler`、`KotlinExpressionTypeProvider` 做：光标处的表达式（多个时先选），显示类型提示。

## 进度

### 2026-12-20

- 认领。
