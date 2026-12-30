---
id: dialog-enter-default
title: 多按钮对话框按回车执行默认按钮
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/dialog-enter-default
pr: 872
claimed: 2026-12-29
files: [src/ui/dialogs/mod.rs]
---

## 要做什么

`dialogs::choose` 的对话框（Usages Detected、Checkout、Force Delete 分支、Replace 重复代码等）按回车只是关掉对话框，什么都不做。照 IntelliJ 的 `DialogWrapper`：回车等于点高亮的默认按钮。

## 进度

- 2026-12-30：做完。`dialogs::choose` 加 `on_ok`：关掉自己再执行最后一个（默认）选项，和点它一样。虚拟屏实测 Safe delete 的 Usages Detected 里回车打开 View Usages。
