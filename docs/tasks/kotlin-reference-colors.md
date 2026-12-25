---
id: kotlin-reference-colors
title: "Kotlin 里调用和引用的颜色照 IntelliJ"
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-reference-colors
pr: 760
claimed: 2026-12-25
files: [src/index/kotlin_syntax/, src/index/kotlin_reference_colors.rs, src/index/file_facts.rs, src/index/nav.rs, src/theme.rs, src/ui/file_editor/reference_colors.rs, vendor/gpui-component/src/highlighter/registry.rs]
---

## 要做什么

docs/tasks/kotlin-colors.md 做了不用解析引用就知道的颜色。剩下的要用索引解析（IntelliJ 的 `CallHighlighter`、`VariableReferenceHighlighter`、`TypeHighlighter`、Compose 插件的 `ComposableAnnotator`）：

- 调用现在都是函数色；IntelliJ 里成员函数和构造函数的调用是普通颜色，顶层和扩展函数是斜体，`@Composable` 的调用有自己的颜色。
- 对属性、`var`、类型参数、枚举项的引用用声明的颜色，`var` 的引用也带下划线；注解类的引用是注解色。
- 智能转换的背景色（这次没做，见 docs/tasks/kotlin-smart-cast-color.md）。

不能拖慢输入：在后台算，编辑后旧的颜色跟着文字移动。

## 进度

### 2026-12-25

- 认领。
- **文件自己就能说清的名字**：`kotlin_syntax/names.rs`。解析器边走边记（`Note`：参数、局部变量、类型参数、`import`、用到的名字、作用域从哪到哪），`names()` 得出每个名字是不是局部的，其余的由 `references()` 给出（`Used` 说它怎么用的：普通、成员、中缀、`::`、类型、`import`）。局部 `var`、类型参数当场上色。没查到声明的调用是普通颜色（以前是函数色）。语法错误的输出和原来逐字相同（7 组共 3.4 万段代码）。
- **其余的名字**：`index/kotlin_reference_colors.rs` 的 `colors()`。先看叫这个名字的所有声明（`of_all`）：样子都一样就不用认准是哪个；不一样再走 Go to Declaration 的 `nav::definitions_until`（样子已经一致就提前停）。`Looks` 记住读过的声明。DSL 的颜色照 `KotlinDslSemanticAnalyzer`：标记的全名算 hash 取四种之一。
- **接到编辑器**：`ui/file_editor/reference_colors.rs`。用编辑器控件已有的 `TextDecorationCollection`，它的范围跟着编辑移动，不用另写。停止输入 300 毫秒（IntelliJ 的 autoreparse 延迟）后在后台算；每个名字单独拿一次索引的读锁；新的一次开始时旧的在下一个名字处停下（`wanted`）。索引或别的文件变了只标记 `stale`，编辑器下次画出来时才算，所以没显示的标签页不花时间。超过 256 KB 的文件不算。
- 颜色名在 `registry.rs`（`function.composable`、`function.dsl1`…`4`、`function.extension`、`function.member`、`function.top`），值在 `theme.rs`。装饰盖在语法色上面，所以 Ctrl 悬停的链接改成画在装饰之后（`element.rs`）。
- **和 Kotlin 编译器核对**：用编译器解析 1453 个文件（Now in Android、Material 3、Compose UI、OkHttp、Okio、Ktor、Coil、Arrow、kotlinx-datetime），184978 个编译器能解析的名字里 98.6% 颜色一致；Now in Android 99.4%，Material 3 99.6%，Compose UI 桌面版 96.9%（差的主要是 `java.awt`，JDK 存根里没有这个模块）。
- **速度**：全部文件从 189 秒降到 40 秒，每个名字 0.19 毫秒，2395 个名字的 TimePicker.kt 0.9 秒。靠的是 `file_facts.rs`（一个文件的 import、注释范围、单词只算一次）、`kotlin_types` 的缓存在同一段文字上共用、`offset_of` 按块数换行。改动时先看这里：`keep(text)` 存在期间缓存有效，文字一变就失效。
- **顺带修的跳转**：`"$name"` 里的属性、`import` 的顶层函数、中缀调用、`(a + b).x` 和 `xs[0].x` 的接收者、`hashCode()` / `toString()`、`'a'.x`、`0x1L.x`。4.3 万处跳转的对比里 32 处更准，没有变差的；3333 处代码补全的结果不变。
- 坑：调用的名字若只找到同名的扩展属性，多半是真正的函数不在索引里（外部库没下载），这时不上色。
- Linux 实测深浅两套，Windows 需真机验证。
- 剩下的不一致主要是接收者类型推不出来的扩展函数（约 500 处）和 `Key(…)` 这样和类同名的函数（142 处）。
