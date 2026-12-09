---
id: ux-completion-parameter-icon
title: 体验：补全里的参数和命名实参用 Android Studio 的参数图标
features: "代码补全"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-parameter-icon
pr: 439
claimed: 2026-12-09
files:
  - assets/as-icons/src/parameter.svg
  - src/ui/as_icons_gen.rs
  - src/ui/completion.rs
---

## 要做什么

Android Studio 的补全列表里，函数参数（和命名实参 `name =`）用参数图标（p），局部变量才用变量图标（v）。Junction 两者都画成变量图标，命名实参也是。

## 进度

- 2026-12-09：从 IntelliJ 的 `platform/icons/src/expui/nodes/parameter(_dark).svg` 复制到 `assets/as-icons/src/`，跑 `tools/as_icons.py` 生成 `as_icons::PARAMETER`。LSP 没有“参数”这个补全种类，`ui/completion.rs` 里 `CandidateKind::Parameter` 和命名实参项改用 `CompletionItemKind::VALUE` 代替（索引自己不产生 VALUE），`kind_icon` 把 VALUE 画成参数图标。语言服务器发来的 VALUE 项（少见）也会显示参数图标。Xvfb 实测 nowinandroid：`NiaTheme(` 里命名实参和参数是橙色 p，局部变量 `navigationState` 是 v，属性是紫色 p。
