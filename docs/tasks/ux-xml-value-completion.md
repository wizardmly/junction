---
id: ux-xml-value-completion
title: XML 属性值补全：枚举值、true/false、@资源引用（输 = 后自动弹出）
features: 19. Android 资源、49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-value-completion
pr: #609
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

- 2026-12-16：完成。
  - `src/domain/xml_value_completion.rs`：`parse_attrs`（attrs.xml → 属性名 → `AttrInfo { formats, values, flags }`，第一处写了 format 或值的声明算数）、`reference_kinds`（format → 资源类型，reference / 不认识 → 不限）、`value_site`（光标在开始标签里某个属性的引号值中，同一行）、`own_values`（枚举 / flag / true false）、`references`（`@kind/name`、`@+id/`、`@android:`，style 名按 `R` 的写法匹配）。单测 5 个。
  - `src/usecase/android_resources.rs`：`ResourceTable::resources()`。
  - `src/ui/completion.rs`：`.xml` 文件走 `xml_value_completions`；`framework_attrs` 按平台目录缓存解析结果；style 的 XML 名字从声明处那一行读（`style_xml_name`）；引用先按分数排序截到 300 个再取值。`is_completion_trigger` 在 XML 里多认 `=` `"` `'` `@` `/` `:` `+` `|`。
  - Xvfb 实测用假 SDK（`local.properties` 的 `sdk.dir` 指向只放了 attrs.xml 和 colors.xml 的 `platforms/android-34`），四种补全都对。
  - 没做：属性名 / 标签名补全、`?attr/`、`app:` 属性的格式（库 AAR 和项目自己的 attrs.xml）、按 AS 的排序规则排（现在是前缀匹配分数、短的在前）。
