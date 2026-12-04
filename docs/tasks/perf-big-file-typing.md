---
id: perf-big-file-typing
title: 性能：大文件里打字时补全不再整文件重新解析
features: "性能"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-big-file-typing
pr: 357
claimed: 2026-12-04
files:
  - src/index/symbols.rs
  - src/index/locals.rs
  - src/bench.rs
---

## 要做什么

在 Signal-Android（5300 个 Kotlin 文件）里打开 MessageTable.kt（286 KB），每敲一个字母，后台补全都要把整个文件用 tree-sitter 从头解析两遍（局部变量一遍、本文件符号一遍），再遍历全文件的标识符，一次约 150 ms。改成：

- `symbols::parse` 记住最近解析过的几个大文件（≥ 16 KB）的语法树：同样的文本直接复用，只改了一小段（≤ 4 KB）的文本用旧树增量解析；
- `locals::visible` 只遍历包含光标的最外层作用域，不遍历整个文件。

## 进度

- 2026-12-04：
  - 测法：Signal-Android（`git clone --depth 1`），打开 `app/src/main/java/org/thoughtcrime/securesms/database/MessageTable.kt`，在第 1673 行连续敲字母，按线程看 `/proc/<pid>/task/*/stat` 的 CPU；gdb 采样（`thread apply all bt`）看到后台线程几乎都在 `IndexCodeModel` 的 `symbols::parse`（`locals::visible` 和 `file_symbols` 各解析一遍）和 `locals::binding_of`（遍历整个文件的标识符）。
  - `symbols::parse`：≥ 16 KB 的文本记在一个全局的最近列表里（最多 4 个，`(Lang, 文本, Tree)`）；同样的文本直接返回旧树的副本，和最近某个文本只差一段 ≤ 4 KB 的改动（`edit_between` 算公共前缀 / 后缀）时 `Tree::edit` 后增量解析。110 处调用 `symbols::parse` 的地方都自动受益（补全、gutter 标记、Import 提示等在同一次按键里解析同一个文本）。
  - `locals::visible`：先用 `outer_scopes` 找出包含光标的最外层作用域（不算类），只遍历它们里面的标识符；结果和原来遍历整个文件一样（作用域包含光标的局部变量一定在这些子树里）。
  - 新基准 `bench::bench_completion`（README 见 HANDOFF.md 的基准一节）：同一位置连续补全四次，每次多一个字符。MessageTable.kt 里 `sentTimestamp, auth` 处：每次补全 150 ms → 20 ms 左右（locals 70 → 0.6 ms，file symbols 68 → 17 ms）。应用里同样敲 20 个字，后台线程 CPU 约 190 ms / 键 → 50 ms / 键。
  - 主线程每键约 80 ms 基本都在 `WgpuRenderer::draw` 里等软件渲染（llvmpipe），容器里看不出 Junction 自己的 UI 代码有热点。
  - 测试：`symbols::tests::reparses_a_recent_big_file_incrementally`（同文本、增删字符、多字节字符、换行几种编辑后，增量解析的语法树和从头解析的一样）。
