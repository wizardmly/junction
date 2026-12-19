---
id: reformat-elvis-after-chain
title: Reformat Code 的 ?: 续行对齐 IntelliJ：跟在 .call 后面不多缩，跟在括号收尾后接着表达式开头缩进
features: "代码编辑器 › Reformat Code"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/reformat-elvis-after-chain
pr: 692
claimed: 2026-12-19
files:
  - src/domain/reformat.rs
---

## 要做什么

接着 [reformat-chain-after-closers](reformat-chain-after-closers.md) 剩下的差异。nowinandroid 的 Jacoco.kt 里 `this` / `?.all` / `?.map { … }` / `?: provider { … }`，Ctrl+Alt+L 把 `?:` 比 `?.map` 多缩了一级；IntelliJ 的测试数据 `CallChainWrappingInElvis`（`.max()` 下一行 `?: -1` 同一缩进）和 `ElvisIndent`（`) as T?` 下一行的 `?:` 比开头的调用深一级）也都不对。

## 进度

### 2026-12-19

- 认领。
- 完成。`reformat_pass` 的续行缩进：`?:` 行前面是 `.call` 续行时和它对齐（`beside`：同一原因，或者 `?:` 跟在 Chain 后面）；上一轮给 `.call` 加的“括号收尾行后面从表达式开头算”（`Previous::closer_reason`）也用到 `?:` 上。测试 `an_elvis_after_calls_and_closers_like_intellij`（两份 IntelliJ 测试数据 + Jacoco 的写法 + `?: b` 后 `.foo()` 更深）。
- nowinandroid 回归：被改的文件 17 → 16。逐个核对了剩下的：
  - 和 AS 默认一致、不是差异：`when` 分支单独一行的 `-> x` 多缩一级（Kotlin 的 INDENT_BEFORE_ARROW_ON_NEW_LINE 默认开，nowinandroid 的 .idea/codeStyles 没改它）——ResultKtTest、NiaPreferencesDataSource、ForYouScreen、SearchScreen；`&&` 续行 8 格（官方风格没改 CONTINUATION_INDENT_SIZE，二元表达式用续行缩进）——AppScrollbars、AndroidInstrumentedTests；类和函数之间补空行（Around class 最少 1 行）——ScreenshotHelper；多行 when 分支后补空行（LINE_BREAK_AFTER_MULTILINE_WHEN_ENTRY）——Scrollbar；命名实参 `=` 后换行的值多缩一级——TestUserDataRepository、ForYouScreenTest。
  - 还没确定的：`as? T` 续行被缩到语句那一层（DelegatingWorker，IntelliJ 在外层是 elvis 时会压掉二元缩进，要再查）；中缀调用 `a then` 换行后的操作数（FilterChipScreenshotTests）；超长行按 ChopIfLong 折行（NavigationTest、SearchScreenTest、SettingsDialogTest、TestSearchContentsRepository）。
