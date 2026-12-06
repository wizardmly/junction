---
id: ux-recent-files-switcher
title: Recent Files（Ctrl+E）做成 IntelliJ 的 Switcher 弹窗
features: [Recent Files（Ctrl+E）]
status: done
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

- 2026-12-06：新模块 `src/ui/switcher.rs`（`Switcher`、`SwitcherFile`、`SwitcherTool`、`Actions`），按 IntelliJ 的 `Switcher.kt` / `frontendSwitcherItemsCollector.kt` 做：
  - 工具窗口排序照 `updateMnemonics`：有 Alt+数字的用数字，其余取标题里第一个没被占用的大写字母，再不行按 0–9、A–Z 顺延（E 留给 Ctrl+E），按助记再按名字排；助记不显示（IntelliJ 默认 `ide.recent.files.tool.window.mnemonics=false`）。只列条带上看得到的窗口，判断抽成 `Workspace::on_stripe`（panels.rs，条带渲染也用它）。
  - speed search：`speed_match` 先找子串，再按“词首或紧跟上一个匹配”逐字匹配（会回溯），返回高亮区间；两栏一起过滤，Backspace / Delete 先删搜索字符，Esc 先清搜索（capture Cancel）。
  - “Show edited only” 用 Recent Locations 里 changed 的位置去重出文件；同名文件用 `unique_dirs` 显示区分目录；底部状态行用 `home_relative` 把家目录写成 ~，过长时从左边截断。
  - Delete 关文件：`RecentPaths::remove` 移出最近列表，再关掉它的标签页。
  - 顺手去掉 #390 留下的 input_adapter.rs `let mut flush` 警告。
- 测试：`switcher` 模块 4 个单测；Xvfb 下实测弹窗、打字过滤高亮、← 换栏、Ctrl+E 切换 edited only。
- 没做：IntelliJ 弹窗里文件有错误时的红色波浪下划线、Ctrl+Tab 那种按住切换的模式。
