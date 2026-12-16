---
id: perf-java-brace-typing
title: 大文件里 Java 打 { 卡 12 ms：去掉注释剥离的平方复杂度，语境查询批量做、文本比较走 O(1) 快路径
features: 49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-java-brace-typing
pr: 597
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs, vendor/gpui-component/src/highlighter/highlighter.rs, vendor/gpui-component/src/input/syntax_context.rs
---

## 要做什么

用探针（2.8 万行、800 KB 的文件，release，语境查询换成 O(1) 的假实现）量每个按键的耗时：Kotlin、Java 大多数按键在 0.1 ms 左右，
只有 Java 里打 `{`（以及 `{` + Enter）要 12 ms。原因：

- `strip_c_comments` 每处理一个注释都对剩下的全文 `find("/*")`，注释多时是平方复杂度；`java_brace_pair` 对光标前 64 KB 调了三次。
- `java_brace_pair` 往回找外层 `{` 时每个括号单独问一次语境。
- 语境查询每次都要比较高亮器的文本和当前文本（`Rope` 的 `==` 是逐字节比较整个文档）。

## 进度

- 2026-12-16：完成。
  - 探针：2.8 万行的 Kotlin / Java 类，在方法中间打 `x ( " { } \n . < ? :`、Backspace、`{` + Enter，语境查询换成 O(1) 的假实现，release 下量 `replace_text_in_range`。
    只有 Java 的 `{` 慢（12 ms），其他都在 0.06–0.15 ms。
  - `strip_c_comments` 改成一遍扫描；`java_case_rule_body_end` 里每个 `;` 后面剥一遍剩余文本的写法换成只跳过开头注释的 `skip_c_comments`。
  - `java_brace_pair` 往回找外层 `{`：先收集光标前 64 KB 里的括号位置，从近到远每 32 个一批调 `mode.syntax_contexts_at`。
  - gpui-component `highlighter::same_text`：先 `ropey::extra::esoterica::ropes_are_instances`（同一个 rope 的未改动克隆，O(1)），不是再逐字节比较。
    高亮器的 `update_edits`、`apply_background_tree`、`syntax_contexts` 和原来的 provider 缓存都用它。`bench_syntax_context` 多打一列：之后的查询每次 5 µs，2 万行和 700 行一样。
  - 结果：Java 打 `{` 12 ms → 0.3 ms。新单测 `test_c_comment_stripping`（含 2 万个注释的线性检查）。
  - 没做：`kotlin_braces_balanced` 在 `{|}` 里按 Backspace 时仍把整份文本转成 String 再扫（O(文件)，800 KB 约 1 ms），只在这一种情况触发，先不动。
