---
id: ux-xml-tag-name-completion
title: 布局 XML 标签名补全（框架控件、项目里的 View 类，插入必需属性）
features: 19. Android 资源、49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-tag-name-completion
pr: #612
claimed: 2026-12-16
files: src/domain/xml_value_completion.rs, src/ui/completion.rs, src/ui/file_editor/templates.rs, src/ui/file_editor.rs
---

## 要做什么

照 Android Studio 布局文件里 `<` 后的标签名补全（`AndroidDomExtender` 列 View 类，IntelliJ 的 `XmlTagInsertHandler` 插入必需属性）：

- `res/layout*/` 里 `<` 后输入字母或 Ctrl+Space，列框架控件（`TextView`、`LinearLayout`…）、`include` / `merge` / `fragment` / `requestFocus`，以及项目（和已索引的库源码）里继承这些控件的非抽象类（写全限定名，只输简单名也能匹配）。
- 选中后，如果这个标签还没写完（名字后面只有空白、下一个 `<` 或文件尾），照 `insertIncompleteTag` 补上必需属性：View 是 `android:layout_width=""`、`android:layout_height=""`（照 AS 的布局代码风格每个属性一行），`include` 是 `layout=""`；按模板逐个填值，每个值都自动弹出值补全，Tab / Enter 到下一个，最后停在属性后面。

## 进度

- 2026-12-16：
  - `src/domain/xml_value_completion.rs`：`TagSite` / `tag_site`（`<` 后的名字、标签是否还没写完、`<` 所在行的缩进），`framework_views`（复用 `framework_superclass` 的表，去掉抽象类），`TagTail` / `tag_tail`（必需属性的文本和各个值的位置），`tag_names`。`own_values` 里 `fill_parent` 减 100 分排最后。测试在 `mod tag_tests`。
  - `src/ui/completion.rs`：`tag_name_completions`、`project_views`（从框架控件名沿索引的 `subtypes_of` 广度优先找子类，读文件判断 `abstract` / `sealed`、取包名）；新常量 `TAG_TAIL_COMMAND`，参数是 JSON `{"text","values"}`；XML 的补全触发字符加了 `<`。
  - `src/ui/file_editor/templates.rs`：`insert_tag_tail` 在光标处插入属性，用 live template 的 `Session` 逐个停在值里，`complete` 全为 true，所以每到一个值就 `trigger_completion`。`src/ui/file_editor.rs` 的 `CompletionCommand` 里只加了分发的几行。
  - 坑：假 SDK 里 `layout_height` 没有枚举值时，到第二个值不会弹窗（没东西可列），真 SDK 有。
  - 没做：AAR 里没源码的 View、`<view class=…>`、按内容模型自动补 `/>`（AS 的 DOM 描述符内容类型未知，也不补）。
