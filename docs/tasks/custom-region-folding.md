---
id: custom-region-folding
title: //region 和 //<editor-fold> 注释区域可以折叠（IntelliJ 的 CustomFoldingBuilder）
features: "代码编辑器 › 折叠"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/custom-region-folding
pr: 689
claimed: 2026-12-19
files:
  - vendor/gpui-base/src/input/editor/display_map/
  - vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

IntelliJ / AS 里 `//region 名字` … `//endregion`、NetBeans 风格的 `//<editor-fold desc="名字">` … `//</editor-fold>` 注释之间的代码可以折叠，折起来显示区域的名字（`CustomFoldingBuilder`、`VisualStudioCustomFoldingProvider`、`NetBeansCustomFoldingProvider`）。#688 的 Surround With 能加这两种注释，但编辑器还不能折叠它们。

## 进度

### 2026-12-19

- 认领。
- 完成。`vendor/gpui-base/src/input/editor/display_map/custom_folding.rs`：`custom_regions(text)` 逐行找只占一整行的注释（`//…` 或单行 `/*…*/`），第一个标记注释决定用 VisualStudio（`region` / `endregion`，`[/*#-]*\s*region.*`）还是 NetBeans（`<editor-fold` / `</editor-fold`）写法，用栈配对、可嵌套；`region_placeholder` 照两个 provider 的 `getPlaceholderText` 取名字（VS 是 region 后面的文字，NetBeans 是 desc 的值、没有时是注释原文），空时 `...`。
- `fold_placeholder.rs` 新增 `PlaceholderKind::Custom`：首行是区域开头注释、末行是对应的结尾注释时，从首行缩进到末行行尾整个收成名字。
- `DisplayMap::set_fold_candidates_in` 把找到的区域放在语法树折叠前面（同一首行时区域优先）；`update_fold_candidates_for_edit` 在文件已有区域（`custom_regions` 标记）或改动的行含 `region` / `editor-fold` 时整篇重找，用 `FoldMap::replace_custom_regions` 换掉旧的区域候选（按首行文本认出），折起的区域跟着新结尾走，区域没了就展开。没有区域的文件每次编辑只多扫改动的几行。
- 测试：`custom_folding::tests` 5 个、`test_custom_regions_fold_into_their_names`（折叠、占位文字和范围、编辑后新增 / 去掉区域）。Linux Xvfb 实测 Ctrl+- 折成 `Getters` / `Helpers`，边打字边加的 `// region New` 也能折。
- 剩下：`<editor-fold defaultstate="collapsed">` 打开时默认折起（IntelliJ 的 `isCollapsedByDefault`）、Navigate › Custom Folding（Ctrl+Alt+.）弹出区域列表；IntelliJ 只认同一 PSI 层级的标记，这里按文本不分层级。
