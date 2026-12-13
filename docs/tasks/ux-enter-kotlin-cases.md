---
id: ux-enter-kotlin-cases
title: Enter 对照 IntelliJ 的 Kotlin enterHandler 用例补漏：光标后的空格不带到新行、lambda 的 `{ | }` / `{ x -> | }` 拆成三行
features: 编辑器 Enter
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-kotlin-cases
pr: 590
claimed: 2026-12-13
files: vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

用 IntelliJ Kotlin `editor/enterHandler` 测试数据（见 ux-enter-split-string 的进度）里不一致的用例补漏：

- 在代码里按 Enter 时光标后面的空格不带到新行（IntelliJ 的 EnterHandler 会删掉），现在 `else| {` 回车后新行是 ` {`，多一个空格；
- Kotlin lambda 的 `{ | }`、`{ x ->|}`、`{ x -> | }` 回车时像 `{|}` 一样拆成三行（`KotlinEnterHandler`：`{` 或 `->` 后、`}` 前，中间只有空格）。

## 进度

- 2026-12-13：vendor `state.rs`：
  - 新 `spaces_after_caret_in_code()`：单光标、空选区、光标处语法上下文是 Code 时，光标后面的空格 / Tab 的范围；`enter()` 最后的默认换行用它作替换范围（先算好 `indent_of_next_line()` 再替换），所以这些空格被删掉。字符串、注释里不删。
  - 新 `kotlin_lambda_gap(off)`：Kotlin 里光标前（去掉空格）以 `{` 结尾、或以 `->` 结尾且这行前面有 `{`，光标后（去掉空格）以 `}` 开头时，返回两边空格的范围（紧贴的 `{|}` 不算，原来就拆）。`enter()` 里拆括号对的分支把它算作括号对，替换这个范围，光标放到中间行。
  - 新单测 `test_enter_after_kotlin_enter_handler_cases`。vendor 全部单测里只有原来就失败的 8 个（alt 拖动、软换行 Shift+End、toast，和环境有关，master 上一样）。
- IntelliJ Kotlin `editor/enterHandler` 数据（临时 probe，没提交）：一致（含只差行尾空白）145 → 166 / 197，没有变差的。还不一致的 31 个：controlFlowConstructions 9 个（`if|(`、`for|(`、`when|(`、`while|(` 回车后条件要续行缩进；`do|stmt`、`else|if`、`while (x)|stmt` 后语句要多缩一级；`catch|(`；`true| -> Unit`），templates 7 个（`${` 后回车），afterUnmatchedBrace 2 个，getter / setter 前 2 个，SplitStringByEnter 6 个（只差续行缩进大小 8 / 4），`LambdaInArguments2`、`LiteralExpression`（`}` / `]` 换行后的缩进），kDocCodeFence 1 个，`TrailingCommaAfterLambda`。
