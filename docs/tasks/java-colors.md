---
id: java-colors
title: "Java 代码的颜色照 IntelliJ"
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-colors
pr: 759
claimed: 2026-12-25
files: [src/index/java_syntax/, src/theme.rs, src/ui/file_editor.rs, vendor/gpui-component/src/highlighter/]
---

## 要做什么

Java 仍用 tree-sitter 的查询，和 docs/tasks/kotlin-colors.md 之前的 Kotlin 有一样的问题：`true` / `false` / `null` 是常量色而不是关键字色，`super` 是函数色，字段的声明没有颜色，`record` / `var` / `yield` 等上下文关键字不看位置，Javadoc 的标签没有区分，代码没写完时后面的颜色会乱。

用 `index::java_syntax` 的词法和解析结果给颜色，接到 `LanguageRegistry::register_token_colors("java", …)`；照 IntelliJ 的 `JavaHighlightingLexer`、`JavaFileHighlighter` 和 `HighlightNamesUtil`（声明的名字），用 IntelliJ 的 PSI 核对。

## 进度

### 2026-12-25

- 认领。
- `index::java_syntax::colors`：关键字、数字、字符串和转义来自词法，上下文关键字（`var`、`record`、`sealed`、`non-sealed`、`permits`、`yield`、`when`）按解析后的位置；注释从词法单元之间的空隙里找，`javadoc.rs` 找 Javadoc 里的标签、`@param` 的名字、引用和 HTML。
- `names.rs`：解析器边走边记声明（`declares`，连同它有效的范围）、用到的名字（`uses_name` / `uses_member` / `uses_type` …）、赋值（`writes`）和 lambda、匿名类、类的范围，回退时一起退掉（`NamesMark`）。解析完由 `Lookup` 在文件里找声明：字段和静态字段、静态方法、类型参数；同一个文件里父类的成员也算（`inherited`，`private` 的除外）；重新赋值过的变量带下划线，lambda / 匿名类里用到的外部变量有自己的颜色。
- 文件里没有声明的按样子猜：`Upper.call()` 是静态方法，`Upper.x`、`R.a.b`、`UPPER_CASE`、`case X` 是静态字段，`x.y` 是字段，静态导入的名字按用法。
- 颜色照新 UI 的方案：普通方法调用和构造函数调用是普通颜色，静态方法调用只有斜体，这和 Kotlin 现在的函数色不同。新样式 `function.static`、`variable.captured`、`variable.reassigned`、`comment.doc.markup`、`comment.doc.reference`，`ThemeStyle` 加了背景色。
- 核对：用 Kotlin 编译器 jar 里的 IntelliJ PSI 解析引用，按 `JavaNamesHighlightVisitor` 的规则写了个 Java 程序输出每段的颜色，和这里逐段比较（它解析不了的引用不算）：1248 个完整文件 1203 个一致，插入没写完的成员和语句的 5027 段 4849 段一致，随机弄坏的 10984 段 10761 段一致。差的几乎都是从别的文件继承来的字段和静态方法。语法错误的结果和之前完全一样。平均每个文件约 0.05 毫秒。
- 没做：要查别的文件才知道的颜色（docs/tasks/java-reference-colors.md）；没有初值的局部变量只在 `x++` / `x += …` 时算重新赋值（IntelliJ 看控制流）；`///` 仍当普通注释（IntelliJ 在 Java 23 起当 Markdown 文档）；同名重载里有静态也有非静态时按最后一个声明；有 `module` 声明的文件只有一部分颜色。
