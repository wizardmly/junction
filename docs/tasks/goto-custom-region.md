---
id: goto-custom-region
title: Navigate › Navigate in File › Custom Folding…（Ctrl+Alt+.）列出 //region 区域跳转
features: "代码编辑器 › 折叠 / 导航"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/goto-custom-region
pr: 690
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
- 完成。`src/domain/custom_folding.rs::popup_rows` 照 `CustomFoldingRegionsPopup.orderByPosition` 排序、算缩进（栈里结束得比它早的区域弹掉，每层三个空格）。`src/ui/file_editor/custom_folding.rs`：动作 `GotoCustomRegion`（Ctrl+Alt+. / ⌥⌘.），区域来自 vendor 新导出的 `custom_regions_with_names`（#689 的 `custom_folding.rs`）；弹窗复用 Alt+Enter 的 `ContextActions`（新加 `Choice::Region`，`fixes.rs::choose_custom_region`）；选中后 `go_to_custom_region` 先发 `FileEditorEvent::JumpedFrom` 把原位置记入导航历史，再 `set_selected_range`（会去掉其他光标）、`CaretScroll::Center`，不像 Go to Declaration 那样展开折叠（IntelliJ 的 `navigateTo` 只移光标）。没有区域时 `hint` 提示。菜单 Navigate › Navigate in File、Find Action、Keymap 都加了。
- 测试：`popup_rows` 单测；Linux Xvfb 实测弹窗 Getters / Inner（缩进）/ Helpers，选 Helpers 跳到第 11 行，Ctrl+Alt+← 回到原处；没有区域的文件弹提示。
