---
id: ux-enter-in-comments
title: 在注释里按 Enter 照 IntelliJ 续写 `//`、` * `，`/**` 后补全 `*/`
features: 编辑器 Enter（注释）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-in-comments
pr: 587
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

- 2026-12-13：vendor 的 `InputBaseState::enter` 单光标时先试新的 `comment_on_enter()`（在 `brace_on_enter()` 前面，返回值用法一样）。只对 java / kotlin / groovy / c / cpp / javascript / typescript / go / swift / dart / scala 生效。
  - 块注释：往回最多 500 行找最后一个没被 `*/` 关上的 `/*`（所在行它前面有 `//` 或在字符串里的不算）。`*` 开头的行新行是同样缩进的 `* `；`/**` 那一行（Java 的 `/*` 也算）新行的 `*` 对齐到开头的 `*`；光标后紧跟 `*/` 时只换行对齐；别的行保持当前行缩进。
  - 没关上的 `/**` / `/*`：这一行只有它（后面可以有代码），而且下面第一个非空行不是 `*` 开头，就补 ` * ` 和 ` */`（Kotlin 的 `/*` 中间行留空），同一行后面的代码移到 ` */` 下面。
  - 行注释照 `EnterInLineCommentHandler`：找光标前第一个处在注释里的 `//`；光标后还有字才续写，空格照这条注释 `//` 后的空格，TODO / FIXME 多一格；光标后是另一个 `//` 时把它移到下一行并补空格；`//` 前面有代码时新行的 `//` 前不留光标（照 IntelliJ，光标停在 `//` 前）。注释末尾按 Enter 时去掉光标后的空格（AtTrailingSpaces）。
  - 判断在不在注释里用 `editing_syntax_context`（tree-sitter）。单测 `test_enter_in_comments` 用一个按文字扫描的测试 provider，用例照 IntelliJ 的 Java `enterAction/lineComment`（AtLineEnd、AtTrailingSpaces、BeforeAnother、BeforeAnotherWithSpace、SCR13247）、`javaDoc`（before1、before3 去掉存根、CommentEndLike 的思路、InlineTag）、`blockComment`、`Comment` 和 Kotlin `editor/enterHandler/commenter` 全部 9 个。
  - 和 IntelliJ 的差别：BeforeAnother 里 IntelliJ 在第一行留一个尾随空格，我们也留（照抄）；不生成 `@param` 等文档存根，不把 `/**` 重新缩进到声明的缩进（javaDoc before2/5/6）。
  - vendor 里 `test_alt_drag_*`、`test_multi_cursor_alt_click_dispatch`、`test_shift_end_respects_soft_wrap_end` 和 toast 的几个测试在 master 上本地也失败（和字体 / 布局环境有关），和这次无关。
