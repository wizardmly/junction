---
id: ux-layout-attribute-inspections
title: 布局 XML 的属性检查：未知的 android: 属性、缺少 layout_width / layout_height
features: 19. Android 资源、M7 编辑器问题高亮
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-layout-attribute-inspections
pr:
claimed: 2026-12-17
files: src/domain/layout_inspections.rs, src/domain/mod.rs, src/ui/file_editor/problems.rs, src/ui/completion.rs
---

## 要做什么

照 Android Studio 在布局文件里的即时检查：

- `AndroidUnknownAttribute`：SDK `attrs.xml` 里没有的 `android:` 属性画黄色波浪线，提示 “Unknown attribute android:foo”。
- IntelliJ 的 `RequiredAttributesInspection`（AS 把 `layout_width` / `layout_height` 标成必需）：View 标签缺这两个属性时在标签名上画红色波浪线，提示 “Element TextView doesn't have required attribute android:layout_height”。有 `style`、在 `TableRow` / `TableLayout` 里的子 View 不报（尺寸可以来自样式或由表格决定，和 lint 的 RequiredSize 一样）。

## 进度
