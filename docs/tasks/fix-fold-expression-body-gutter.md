---
id: fix-fold-expression-body-gutter
title: 修折叠显示：Kotlin 表达式体函数折起后漏出最后一行、被折起行的 gutter 图标画到折叠后面
features: 代码折叠
status: done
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

- 2026-12-10：做完。
  - `fold_placeholder.rs` 新加 `PlaceholderKind::ExpressionBody { space }` 和 `expression_body()`：首行有 `fun`，往后扫签名（跳过字符串、`//` 注释，括号深度为 0 时）先遇到 `=` 才算表达式体，遇到 `{` 就不是。起点按 IntelliJ：body 在 `fun` 那一行就从 body 开始；`=` 在首行而 body 换了行，从 `=` 后面开始；`=` 自己起一行，从首行末尾开始；否则参数表在首行开头、跨行时从它的 `(` 开始；起点落不到首行时不给占位（照旧露首尾行）。占位前紧挨着字时是 ` {...}`。顺带把括号规则里提前返回的 `?` 改成 `if let`，不然首行不以括号收尾时根本走不到新规则。
  - vendor `state.rs` 加 `is_line_folded_away(line)`（包一层 `DisplayMap::is_buffer_line_hidden`），实现 / 覆盖标记、书签、测试运行图标、Compose 预览、断点、覆盖率的 gutter 都跳过折起的行；断点那条以前点折叠后面那一行还可能点到被折起的行。
  - vendor 的单元测试在本机离线跑不了（gpui-base 不在 workspace 里），把 `fold_placeholder.rs` 拷到临时 crate 里配一个假 Rope 跑过，6 个测试全过（新加 `expression_bodies_fold_from_the_line_break_before_them`）。
  - Linux 实测（Xvfb，nowinandroid 的 OfflineFirstNewsRepository.kt）：56 行 Ctrl+- 后显示 `override fun getNewsResources {...}`，点占位展开；54 行 Ctrl+- 折起类体后 147 行不再有 I↑ 图标。

