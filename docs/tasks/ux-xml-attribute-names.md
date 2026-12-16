---
id: ux-xml-attribute-names
title: 布局 XML 属性名补全（按标签的 View 类和父布局的 LayoutParams 列 android: 属性）
features: 19. Android 资源、49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-attribute-names
pr:
claimed: 2026-12-16
files: src/domain/xml_value_completion.rs, src/ui/completion.rs
---

## 要做什么

照 Android Studio 布局文件里的属性名补全（`AndroidDomExtender` 按标签的 View 类及其父类的 styleable、父布局的 `*_Layout` styleable 给属性）：

- `res/layout*/` 里开始标签内、空白后输入字母时弹出 `android:` 属性（`text` 或 `android:te` 都能匹配），已写过的属性不再列。
- 标签的属性来自 SDK `attrs.xml` 里与类同名的 `declare-styleable`，沿框架控件的父类往上（`Button` → `TextView` → `View`）；layout_ 属性来自父标签的 `*_Layout` 和 `ViewGroup_MarginLayout`、`ViewGroup_Layout`。
- 选中后插入 `android:text="|"`，光标在引号里。

## 进度
