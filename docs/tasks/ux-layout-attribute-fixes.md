---
id: ux-layout-attribute-fixes
title: 布局属性检查的快速修复：Remove attribute、Insert required attribute
features: 19. Android 资源、M7 编辑器问题高亮
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-layout-attribute-fixes
pr:
claimed: 2026-12-17
files: src/domain/layout_inspections.rs, src/ui/file_editor/fixes.rs, src/ui/file_editor/problems.rs
---

## 要做什么

接着 ux-layout-attribute-inspections，给两项布局检查加上 Alt+Enter 的快速修复，照 IntelliJ：

- 未知的 `android:` 属性：`RemoveAttributeIntentionFix`，“Remove attribute android:foo”，删掉整个属性（独占一行时连行一起删），光标停在下一个属性上。
- 缺少 `layout_width` / `layout_height`：`InsertRequiredAttributeFix`，“Insert required attribute android:layout_height”，在最后一个属性后面插入 `android:layout_height=""`（属性各占一行时另起一行、同样缩进），光标放进引号里并弹出取值补全。

## 进度
