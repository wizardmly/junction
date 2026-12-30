---
id: remove-unused-resources
title: "Refactor › Remove Unused Resources"
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/remove-unused-resources
pr:
claimed: 2026-12-30
files: [src/domain/unused_resources.rs, src/infra/remove_resources.rs, src/ui/unused_resources.rs, src/ui/workspace/menu.rs]
---

## 要做什么

照 Android Studio 的 Refactor › Remove Unused Resources…：找出代码、XML、清单和构建脚本都引用不到的资源（values 里的条目和 res 下的资源文件），在预览里勾选后删除，可以撤销。

宁可少报：按引用图从代码 / 清单出发，库里也声明的、`tools:keep`、`<public>`、`tools:ignore="UnusedResources"` 的都算在用；id、attr、styleable 不处理。

## 进度
