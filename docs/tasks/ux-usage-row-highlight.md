---
id: ux-usage-row-highlight
title: 体验：Find Usages 结果行只高亮真正的用处，同一行的用处合成一行
features: "Find Usages"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-usage-row-highlight
pr: 436
claimed: 2026-12-09
files:
  - src/ui/find_view.rs
  - src/index/nav.rs
---

## 要做什么

Find 工具窗口的用处行把这一行里所有同名的词都标亮了：`deepLinkKey = deepLinkKey` 两边都亮，`foo() // calls foo` 注释里的也亮。IntelliJ 的 UsageView 只标这条用处本身的范围；同一行有几条用处时合成一行（Merge usages on the same line），每条都标出来。

## 进度

- 2026-12-09：`index::nav::usage_range(line, text, col, word)` 算一条用处在结果行文字（去掉首尾空白的行）里的字节范围：`col` 处就是 `word` 时取它；不是时取 `col` 之后、中间没有空白的第一个整词 `word`（`R.string.app_name` 从 `R` 开始报）；都没有时取 `col` 处的标识符（getter）。行文字和文件里的行对不上时返回 None。`nav::usage_ranges` 每个文件只读一次。Find 工具窗口（`ui/find_view.rs`）在 Find Usages 结果回来后放到后台算，存在 `FindTab::marks`；画行时 `usage_ranges` 收集同一行所有用处的范围，任一条不知道时退回 `word_ranges`（Rename 预览没有 marks，照旧）。`rows()` 里同一组同一文件里相邻、同一行的用处只出一行。测试：`usage_ranges_in_rows`。Xvfb 实测 nowinandroid 的 `timeZoneMonitor` 参数。
- 剩下：`git grep --column` 每行只给第一处，`foo(foo)` 这种一行两处用处只算一条；要列全得在 `usages_in_file` 里对每行再找一遍整词。
