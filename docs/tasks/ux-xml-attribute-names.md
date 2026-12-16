---
id: ux-xml-attribute-names
title: 布局 XML 属性名补全（按标签的 View 类和父布局的 LayoutParams 列 android: 属性）
features: 19. Android 资源、49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-attribute-names
pr: #610
claimed: 2026-12-16
files: src/domain/xml_value_completion.rs, src/ui/completion.rs
---

## 要做什么

照 Android Studio 布局文件里的属性名补全（`AndroidDomExtender` 按标签的 View 类及其父类的 styleable、父布局的 `*_Layout` styleable 给属性）：

- `res/layout*/` 里开始标签内、空白后输入字母时弹出 `android:` 属性（`text` 或 `android:te` 都能匹配），已写过的属性不再列。
- 标签的属性来自 SDK `attrs.xml` 里与类同名的 `declare-styleable`，沿框架控件的父类往上（`Button` → `TextView` → `View`）；layout_ 属性来自父标签的 `*_Layout` 和 `ViewGroup_MarginLayout`、`ViewGroup_Layout`。
- 选中后插入 `android:text="|"`，光标在引号里。

## 进度

- 2026-12-16：完成。
  - `src/domain/xml_value_completion.rs`：`parse_styleables`（declare-styleable → 属性名）、`framework_superclass` / `class_chain`（框架控件父类表，不认识的类当 `View`）、`name_site`（光标在开始标签里空白后的属性名上：标签、父元素、已有属性、后面有没有 `=`）、`attribute_names`（类链的 styleable + 父元素类链的 `*_Layout` + MarginLayout / Layout，按全名或本地名匹配，返回带 `="$0"` 的 snippet）。单测 3 个。
  - `src/ui/completion.rs`：`framework_attrs` 缓存同时存 styleable；`xml_value_completions` 不在属性值里时，`res/layout*/` 文件走属性名补全；按本地名匹配时不高亮前缀（弹窗按 filter_text 长度高亮开头）。
  - Xvfb 实测用假 SDK，见 FEATURES。
  - 没做：`app:` / `tools:` 属性、库 / 自定义 View 的 styleable、标签名补全、插入属性后自动弹值补全。
