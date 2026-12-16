---
id: ux-xml-attribute-value-popup
title: 插入 XML 属性名后自动弹出值补全
features: 19. Android 资源、49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-attribute-value-popup
pr:
claimed: 2026-12-16
files: src/domain/xml_value_completion.rs, src/ui/completion.rs, src/ui/file_editor.rs
---

## 要做什么

照 IntelliJ 的 `XmlAttributeInsertHandler`：

- 选中属性名补全插入 `android:x="|"` 后，马上弹出这个属性的值补全（`AutoPopupController.scheduleAutoPopup`），不用再按 Ctrl+Space。
- 光标后紧跟着别的字符（不是空白、`/`、`>`）时，在 `""` 后补一个空格，免得和后面的属性粘在一起。

## 进度
