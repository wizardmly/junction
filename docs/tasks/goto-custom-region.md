---
id: goto-custom-region
title: Navigate › Navigate in File › Custom Folding…（Ctrl+Alt+.）列出 //region 区域跳转
features: "代码编辑器 › 折叠 / 导航"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/goto-custom-region
pr:
claimed: 2026-12-19
files:
  - src/ui/file_editor/custom_folding.rs
  - src/domain/custom_folding.rs
  - vendor/gpui-base/src/input/editor/display_map/custom_folding.rs
---

## 要做什么

照 IntelliJ 的 `GotoCustomRegionAction` / `CustomFoldingRegionsPopup`：Ctrl+Alt+.（macOS ⌥⌘.）弹出当前文件的自定义折叠区域（#689 的 `//region` / `//<editor-fold>`），按位置排序、嵌套的缩进三格，选中后光标到区域开头注释、居中，记入导航历史；文件里没有区域时提示 "There are no custom foldings in the current file."。

## 进度

### 2026-12-19

- 认领。
