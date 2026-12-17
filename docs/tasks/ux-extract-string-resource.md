---
id: ux-extract-string-resource
title: Extract string resource：把布局里写死的字符串提到 strings.xml
features: 19. Android 资源
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-extract-string-resource
pr: 620
claimed: 2026-12-17
files: src/domain/layout_inspections.rs, src/usecase/translations.rs, src/ui/extract_resource_dialog.rs, src/ui/mod.rs, src/ui/file_editor/fixes.rs
---

## 要做什么

接着 ux-layout-hardcoded-text：硬编码文字警告上 Alt+Enter 给 “Extract string resource”，照 AS 的 `AndroidExtractResourceAction` / Extract Resource 对话框：

- 对话框：Resource name（按取值生成，小写加下划线）、Resource value、File name（`strings.xml`）、Source set、要写入的 `values*` 目录勾选。
- 确定后在 `res/values/strings.xml` 末尾加 `<string name="hello">Hello</string>`（文件不存在就建），把属性值换成 `@string/hello`；名字已存在时对话框报错。
- Kotlin / Java 里的字符串字面量也有同样的动作（AS 在代码里 Alt+Enter 也有），这次不做，另拆。

## 进度

- 2026-12-17：做完（布局 XML 部分）。
  - `src/domain/layout_inspections.rs`：`QuickFix.complete` 改成 `then: Then { Nothing, Complete, ExtractString }`；HardcodedText 的发现带 “Extract string resource” 修复（范围是取值）；`attribute_text`（读 XML 实体）、`resource_name`（小写单词加 `_`，最多 30 个字符，在词边界截断）。
  - `src/usecase/translations.rs`：`check_resource_name`（AS 的提示：“Enter a new name”、“' ' is not a valid resource name character”、“x already exists”）、`unique_name`、`extract_string`（写进勾选的每个目录的文件，没有就新建）。
  - `src/ui/extract_resource_dialog.rs`：Extract Resource 对话框；`fixes.rs` 的 `Choice::LayoutFix` 遇到 `Then::ExtractString` 打开它，确定后把取值换成 `@string/名字`。
  - 剩下：Kotlin / Java 字符串字面量上的 Extract string resource（AS 也有）；File name 做成下拉框列出已有的 values 文件。
