---
id: syntax-error-places
title: "Java 语法错误的波浪线画在代码没写完的地方"
features: Problems
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/syntax-error-places
pr: 756
claimed: 2026-12-24
files: [src/index/java_syntax/, src/infra/tree_sitter_syntax.rs, vendor/gpui-base/src/input/base/]
---

## 要做什么

（这个任务只做 Java，Kotlin 在 kotlin-syntax-error-places。）

Java / Kotlin 打字打到一半时，红色波浪线常画在别的地方：方法写到一半，标在整个类的第一行（`Unexpected tokens: class Foo : …`）；`val x =` 标在下一个声明的 `=` 上；一处没写完还会多标出好几处。IntelliJ 只在没写完的那个地方标一处，提示写缺什么（`';' expected`、`Expression expected`）。

- 位置：上一个 token 的结尾；一个声明、一个函数体里的错误不影响别的。
- 提示文字照 IntelliJ。
- 用 IntelliJ 自己的解析测试数据（`java-tests/testData/psi/parser-*`）和真实代码里插入没写完的语句核对。

## 进度

### 2026-12-24

- 认领。
- 先量：把没写完的代码插进真实文件，用 IntelliJ 自己的解析器（Kotlin 编译器的 jar 里带着 Java 和 Kotlin 两个）给出答案再比。原来的 tree-sitter ERROR / MISSING 几乎从不在它标的位置，三四成在别的行；1498 个没有错误的 Java 文件有 41 个误报。
- 从 tree-sitter 的解析日志里找“第一次读不下去的地方”试过，不行：它把关键字当名字收，常常晚一个 token。
- 改成照 IntelliJ 的 Java 解析器（`java/java-syntax`，Apache 2.0）写一遍，只找错误、不建树：`index::java_syntax`，`syntax_errors(text)` 给出位置和提示。文件和它的一一对应：`lexer`、`references`、`declarations`、`statements`、`expressions`。
  - 空范围的错误在上一个 token 后面（空白之前）；`Parser::greedy` 的那几处在下一个 token 前面。同一处只留第一个，和 PsiBuilder 一样。
  - 方法体先跳过、之后单独解析，所以里面的错误出不来（`balanced`，`{` 对应的 `}` 事先算好，嵌套很深也不慢）。
  - 递归太深（`DEPTH`）或重试太多（`TRIES`）、`module-info` 返回 None，退回 tree-sitter。
- `infra::tree_sitter_syntax`：Java 用它；空范围标后面一个字符，在行尾就标行尾后一格（IntelliJ 的 `endOfLine`）。
- 编辑器（vendor/gpui-base）：错误在行尾时那里没有字，波浪线一直没画出来；现在单独画一格（`layout_line_end_squiggles`）。鼠标在行尾之后不再弹出前一个符号的文档，只有那一格里弹出错误。
- 核对：5027 个没写完的文件位置和提示全部一致；没有错误的文件没有误报；另外随机改坏 11943 个，11796 个一致，剩下的几乎都是 `case 1, :` 的提示措辞（74 个）、`import module` 和字符串模板（旧语言级别）这几种。IntelliJ 自己的测试数据 499 个里 470 个一致，其余是代码片段或别的语言级别的。每个文件约 0.02 毫秒（tree-sitter 约 0.3 毫秒）。
- 在 Linux 的真实窗口里试过，Windows 没试。
- 没做：非法转义、太长的字符字面量、`Not a statement` 这些 IntelliJ 由高亮（不是解析器）报的错误；`Object @NotNull ... args` 不再误报，但 tree-sitter 还是读不懂它，结构视图等仍受影响。
