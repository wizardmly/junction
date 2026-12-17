---
id: ux-xml-attribute-doc
title: XML 属性名上的 Quick Documentation（Ctrl+Q / 悬停显示 attrs.xml 里的说明、格式和取值）
features: 19. Android 资源、M7 Quick Documentation
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-attribute-doc
pr: #615
claimed: 2026-12-17
files: src/domain/xml_value_completion.rs, src/ui/completion.rs, src/ui/file_editor.rs
---

## 要做什么

照 Android Studio 的 `AndroidXmlDocumentationProvider`：XML 里光标或鼠标在属性名上（`android:layout_width`、`app:barWidth`）时，Ctrl+Q / 悬停显示：

- 属性名；
- SDK（或项目）`attrs.xml` 里紧挨在 `<attr>` 前面的注释（说明文字）；
- 格式（`dimension, enum`）和枚举 / 标志的取值。

## 进度

- 2026-12-17：
  - `src/domain/xml_value_completion.rs`：`AttrInfo` 加 `doc`；`parse_attrs` 用 `comment_before` 取 `<attr>` 前的注释，定义处的注释优先、否则用第一个提到它的地方的；新 `attribute_name_at`（复用 `name_site` 判断在开始标签里、后面跟 `=`）和 `attribute_doc`（Markdown）。测试 `documents_an_attribute`。
  - `src/ui/completion.rs`：`xml_attribute_doc`，`android:` 从 `framework_attrs` 缓存取，res-auto 前缀从 `project_attr_formats` 取。
  - `src/ui/file_editor.rs`：`IndexProvider::hover` 对 `.xml` 先问 `xml_attribute_doc`，Ctrl+Q 走同一个 hover，所以两边都有。
