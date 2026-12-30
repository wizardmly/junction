---
id: remove-unused-resources
title: "Refactor › Remove Unused Resources"
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/remove-unused-resources
pr: 882
claimed: 2026-12-30
files: [src/domain/unused_resources.rs, src/infra/remove_resources.rs, src/ui/workspace/unused_resources.rs, src/ui/workspace/menu.rs, src/ui/workspace/mod.rs]
---

## 要做什么

照 Android Studio 的 Refactor › Remove Unused Resources…：找出代码、XML、清单和构建脚本都引用不到的资源（values 里的条目和 res 下的资源文件），在预览里勾选后删除，可以撤销。

宁可少报：按引用图从代码 / 清单出发，库里也声明的、`tools:keep`、`<public>`、`tools:ignore="UnusedResources"` 的都算在用；id、attr、styleable 不处理。

## 进度

- 2026-12-30：做完。`domain::unused_resources::unused` 建引用图，`remove_entries` 删 values 条目（只剩注释和空根时删文件）；`infra::remove_resources` 读 AAR 里的资源名、删除和撤销。nowinandroid 报 1 个（确实没人用），Jetchat / Reply / JetNews / Jetcaster 抽查的也都确实没引用。
  剩下：“Delete unused @id declarations too”、编辑器里标灰。
