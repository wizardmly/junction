---
id: ux-xml-value-completion
title: XML 属性值补全：枚举值、true/false、@资源引用（输 = 后自动弹出）
features: 19. Android 资源、49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-value-completion
pr:
claimed: 2026-12-16
files: src/domain/xml_value_completion.rs, src/domain/mod.rs, src/ui/completion.rs, src/usecase/android_resources.rs
---

## 要做什么

照 Android Studio 在布局 XML 里的属性值补全（`AndroidDomUtil` / `ResourceReferenceConverter` 按 SDK `attrs.xml` 里属性的 format 给候选）：

- `android:orientation="|"`、`android:layout_width="|"` 这类有 enum / flag 的属性，弹出枚举值（`horizontal`、`match_parent`…），flag 在 `|` 后接着补；boolean 属性给 `true` / `false`。
- 值以 `@` 开头时列出项目资源引用（`@string/app_name`、`@color/x`…），按属性的 format 只列对应类型（string → string，color → color，dimension → dimen…；reference 或不认识的属性列全部）；`@android:` 列框架资源。
- 输 `=` 补上引号后、输 `"`、`@`、`/`、`:` 后自动弹出。
- 属性信息读 compileSdk 平台的 `data/res/values/attrs.xml`（只认 `android:` 属性）。

## 进度
