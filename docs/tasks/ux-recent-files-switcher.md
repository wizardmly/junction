---
id: ux-recent-files-switcher
title: Recent Files（Ctrl+E）做成 IntelliJ 的 Switcher 弹窗
features: [Recent Files（Ctrl+E）]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-recent-files-switcher
pr: 393
claimed: 2026-12-06
files: [src/ui/switcher.rs, src/ui/workspace/navigation.rs, src/ui/workspace/panels.rs]
---

## 要做什么

AS 的 Ctrl+E 是 IntelliJ 的 Switcher（platform/recentFiles/frontend/Switcher.kt），现在是一个普通的“Type to filter”列表对话框，样子和用法都不一样。按 Switcher 改：

- 标题栏：左边粗体“Recent Files”，右边“Show edited only”复选框（再按 Ctrl+E 也切换），下面一条分隔线；
- 左栏工具窗口（只列条带上看得到的），按 Alt+数字助记排序，图标 + 名字；右栏最近文件，当前文件在第一行、默认选中第二行，文件名按 VCS 状态着色；
- 底部一行显示选中文件所在目录（家目录写成 ~）；
- 没有输入框，直接打字就是 speed search：两栏一起过滤，匹配的字高亮，Esc 先清掉搜索再关弹窗；
- ←/→ 在两栏间切换，Enter 打开文件或激活工具窗口，Delete / Backspace 关掉文件的标签页并从列表移除、或者隐藏工具窗口。

## 进度
