---
id: ux-enter-java-cases
title: Enter 对照 IntelliJ 的 JavaEnterActionTest 补漏：`*/` 后的缩进、Javadoc `@param` 说明换行对齐
features: 编辑器 Enter
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-java-cases
pr:
claimed: 2026-12-13
files: vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

把 IntelliJ `JavaEnterActionTest` 里用默认设置的 31 个内联用例跑一遍现在的 Enter（23 个一致），补其中常见的：

- 块注释 / 文档注释结尾 `*/` 后面按 Enter，新行的缩进按注释开头那一行，不按 ` * */` 那一行多出的一格（testAfterDocComment、testBetweenComments）；
- Javadoc 里 `@param 名字  说明` / `@throws 类型  说明` 这一行按 Enter，新行的文字对齐到说明开头（JD_ALIGN_PARAM_COMMENTS / JD_ALIGN_EXCEPTION_COMMENTS 默认开；testInsideJavadocParameter、testFirstLineOfJavadocParameter）。

## 进度
