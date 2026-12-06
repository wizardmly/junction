---
id: ux-fold-placeholder
title: 折叠后像 AS 一样收成一行占位（import ...、{...}、/*...*/）
features: [代码折叠]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-fold-placeholder
pr: 390
claimed: 2026-12-06
files: [vendor/gpui-base/src/input/editor/display_map/fold_placeholder.rs, vendor/gpui-base/src/input/editor/display_map/fold_map.rs, vendor/gpui-base/src/input/editor/display_map/display_map.rs, vendor/gpui-base/src/input/base/element.rs, vendor/gpui-base/src/input/base/layout.rs, vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/movement.rs, vendor/gpui-component/src/highlighter/input_adapter.rs]
---

## 要做什么

复刻体验走查发现：Junction 的折叠是 VS Code 式，首行和末行都露着，中间藏起来。打开 Kotlin 文件，文件头注释是 `/*` 一行 + `*/` 一行，import 是第一条 import + 最后一条 import 两行，函数体 `{` … `}` 也是两行。AS 把折叠区收成首行里的一个灰底占位，末行也藏起来：

| 折叠区 | AS 的占位（IntelliJ 源码） |
|---|---|
| import 列表 | `import ...`：从第一个 `import ` 后面开始折（KotlinFoldingBuilder `importKeyword.endOffset + 1`，Java `JavaFoldingUtil.addFoldsForImports` 占位 `"..."`） |
| Kotlin 块注释 | `/ 第一行内容 .../`（KotlinFoldingBuilder.getLanguagePlaceholderText：`"/${getFirstLineOfComment(node)}.../"`） |
| KDoc / Javadoc | `/** 第一行内容 ...*/` |
| Java 块注释 | `/*...*/`（CommentFoldingUtil.getMultilineCommentPlaceholderText） |
| 代码块、类体、lambda、when | `{...}`，从 `{` 到 `}`，`}` 后面的文字（如 `)`）接在占位后面 |
| 多参数调用、主构造函数 | `(...)` |

## 设计

- 占位由文本推出来，不改 `FoldRange`：`fold_placeholder(text, fold, language) -> Option<{start_col, label, end_col}>`。首行去掉缩进以 `import ` 开头 → import；以 `/*` `/**` 开头 → 注释；首行末尾是 `{ ( [`、末行开头是对应的闭括号 → 括号。其他（XML 标签等）保持现在的首尾两行。
- `FoldMap::rebuild` 用 `wrap_map.text()` 判断：有占位的折叠连末行一起藏。
- 绘制（element.rs）：折叠首行只画到 `start_col`（content mask 裁掉后面），后面画灰底圆角占位，再画末行 `end_col` 之后的文字。点占位展开（AS 同款）。
- 光标：落在折叠区内部（占位开始之后、末行 `end_col` 之前）的光标位置要处理：上下移动停在占位前面；左右移动整体跨过；点击占位右边放到折叠区后面。`clamp_offset_to_visible_*`、`unfold_at`（现在假设末行可见）、`buffer_pos_to_display_pos` 都要跟着改。
- 选区、搜索高亮、诊断波浪线在折叠区内的不画。

## 进度

- 2026-12-06：查了 IntelliJ 的占位规则（见上表），写了设计。
- 2026-12-06：做完。
  - `display_map/fold_placeholder.rs`：`fold_placeholder(text, fold)` 从首末行文字推出占位（import / 注释 / KDoc / 括号），`FoldPlaceholder::label` 按 IntelliJ 写占位文字（Kotlin 块注释 `/ 第一行 .../`）；`prefer_brace_bodies` 去掉和 `{ }` 体同一行结束、从注解或多行参数开始的外层声明折叠。
  - `FoldMap::rebuild`：有占位的折叠连末行一起藏。`DisplayMap::collapsed_fold_at` / `collapsed_span` / `collapsed_span_containing` / `set_fold_candidates_in`（候选用编辑器的文字过滤，第一次后台解析回来时 wrap map 可能还没有文字）。
  - `input_adapter.rs` 的 `last_row`：tree-sitter 节点带换行时结束在下一行第 0 列（Kotlin 声明就是），折叠的末行要减一，否则藏了 `}` 露出后面的空行。
  - 绘制（element.rs）：`layout_fold_chips` 排出每个可见折叠首行上的占位（`layout.rs` 的 `FoldChip`：span、位置、占位文字、后面的文字），连着的折叠排在同一行；`with_fold_clip` 把首行从占位处裁掉；`layout_range_corners` 让选区 / 搜索高亮在这一行上经过占位；光标位置、当前行高亮也按占位算。
  - 光标（state.rs / movement.rs）：`step_out_of_collapsed_fold` 把落进占位的光标移到占位前 / 后（往前移到后面，往后移到前面；End / Home 到这一行显示出的头尾）；`clamp_offset_to_visible_*` 跨过整个占位；`resolve_mouse_position` 点占位右半到后面、点后面的文字定位到末行；`on_mouse_down` 点占位展开；`unfold_at` 只在光标落进占位藏的文字时展开（光标在占位后面的文字上不展开）。
  - 实测（Linux，nowinandroid InterestsViewModel.kt，Collapse All）：`/ Copyright 2021 The Android Open Source Project .../`、`import ...`、`class InterestsViewModel @AssistedInject constructor(...) : ViewModel() {...}`、`sealed interface InterestsUiState {...}`；End 到 82:2、Shift+Home 选中整行；点 `...` 展开 import；Ctrl+F 搜到类体里的词时类体展开。vendor 单测（`cargo test --lib`，在 vendor/gpui-base 下单独跑）1311 个通过，4 个 toast 测试失败，和这次改动无关（没动 toast）。
  - 没做：软换行时首行折成多行的情况只按占位所在的那一行裁剪；鼠标悬停占位时 IntelliJ 会弹出藏起来的内容，这里没有。
