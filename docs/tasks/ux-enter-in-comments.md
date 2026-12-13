---
id: ux-enter-in-comments
title: 在注释里按 Enter 照 IntelliJ 续写 `//`、` * `，`/**` 后补全 `*/`
features: 编辑器 Enter（注释）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-in-comments
pr:
claimed: 2026-12-13
files: vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

现在在注释里按 Enter 只换行加缩进。照 IntelliJ 的 `EnterInLineCommentHandler`、`EnterInBlockCommentHandler` / `JavadocHelper`（`EnterHandler` 里的注释部分）和 Kotlin 的 `editor/enterHandler/commenter` 测试数据：

- `//` 注释中间（光标后还有字）按 Enter：新行写 `//` 加空格，接着原来的文字；在注释末尾按 Enter 照常换行；
- `/** */` 文档注释里：新行的 `*` 对齐到 `/**` 的 `*`，后面一个空格；
- 没关上的 `/**` 后按 Enter：补出 ` * ` 和 ` */`；没关上的 `/*`：Java 同 `/**`，Kotlin 中间行留空；
- 普通块注释里没有 `*` 的行：保持当前行的缩进。

不做：`@param` 等文档存根、重新缩进 `/**`。

## 进度
