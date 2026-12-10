---
id: fix-fold-expression-body-gutter
title: 修折叠显示：Kotlin 表达式体函数折起后漏出最后一行、被折起行的 gutter 图标画到折叠后面
features: 代码折叠
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-fold-expression-body-gutter
pr: 479
claimed: 2026-12-10
files: vendor/gpui-base/src/input/editor/display_map/fold_placeholder.rs, vendor/gpui-base/src/input/base/state.rs（加 is_line_folded_away）, src/ui/file_editor.rs（实现标记、书签两条 gutter 各一行）, src/ui/file_editor/{test_marks,previews,breakpoints,coverage}.rs（各一行）
---

## 要做什么

- 表达式体函数（`override fun getNewsResources(\n…\n): Flow<…> = dao.get(\n…\n)\n.map { … }`）折起时，现在首行不以括号收尾、末行不以 `)` 开头，没有占位符，退回到“留首尾两行”：首行后面什么都没有，`.map { … }` 那行露在外面。照 IntelliJ 的 `KotlinFoldingBuilder.getRangeToFold`（FUN）：body 和 `fun` 不在同一行时，从 body 前最近的换行处（参数表跨行时就是参数表的 `(`）折到 body 末尾，占位符 `{...}`（前面紧挨着字时加空格）；同一行时从 body 开始折。
- Ctrl+- 折起类体后，被折起的方法的实现 / 覆盖图标画到了折叠后面那一行（OfflineFirstNewsRepository.kt 的 147 行）。被折起的行没有自己的显示行，`range_to_bounds` 给的是下一可见行；IntelliJ 折起的区域里的 gutter 图标不显示。书签、测试运行图标、Compose 预览、断点、覆盖率也一样处理。

## 进度
