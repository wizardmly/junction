---
id: rename-name-suggestions
title: 在编辑器里改名时弹出候选名字列表
features: [在编辑器里改名]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-name-suggestions
pr:
claimed: 2026-12-20
files: [src/domain/name_suggestions.rs, src/index/name_suggestions.rs, src/ui/file_editor/rename_in_place.rs, src/ui/file_editor/templates.rs, src/ui/completion.rs]
---

## 要做什么

IntelliJ 在编辑器里改名（`VariableInplaceRenamer`）时，名字下方弹出候选名字列表（`MyLookupExpression`，名字来自 `KotlinNameSuggestionProvider`）。Junction 改名时没有这个列表，打字时还会弹出代码补全。

## 进度

### 2026-12-20

- 认领。
