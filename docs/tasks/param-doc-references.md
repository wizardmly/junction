---
id: param-doc-references
title: 文档注释里的名字算引用（@param、方括号链接、{@link}）
features: "代码导航：Go to Declaration、Find Usages；重构：Rename"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/param-doc-references
pr: 765
claimed: 2026-12-25
files: src/index/doc_references.rs（新）、src/index/doc_links.rs（新）、src/index/locals.rs、src/index/nav.rs、src/index/service.rs、src/ui/file_editor/caret_usages.rs
---

## 要做什么

KDoc 的 `@param name`、`[name]` 和 Javadoc 的 `@param name`、`@param <T>` 在 IntelliJ 里是引用：
改参数或泛型参数的名字时跟着改，Find Usages 列出来，Ctrl+点能跳到参数，光标停在参数上时也高亮。
现在 `locals::resolve` 只看代码，改名以后注释里还是旧名字。

注意 `Local::uses` 也给 Inline Variable 用，注释里的位置要另外放。先确认 IntelliJ 的用处分组叫什么。

## 进度

### 2026-12-25

- 认领。
- `src/index/doc_references.rs`：文档注释里的名字（`DocName`：位置、是不是 `@param` 的、是不是一串里的第一个）。`local` 找它指的参数 / 泛型参数，`uses_of_local` 反过来找一个参数在注释里的位置，`is_at` 问某处是不是这样的名字。名字从 `kotlin_syntax::doc_names`、`java_syntax::doc_names` 来，和语法着色用同一个解析。
- `src/index/doc_links.rs`：`definitions` 照 IntelliJ 的顺序找链接指的声明：注释所属的声明和参数、外面的类（连父类、伴生对象）、import、包；类优先于函数，函数优先于属性；`actual` 优先于 `expect`；Java 按括号里的类型挑重载，`UtilsKt#f` 是 Kotlin 的顶层函数。`nav::definitions` 在 JVM 文件里遇到这种名字就用它的结果，找不到也不再按名字猜。
- `locals::resolve` 从注释里的名字也能找到参数，`Local::uses_and_docs` 是代码里的用处加注释里的（Inline Variable 只用 `uses`）。
- 查找用处：`nav::usages_in_file` 不再跳过这些名字，`usage_types::usage_type` 归到 “Usage in comments”（`UsageTypeGroupingRule`）；改名：`nav::mark_other_symbols` 把指向本声明的标成代码，别的还是普通文字；`SameSymbol::other_at` 对注释里解析不到的名字不算自己的。
- 类的私有成员：类上方的文档注释也在它的范围里（`nav::private_lines`）。
- 顺带修好：Kotlin 主构造里不带 `val` / `var` 的参数以前当成类成员，查找用处、改名、高亮找不全。
- 核对：Kotlin 两万处、Java 6700 处真实注释里的名字和以前按名字找的逐类比对；代码里的跳转（4.3 万处）和补全抽样与以前一致。

没做：

- Change Signature 改参数名时 `@param` 不跟着改。
- Safe Delete 里注释中的引用还是列在 “occurrences in comments and strings”。
- 包名那几段（`com.example`）不能点。
- Java 参数里写 `E @NotNull ... types` 时语法树从那里断开，后面的方法不在类里（`PsiTreeUtil#hasErrorElements` 因此找不到），另做。
