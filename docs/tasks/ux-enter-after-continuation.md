---
id: ux-enter-after-continuation
title: 续行写完后按 Enter 退回语句开头的缩进（Java / Kotlin）
features: 编辑器 › 编辑器的缩进单位
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-after-continuation
pr: 535
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

上一轮（ux-enter-continuation-indent）让没写完的语句换行时加续行缩进，但语句在续行上写完后（`foo(a,` / `        b);`、
`int x = a +` / `        b;`、`if (a &&` / `        b) {`）按 Enter，新行还留在续行那一列（或在它上面再缩一级）。
IntelliJ 的格式化器让下一条语句回到语句开头那行的缩进，`{` 后的块体比语句开头多一级。空行按 End / Unindent on Backspace 同理。

## 进度

- 2026-12-12：做完。vendor `state.rs`：`finished_statement_start(line, above)`：行尾是 `;` 或 `{`、或这行关掉了上面打开的括号时，往上数括号找到打开它们的行，再往上越过留着没写完的行（`goes_on`，即原来 `continues_statement` 里的判断，抽成了顶层函数）和调用链里 `.next()` 的上一行，得到语句开头；以 `{` 结尾时只按括号找（调用链里 `.forEach {` 的块体按它自己那行）。`finished_statement_indent` 取那行的缩进，`indent_of_next_line_at`（Enter）和 `proper_indent`（空行按 End / Backspace）在设了 `code_continuation`（Java / Kotlin）时用它，`{` 后再加一级。
- Linux Xvfb 实测：上面四种情况 Enter 后新行都回到 8 格（语句开头），`b) {` 后是 12 格（`if` 多一级）。
- 没做：Kotlin 没有 `;` 的语句在续行上写完（`val x =` / `    5`）后 Enter 还留在续行那列（看不出语句是否写完）。
