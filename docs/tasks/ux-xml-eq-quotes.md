---
id: ux-xml-eq-quotes
title: XML / HTML 里在属性名后输 = 补上引号（IntelliJ 的 XmlEqTypedHandler）
features: 9. 设置（Smart Keys）、49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-eq-quotes
pr:
claimed: 2026-12-16
files: src/index/xml_typed.rs, src/ui/file_editor.rs, src/settings.rs, src/ui/settings_dialog.rs, vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `XmlEqTypedHandler` 和 Smart Keys › HTML/CSS 的 “Add quotes for attribute value on typing '=' and attribute completion”（默认开）：

- `.xml` / `.html` 的开始标签里，光标紧跟在还没有值的属性名后面输 `=`，得到 `android:text="|"`，光标在引号中间。
- 紧接着再输 `"` 时吞掉（光标不动），这样习惯手打 `="` 的人得到的还是 `="|"`。
- 设置页加这个选项。

## 进度
