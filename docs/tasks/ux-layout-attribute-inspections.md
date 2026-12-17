---
id: ux-layout-attribute-inspections
title: 布局 XML 的属性检查：未知的 android: 属性、缺少 layout_width / layout_height
features: 19. Android 资源、M7 编辑器问题高亮
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-layout-attribute-inspections
pr: 617
claimed: 2026-12-17
files: src/domain/layout_inspections.rs, src/domain/mod.rs, src/ui/file_editor/problems.rs, src/ui/completion.rs
---

## 要做什么

照 Android Studio 在布局文件里的即时检查：

- `AndroidUnknownAttribute`：SDK `attrs.xml` 里没有的 `android:` 属性画黄色波浪线，提示 “Unknown attribute android:foo”。
- IntelliJ 的 `RequiredAttributesInspection`（AS 把 `layout_width` / `layout_height` 标成必需）：View 标签缺这两个属性时在标签名上画红色波浪线，提示 “Element TextView doesn't have required attribute android:layout_height”。有 `style`、在 `TableRow` / `TableLayout` 里的子 View 不报（尺寸可以来自样式或由表格决定，和 lint 的 RequiredSize 一样）。

## 进度

- 2026-12-17：做完。
  - `src/domain/layout_inspections.rs`：`check(text, known)` 按标签扫一遍（跳过注释、CDATA、`<?` / `<!`，用开标签栈找父标签），产出 `Finding { range, severity, message }`；`problems(text, findings)` 换成 `Problem`（`Origin::Inspection`，按字符算列）。`known` 为空（没配 SDK）时不报未知属性。View 标签的判断：首字母大写或带 `.`。
  - `src/ui/completion.rs`：`framework_attrs` / `FrameworkAttrs` 改成 `pub(crate)`，检查复用补全读好的 SDK 属性表。
  - `src/ui/file_editor/problems.rs` 的 `update_inspections`：布局文件走新分支，后台 300ms 防抖后算，结果写进 `inspection_problems` 并**每次都**调 `show_problems`。坑：vendor 编辑器一编辑就清掉诊断，XML 又没有语法检查替它重画，问题没变时跳过 `show_problems` 会让波浪线消失（计数和错误条纹还在）。
  - 剩下：quick fix（Add attribute / Remove attribute）、`app:` 属性的未知检查、`<include>` / `<merge>` / `<fragment>` 的规则。
