---
id: ux-xml-attribute-doc
title: XML 属性名上的 Quick Documentation（Ctrl+Q / 悬停显示 attrs.xml 里的说明、格式和取值）
features: 19. Android 资源、M7 Quick Documentation
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-attribute-doc
pr:
claimed: 2026-12-17
files: src/domain/xml_value_completion.rs, src/ui/completion.rs, src/ui/file_editor.rs
---

## 要做什么

照 Android Studio 的 `AndroidXmlDocumentationProvider`：XML 里光标或鼠标在属性名上（`android:layout_width`、`app:barWidth`）时，Ctrl+Q / 悬停显示：

- 属性名；
- SDK（或项目）`attrs.xml` 里紧挨在 `<attr>` 前面的注释（说明文字）；
- 格式（`dimension, enum`）和枚举 / 标志的取值。

## 进度
