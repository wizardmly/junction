---
id: java-grammar-gaps
title: "Java 里语法树断开的写法：参数的 `E @NotNull ... types`、带限定名的 record 模式；模式变量"
features: "编辑器：语法；代码导航；补全"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-grammar-gaps
pr: 766
claimed: 2026-12-25
files: src/index/symbols.rs、src/index/locals.rs、src/index/pattern_variables.rs（新）
---

## 要做什么

tree-sitter 的 Java 语法不认识几种合法的写法，语法树在那里断开：

- `String @NotNull ... names`（注解在 `...` 前）：1248 个 IntelliJ 源文件里 41 个有，这个参数不算声明；`PsiTreeUtil.java` 从那里起 81 个方法都不在类里。
- `case A.B(Type x)`、`o instanceof A.B(Type x)`：里面的变量不算声明。

解析前把语法不认识的部分换成空格（位置不变），和 Kotlin 的 `blank_type_annotations` 一样。
用我们自己的 `java_syntax`（和 IntelliJ 一致）说没错、tree-sitter 却有 ERROR 的文件来找漏掉的写法。

## 进度

### 2026-12-25

- 认领。
- `symbols::blank_unread`：解析 Java 前把语法不认识的部分换成空格：`...` 前的注解、`instanceof` / `case` 后 record 模式的限定名和里面的注解、`import module` 的 `module`。`symbols::readable` 按语言选（Kotlin 还是 `blank_type_annotations`）。索引缓存版本加一。
- `src/index/pattern_variables.rs`（新）：`pattern` 认出声明模式变量的名字，`seen_in` 按 JLS 6.3 算出它在哪些范围看得到（`&&` / `||` / `!` / `? :`、`if`、循环、`if (!(…)) return;` 之后），`shown` 给 Ctrl+Q。`locals::binding_of` / `width_at` / `visible_in` 用它，跳转、查找用处、改名、高亮、补全都跟着有了。以前模式变量完全不算声明。
- 核对：`java_syntax` 说没错、tree-sitter 有 ERROR 的文件，1248 个 41 → 0，IntelliJ 的 9836 个里只剩 5 种个别写法；3.3 万处跳转里变了 88 处，看过都是变好；补全里不再混进 `PsiTreeUtil` 的方法（以前当成顶层函数）。

没做（语法树只在那一处有错，没见到别的影响）：

- `case A _, B _ ->`（多个不命名的模式）、`super(…)` / `this(…)` 前有别的语句（Java 25）。
