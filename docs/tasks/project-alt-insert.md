---
id: project-alt-insert
title: Project 视图里 Alt+Insert 弹出 New 菜单
features: Project 窗口
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/project-alt-insert
pr: 952
claimed: 2027-01-02
files: src/ui/project_view.rs, docs/FEATURES.md
---

## 要做什么

Android Studio 在 Project 视图里按 Alt+Insert（macOS ⌘N，`NewElement`）在选中行旁弹出 New 菜单；Junction 没反应，只能点 “+” 或右键。

## 进度

- 2027-01-02：做完。`ProjectView::open_new_popup`（src/ui/project_view.rs）用 `file_menus::new_menu` 建弹窗，菜单打开时项目树的 `on_key` 直接返回。默认选中第一项用 `diff_view::preselect`（改成 `pub(crate)`，并且等两帧：菜单画出来之前收不到动作，第一次打开时不会选中）。
- 没做：新建文件后在项目树里选中它（IntelliJ 会选中），右键 New 也一样，之后单独做。
