---
id: ux-fold-regions-like-intellij
title: Kotlin / Java 的折叠区照 IntelliJ 的折叠规则挑，不再是“所有跨三行的语法节点”
features: 代码折叠
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-fold-regions-like-intellij
pr: 480
claimed: 2026-12-10
files: vendor/gpui-component/src/highlighter/fold_rules.rs（新）, vendor/gpui-component/src/highlighter/input_adapter.rs, vendor/gpui-component/src/highlighter/mod.rs（一行）, vendor/gpui-base/src/input/editor/display_map/fold_placeholder.rs
---

## 要做什么

现在 tree-sitter 里每个跨三行以上的具名节点都是折叠区。nowinandroid 的 Kotlin 文件里一千多个这样的区域 IntelliJ 根本不折：函数体里的整段语句（`statements`）、单个参数、属性声明、`when` 分支、调用链等。它们大多没有占位符，折起来时露出首尾两行；Ctrl+- 会先折这些区域，而不是外层的函数体；Expand to Level 也把它们算成一层。

照 IntelliJ 的折叠规则只折这些：

- Kotlin（`KotlinFoldingBuilder.needFolding` / `getRangeToFold`）：import 列表、块注释 / KDoc、类体、lambda、主构造函数、多行字符串、lambda 以外的 `{ }` 块（函数 / getter / setter 体，if / else / for / while / try / catch / finally / init / 次构造函数）、`when` 的 `{ }`、两个参数以上的跨行调用和注解的参数表（从 `(` 起）、表达式体函数（从 body 前最近的换行处起）。
- Java（`JavaFrontendFoldings` / `JavaBackendFoldings`）：import、块注释、方法 / 构造函数 / 初始化块 / lambda 的体、至少有一条语句的控制流块和 switch 体、类体（文件里唯一的顶层类除外）、匿名类、注解参数表、文本块、record 头。
- 其他语言不变。

占位符补全：lambda `forEach { x -> ... }` 从 `{` 折成 `{...}`（以前 `{` 不在行尾就没有占位符）；Kotlin 多行字符串 `"""首行 ..."""`，Java 文本块 `"""首行...`；参数在前面几行结束、body 换行的表达式体函数 `): T = {...}`。

## 进度

- 2026-12-10：做完。
  - 新文件 vendor `gpui-component/src/highlighter/fold_rules.rs`：`has_rules(language)`（kotlin / java）和 `fold_rows(language, node) -> Option<(首行, 末行)>`。`input_adapter.rs` 的 `extract_fold_ranges*` 多传语言名，有规则的语言只收 `fold_rows` 给的区域（仍要跨三行），其他语言照旧收所有跨三行的节点；`last_row` 挪到 fold_rules 里共用。
  - tree-sitter-kotlin-sg 的节点名：`import_list`、`multiline_comment`、`class_body` / `enum_class_body`、`lambda_literal`、`primary_constructor`、`string_literal`、以 `{` 开头的 `function_body` / `control_structure_body`；`anonymous_initializer`、`secondary_constructor`、`try_expression`、`catch_block`、`finally_block`、`when_expression` 自己带 `{ }` 记号，取 `{` 到配对 `}` 的行（`braces()`）；调用和注解的参数表是 `call_suffix` / `constructor_invocation`（在 `annotation` 里）下面的 `value_arguments`。表达式体函数的起点照 `getRangeToFold`：body 和 `fun` 同一行就是那一行，body 换了行就是 `=` 那行，`=` 自己起一行就是它前面那个记号的末行，参数表跨行就是参数表那行。
  - Java 的类体：`program` 下面只有一个类型声明时不折（`addFrontendFoldsForClass`），内部类、匿名类都折；`block` 在方法 / 初始化块 / lambda 里总是折，控制流里要有语句。
  - `fold_placeholder.rs`：括号规则改成找首行最后一个没配对的开括号（跳过字符串和 `//` 注释，`last_open()`），不再要求它在行尾；新加 `PlaceholderKind::RawString`（Kotlin `"""首行 ..."""`，Java `"""首行...`，照 `getTrimmedFirstLineOfString` 和 `visitLiteralExpression`）；表达式体补上首行是 `): T =` 的情况。
  - 摸底工具（没提交）：把 `fold_rules.rs`、`fold_placeholder.rs` 拷进临时 crate 跑 nowinandroid / compose-samples / IntelliJ 的几个 Java 文件，列出没有占位符的折叠区：Kotlin 从一千多个降到 7 个（都是 tree-sitter 把 `@Composable (() -> Unit)?` 参数类型解析出错的地方），Java 0 个。`fold_placeholder` 的 7 个单元测试也在临时 crate 里跑过（vendor crate 本机离线跑不了）。
  - Linux 实测（Xvfb，nowinandroid 的 OfflineFirstNewsRepository.kt）：Expand All to Level ▸ 2（Ctrl+Shift+NumPad * 2）后类体、方法都展开，方法里的调用参数折成 `(...)`；70 行 Ctrl+- 显示 `changeListFetcher = {...},`；84 行 Ctrl+- 只折 `getNewsResourceIds(...)`，后面的 `.first()` / `.toSet()` 照常显示。
  - 没做：Ctrl+- 仍按行找折叠区（光标所在行开头的区域优先），IntelliJ 按偏移找——光标在 `return call(` 的 `(` 前面时 IntelliJ 折外层函数体，Junction 折这行的参数表。

