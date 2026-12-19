---
id: reformat-chain-after-closers
title: Reformat Code 对齐 IntelliJ：lambda 收尾后的 .call 缩进、链式调用前的注释跟着调用缩进
features: "代码编辑器 › Reformat Code"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/reformat-chain-after-closers
pr: 691
claimed: 2026-12-19
files:
  - src/domain/reformat.rs
---

## 要做什么

在 nowinandroid 里对已经格式化好的文件按 Ctrl+Alt+L，有两处被多改（IntelliJ / AS 不会动）：

1. ForYouViewModel.kt：`val x =` 换行后的 `combine(…) { … }` 收尾 `}` 后面的 `.stateIn(` 被缩回到和 `combine` 同一列（应该再深一级）。
2. SearchViewModel.kt：`getSearchContentsUseCase(query)` 和 `.map` 之间的 `//` 注释被往左挪了一级（应该和 `.map` 对齐）。

## 进度

### 2026-12-19

- 认领。
- 完成。`src/domain/reformat.rs` 的 `reformat_pass`：
  - 新增 `Previous::closer_reason` 和每行的 `line_reasons`：一行以 `}` / `)` 开头时，记下最外层那个括号所在行的续行原因（`closed_from` = 被关闭的 `Open::line`），层层往上传（`) {` 行接着 `combine(` 行的 Assign）。`.call` 行的前一行是这种收尾行时：收尾的括号开在 `.call` 行上（Chain）就和它对齐，否则比收尾行深一级。
  - 只有注释的行不再设成 `previous`（以前只有 head 后面的注释这样），`}` 和 `.call` 之间夹注释时续行照样算对（TimeZoneMonitor）。
  - `pending_comments`：连续的 `//` 注释行（不在第一列保留的）先记下，下一行代码是 `.call` 时把它们改成那一行的缩进；空行、其他代码行清掉。
- 测试：`chain_continuation_tests` 两个（含 Java 的链式调用前注释）。对 nowinandroid 全部 310 个 Kotlin 文件跑 `reformat`（临时测试，没提交）：被改的文件从 18 个降到 17 个。
- 剩下的差异（新任务再做）：超长行按 ChopIfLong 折行（NavigationTest、SearchScreenTest、SettingsDialogTest、TestSearchContentsRepository——要先确认 AS 的右边距和 nowinandroid 的 .editorconfig）、`when` 分支条件后单独一行的 `-> x` 多缩一级（ResultKtTest、NiaPreferencesDataSource、ForYouScreen、SearchScreen）、`?:` 续行（Jacoco）、`as? T` 续行被缩到很浅（DelegatingWorker）、`=` 后的表达式体续行（AndroidInstrumentedTests、AppScrollbars）、函数参数里的 lambda / 带 `if` 的续行（FilterChipScreenshotTests、TestUserDataRepository、ForYouScreenTest）、Scrollbar / ScreenshotHelper 多插空行。
