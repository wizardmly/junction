---
id: kotlin-colors
title: "Kotlin 代码的颜色照 IntelliJ，代码没写完时也不乱"
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-colors
pr: 758
claimed: 2026-12-25
files: [src/index/kotlin_syntax/, src/theme.rs, src/ui/file_editor.rs, vendor/gpui-component/src/highlighter/]
---

## 要做什么

Kotlin 的颜色来自 tree-sitter 的查询，和 IntelliJ 差很多：

- `return x.y { … }` 整行是关键字色；`is` / `in` / `as` / `!in` 不是关键字色；`get` / `set` 是函数色；`constructor` / `init` 没有颜色；`it` 是关键字色（应是粗体）。
- KDoc 和普通注释一个颜色，标签和链接没有区分；`var` 的名字没有下划线；类型参数、标签、具名参数没有自己的颜色；枚举项和顶层属性不是斜体；lambda 的花括号不是粗体。
- 代码没写完时，后面几行的关键字和名字颜色会乱。

照 IntelliJ 的 `KotlinHighlighter`（词法）和不需要解析引用的几个 `HighlightingVisitor`（`BeforeResolve…`、`Declaration…`、`AnnotationEntry…`、`NamedArguments…`）来，用 `index::kotlin_syntax` 的词法和解析结果；用 Kotlin 编译器 jar 里的 PSI 逐个核对。引用（调用、属性）要解析才知道的颜色另做。

## 进度

### 2026-12-25

- 认领。
- `index::kotlin_syntax::colors`：词法的颜色来自词法（软关键字用解析后的类型，所以叫 `data` 的参数不是关键字），名字的颜色由解析器边走边记（`Parser::styled`，回退时一起退掉；`Inside` 记着在不在 lambda、访问器、类里）。`file_colors` 给 `.kt`，`script_colors` 给 `.kts`，`colors` 给只知道语言不知道文件名的预览：没有 `package`、当文件读有“Expecting a top level declaration”、当脚本读错误更少时才当脚本。
- `kdoc.rs`：照 `KDoc.flex` 找标签和链接，照 `KDocLinkParser` 查链接里的错误；上一个任务差的 7 个也一致了。
- vendor：`LanguageRegistry::register_token_colors(名字, 函数)`，有就代替语法查询；按准确的名字查，所以 `kt` / `kts` 各用各的，折叠和编辑仍用 tree-sitter 的树。结果按文本缓存，编辑后第一次画时算一次；超过 256 KB 用原来的查询。`SyntaxColors` 加了 `argument`、`label.name`、`type.parameter`、`variable.mutable`、`comment.doc.tag`、`comment.doc.link`，`ThemeStyle` 加了下划线。编辑器的语言名因此可能是 `kt` / `kts`，比较语言时用 `FileEditor::language`，不要直接读 `language_name()`。
- 普通代码的文字颜色：以前是界面文字的颜色（深色 `#DFE1E5`），IntelliJ 的方案是 `#BCBEC4`；改在 vendor 的 `Editor`，Diff / Merge、粘性行、Recent Locations 用 `Palette::editor_text`。
- 核对：用 Kotlin 编译器 2.4.0 里的 PSI，按 IntelliJ 几个 visitor 的规则写了个 Java 程序输出每段的颜色，和这里逐段比较：写完的 2529 个、没写完的 6135 个 `.kt` 全部一致；随机弄坏的 20000 个 `.kt` 差 13 个（都在损坏的注释附近），5598 个 `.kts` 全部一致。`it` / `field` 的粗体在 IntelliJ 里靠解析引用，这里按位置判断，没有核对。平均每个文件约 0.1 毫秒，语料里最大的文件约 20 毫秒（大文件走原来的查询）。
- 没做：引用的颜色（docs/tasks/kotlin-reference-colors.md），Java（docs/tasks/java-colors.md）。vendor 的 `gpui-component` 自己的测试缺素材文件编译不了，这个接口的测试放在 `file_editor.rs`（`kotlin_and_java_are_highlighted_by_their_parsers`）。
