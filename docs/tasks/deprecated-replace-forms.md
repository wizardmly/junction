---
id: deprecated-replace-forms
title: "ReplaceWith：还不给修复的几种写法"
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/deprecated-replace-forms
pr: 881
claimed: 2026-12-30
files: [src/index/replace_with.rs, src/domain/name_suggestions.rs]
---

## 要做什么

- 实参会算两次时照 IntelliJ 先引入局部变量。
- `a?.old()` 配 `new(this)` 写成 `a?.let { new(it) }`。
- 中缀调用和类型别名。
- 保留用处里的注释。

这次只做前两项（引入局部变量、`?.let`），中缀调用 / 类型别名和注释拆到 [deprecated-replace-infix-comments](deprecated-replace-infix-comments.md)。

## 进度

- 2026-12-30：做完前两项。`rewrite` 返回 `Rewritten { text, caret, before }`；要提前的语句由 `statement_start` 决定能不能放到行首，名字由 `Taken` 避开函数里已有的变量。和 IntelliJ 的差别：引入变量只在不改变求值顺序的位置做；`?.` 调用里不提前实参（IntelliJ 会提到 `let` 外面，接收者为 null 时也会执行）。Linux Xvfb 实测。
