---
id: ux-xml-tag-name-completion
title: 布局 XML 标签名补全（框架控件、项目里的 View 类，插入必需属性）
features: 19. Android 资源、49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-tag-name-completion
pr:
claimed: 2026-12-16
files: src/domain/xml_value_completion.rs, src/ui/completion.rs, src/ui/file_editor/templates.rs, src/ui/file_editor.rs
---

## 要做什么

照 Android Studio 布局文件里 `<` 后的标签名补全（`AndroidDomExtender` 列 View 类，IntelliJ 的 `XmlTagInsertHandler` 插入必需属性）：

- `res/layout*/` 里 `<` 后输入字母或 Ctrl+Space，列框架控件（`TextView`、`LinearLayout`…）、`include` / `merge` / `fragment` / `requestFocus`，以及项目（和已索引的库源码）里继承这些控件的非抽象类（写全限定名，只输简单名也能匹配）。
- 选中后，如果这个标签还没写完（名字后面只有空白、下一个 `<` 或文件尾），照 `insertIncompleteTag` 补上必需属性：View 是 `android:layout_width=""`、`android:layout_height=""`（照 AS 的布局代码风格每个属性一行），`include` 是 `layout=""`；按模板逐个填值，每个值都自动弹出值补全，Tab / Enter 到下一个，最后停在属性后面。

## 进度
