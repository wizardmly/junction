---
id: ux-complete-statement-kotlin-cases
title: Complete Current Statement 对照 IntelliJ 的 Kotlin 用例补漏
features: Complete Current Statement
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-statement-kotlin-cases
pr: 580
claimed: 2026-12-12
files: src/domain/complete_statement.rs, docs/FEATURES.md
---

## 要做什么

把 IntelliJ `K2SmartEnterTest` 的 135 个 Kotlin 用例逐个跑一遍 `complete_statement::complete`（测法同 ux-complete-statement-java-cases），挑不靠语义就能做对的几类修掉（函数体、属性的 getter / setter、`object :` 表达式体、参数列表等）。

## 进度

- 2026-12-13：测法同 ux-complete-statement-java-cases：从 IntelliJ `K2SmartEnterTest.kt` 里用脚本抽出 `doFunTest` / `doFileTest` 的前后文本（`doFunTest` 照测试包进 `fun method() {` 和 `//----` 行，`trimIndent` / `prependIndent` 照 Kotlin 的规则），临时的 `#[ignore]` 探针逐个调用 `complete(ImportStyle::Kotlin, …)`。改之前完全一致 / 只差空格 / 不一致是 87 / 13 / 34，改之后 105 / 13 / 16，原来一致的没有变坏；Java 用例照旧（不一致 51）。
- 改动都在 `src/domain/complete_statement.rs`：
  - `Ctx::accessor` + `in_property`：属性（上面缩进更少的一行有 `val` / `var`）下的 `get(` / `set(`，去掉修饰符后判断；`set` 参数为空时用 `value`（IntelliJ `KotlinPropertySetterParameterFixer`）；后面没东西时补块，已有 `{` 时进块里。
  - `statement`：`= object …` 没有 `{` 时补块。
  - `simple`：Kotlin 的 `foo(` / `foo(1,` 后面没有下一行或下一行是 `}` 时，去掉末尾逗号、补上右括号，光标停在右括号前。
  - `function`：`fun (` 改成 `fun(`。
  - `condition`：`when ({` 这种括号没关、行末是 `{` 的，进块里。
  - `complete`：光标行以 `val` `var` `fun` `class` `if` `for` `while` `return` `throw` `try` 和访问修饰符等开头时，不再往上找没关的括号（`statement_start`）。Xvfb 实测时发现：`set(` 没写完，在下一行 `val o = object : I` 上补全会把两行当成一条，补成 `set(val o = object : I) {}`。
- 原有单测里匿名函数的期望从 `fun (` 改成 `fun(`；新单测 `kotlin_cases_after_intellij`。
- 剩下没做（16 个）：给没初始化的超类补 `()`（要知道是类还是接口，7 个）、尾随 lambda 参数（要知道参数类型）、`catch(` → `catch (` 这类重新格式化、`String.to("123"` 补完后开新行、`do while (true|` 括号没关的那一个（见 ux-complete-statement-kotlin-do-while）。
- Linux Xvfb 实测：`set(` 补成 `set(value) {` 光标在块里；`val o = object : I` 补对象体，`set(` 没写完时也不会被并进去。
