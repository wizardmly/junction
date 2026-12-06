---
id: ux-fold-placeholder
title: 折叠后像 AS 一样收成一行占位（import ...、{...}、/*...*/）
features: [代码折叠]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-fold-placeholder
pr: 390
claimed: 2026-12-06
files: [vendor/gpui-base/src/input/editor/display_map/fold_map.rs, vendor/gpui-base/src/input/base/element.rs, vendor/gpui-base/src/input/base/state.rs]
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

## 设计（还没做）

- 占位由文本推出来，不改 `FoldRange`：`fold_placeholder(text, fold, language) -> Option<{start_col, label, end_col}>`。首行去掉缩进以 `import ` 开头 → import；以 `/*` `/**` 开头 → 注释；首行末尾是 `{ ( [`、末行开头是对应的闭括号 → 括号。其他（XML 标签等）保持现在的首尾两行。
- `FoldMap::rebuild` 用 `wrap_map.text()` 判断：有占位的折叠连末行一起藏。
- 绘制（element.rs）：折叠首行只画到 `start_col`（content mask 裁掉后面），后面画灰底圆角占位，再画末行 `end_col` 之后的文字。点占位展开（AS 同款）。
- 光标：落在折叠区内部（占位开始之后、末行 `end_col` 之前）的光标位置要处理：上下移动停在占位前面；左右移动整体跨过；点击占位右边放到折叠区后面。`clamp_offset_to_visible_*`、`unfold_at`（现在假设末行可见）、`buffer_pos_to_display_pos` 都要跟着改。
- 选区、搜索高亮、诊断波浪线在折叠区内的不画。

## 进度

- 2026-12-06：查了 IntelliJ 的占位规则（见上表），写了设计，还没动代码。
