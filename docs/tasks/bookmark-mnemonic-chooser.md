---
id: bookmark-mnemonic-chooser
title: Ctrl+F11 助记符框：按键直接指定、描述、标题
features: [M4]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/bookmark-mnemonic-chooser
pr: 899
claimed: 2026-12-31
files: src/ui/bookmark_dialog.rs, src/bookmarks.rs, src/ui/bookmarks_view.rs, src/ui/workspace/navigation.rs
---

## 要做什么

照 IntelliJ 的 `BookmarkTypeChooser`：现在 Ctrl+F11 后按数字或字母没有反应，只能用鼠标点再按 OK。应当是按下即指定并关闭；点一下选中、再点一下（双击）保存；下面有 “Description (Optional)” 输入框，回车保存；图例 “Already used” / “Current”；标题分 “Add Mnemonic Bookmark” / “Assign Mnemonic” / “Change Mnemonic”。书签列表和 Bookmarks 窗口显示描述。

## 进度

- 2026-12-31：`bookmark_dialog::choose_mnemonic` 重写（没有 OK / Cancel 页脚；网格持有焦点接按键，描述框里打字不会指定助记符），`Bookmark.description`（旧的 bookmarks.json 缺省为空）和 `Bookmarks::describe`。顺带修了 Bookmarks 窗口行书签只有行号、没有该行文本。没做：选择框里方向键移动焦点。Linux Xvfb 实测；Windows 需真机验证。
