---
id: ux-xml-folding-like-intellij
title: XML 的折叠区和占位照 IntelliJ：元素折成 `<tag...>`，注释折成 `<!--...-->`
features: 代码折叠
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-folding-like-intellij
pr: 483
claimed: 2026-12-10
files: vendor/gpui-component/src/highlighter/fold_rules.rs, vendor/gpui-component/src/highlighter/input_adapter.rs, vendor/gpui-base/src/input/editor/display_map/fold_placeholder.rs
---

## 要做什么

XML 文件还在用“每个跨三行的语法节点都能折”：tree-sitter-xml 的 prolog（版权注释那一整段）、元素里的 `content`、跨行的空白 `CharData` 都是折叠区；元素折起来没有占位，露出 `<application` 和 `</application>` 两行。

照 IntelliJ 的 `XmlCodeFoldingBuilder`（`doAddForChildren` / `getRangeToFold` / `getLanguagePlaceholderText`）：

- 只折元素和注释（prolog 里的注释也折）。
- 元素从标签名后折，首行有属性时从首行最后一个属性后折，折到元素最后的 `>` 前，占位 `...`：`<application...>`、`<manifest xmlns:android="…"...>`；自闭合标签的 `/` 也折进去，`<activity...>`。
- 注释从 `<!--` 后折到 `-->` 前：`<!--...-->`。
- 跨两行就能折（IntelliJ 只要求首尾不在同一行）。
- 默认都不折（`isCollapseXmlTags` 默认关，注释不在默认折叠里）。

## 进度

- 2026-12-10：
  - `fold_rules.rs` 加 `"xml"`：`element` 和 `Comment` 整个节点折；新函数 `min_extra_rows(language)`，XML 是 1（两行能折），其他语言还是 2。`input_adapter.rs` 的 `extract_fold_ranges_in_range` 用它代替写死的 2。
  - `fold_placeholder.rs` 加 `PlaceholderKind::Xml`（标签 `...`）和 `xml()`：首行以 `<` 开头时按 XML 算。注释找首行最后一个没闭合的 `<!--`（所以 `<?xml …?><!--` 也行）到末行的 `-->`；元素取标签名，`attributes_len` 跳过首行完整的 `name="value"` 属性，末行找 `</name` 后的 `>`，没有就找引号外的 `/>` 的 `>`。都找不到时不给占位（照旧露出首尾两行）。`<?`、`</` 开头的行不算元素。
  - 单测 `xml_folds_after_the_name_or_the_first_lines_attributes`（vendor 的测试离线跑不了，在草稿 crate 里跑过）；用草稿 crate 扫 nowinandroid + compose-samples 的 321 个 XML：每个折叠都有占位；Kotlin / Java 的结果不变（仍是 tree-sitter 解析出错处的 7 个没占位）。
  - Linux 实测（Xvfb，nowinandroid 的 app/src/main/AndroidManifest.xml）：Collapse All 后只剩 `<!--...-->` 和 `<manifest xmlns:android="http://schemas.android.com/apk/res/android"...>`；展开后 `<application...>`、两行的注释 `<!--...-->`；再展开 `<activity...>`、`<property...>`。
  - 没做：IntelliJ 还折实体引用（`&amp;` 之类）和 HTML 的 style / src 属性；Kotlin / Java 两行的块也照 IntelliJ 能折（现在仍要三行），留给以后。
