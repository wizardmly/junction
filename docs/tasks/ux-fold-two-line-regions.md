---
id: ux-fold-two-line-regions
title: Kotlin / Java 两行的区域也能折（两个 import、两行的块），同 IntelliJ
features: 代码折叠
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-fold-two-line-regions
pr: 484
claimed: 2026-12-10
files: vendor/gpui-component/src/highlighter/fold_rules.rs, vendor/gpui-base/src/input/editor/display_map/fold_placeholder.rs
---

## 要做什么

折叠区要跨三行以上才算，所以只有两个 import 的文件打开时 import 不折（IntelliJ 会折成 `import ...`），两行的 `fun f() {` / `}`、`= runTest {` / `}` 也折不了。IntelliJ 的 `KotlinFoldingBuilder.appendDescriptors` 只要求折叠范围里有一个换行。

- 有折叠规则的语言（Kotlin、Java、XML）跨两行就能折。
- 两行的区域折起来没有占位时丢掉：两行都留着，折了等于没折。
- 其他语言照旧要三行以上。

## 进度

- 2026-12-10：
  - `fold_rules::min_extra_rows` 对 `has_rules` 的语言都返回 1（上一个任务里只有 XML）。
  - `fold_placeholder::prefer_brace_bodies` 先去掉跨两行、`fold_placeholder` 为 `None` 的候选；全量和增量提取折叠区都经过它。单测 `two_line_folds_stay_only_with_a_placeholder`（vendor 的测试离线跑不了，在草稿 crate 里跑过）。
  - 草稿 crate 扫 nowinandroid + compose-samples 的 Kotlin：多出 44 个两行 import 列表、55 个表达式体函数、2 个 if / else 体、3 个 lambda、1 个块注释；新多出的 8 个没有占位的（tree-sitter 解析出错处）被丢掉，没占位的总数不变（7 个）。
  - 默认折叠 import 不用改：`default_fold_lines` 给第一行 import，现在两行的 import 列表也有折叠区了。
  - Linux 实测（Xvfb，nowinandroid 的 AndroidInstrumentedTests.kt）：打开时两个 import 折成 `import ...`。`cargo test` 973 个全过。
