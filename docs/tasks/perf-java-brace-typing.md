---
id: perf-java-brace-typing
title: 大文件里 Java 打 { 卡 12 ms：去掉注释剥离的平方复杂度，语境查询批量做、文本比较走 O(1) 快路径
features: 49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-java-brace-typing
pr:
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
