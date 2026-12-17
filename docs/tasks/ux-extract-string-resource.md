---
id: ux-extract-string-resource
title: Extract string resource：把布局里写死的字符串提到 strings.xml
features: 19. Android 资源
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-extract-string-resource
pr:
claimed: 2026-12-17
files: src/domain/layout_inspections.rs, src/usecase/translations.rs, src/ui/extract_resource_dialog.rs, src/ui/mod.rs, src/ui/file_editor/fixes.rs
---

## 要做什么

接着 ux-layout-hardcoded-text：硬编码文字警告上 Alt+Enter 给 “Extract string resource”，照 AS 的 `AndroidExtractResourceAction` / Extract Resource 对话框：

- 对话框：Resource name（按取值生成，小写加下划线）、Resource value、File name（`strings.xml`）、Source set、要写入的 `values*` 目录勾选。
- 确定后在 `res/values/strings.xml` 末尾加 `<string name="hello">Hello</string>`（文件不存在就建），把属性值换成 `@string/hello`；名字已存在时对话框报错。
- Kotlin / Java 里的字符串字面量也有同样的动作（AS 在代码里 Alt+Enter 也有），这次不做，另拆。

## 进度
