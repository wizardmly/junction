---
id: ux-enter-java-cases
title: Enter 对照 IntelliJ 的 JavaEnterActionTest 补漏：`*/` 后的缩进、Javadoc `@param` 说明换行对齐
features: 编辑器 Enter
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-java-cases
pr: 591
claimed: 2026-12-13
files: vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

把 IntelliJ `JavaEnterActionTest` 里用默认设置的 31 个内联用例跑一遍现在的 Enter（23 个一致），补其中常见的：

- 块注释 / 文档注释结尾 `*/` 后面按 Enter，新行的缩进按注释开头那一行，不按 ` * */` 那一行多出的一格（testAfterDocComment、testBetweenComments）；
- Javadoc 里 `@param 名字  说明` / `@throws 类型  说明` 这一行按 Enter，新行的文字对齐到说明开头（JD_ALIGN_PARAM_COMMENTS / JD_ALIGN_EXCEPTION_COMMENTS 默认开；testInsideJavadocParameter、testFirstLineOfJavadocParameter）。

## 进度

- 2026-12-13：vendor `state.rs`：
  - 新 `indent_after_comment_end()`：C 风格语言里光标前这一行（去掉行尾空格）以 `*/` 结尾且以 `*` 开头时，往上最多 500 行找有 `/*` 的那一行，用它的缩进；`enter()` 默认换行时先试它，再用 `indent_of_next_line()`。
  - `comment_on_enter()` 的 `*` 行分支：Java 文档注释里，模块级新函数 `javadoc_description_column(line)` 找到 `@param` / `@throws` / `@exception` 后名字之后说明的起始列，光标在它之后时新行写 `*` 加补到这一列的空格。
  - 新单测 `test_enter_after_java_enter_action_cases`。
- 对照方法：从 IntelliJ `JavaEnterActionTest.java` 里抽出没有改设置的 `doTextTest("java", """…""", """…""")` 用例（31 个，文本块按 Java 规则去掉公共缩进和行尾空格），用和 Kotlin 一样的临时 probe（Java：4 格缩进、8 格续行、参数对齐）跑。一致 23 → 26；Kotlin enterHandler 数据保持 166 / 197。还不一致的 5 个：testBreakingElseIfWithoutBraces（`else {| if (bar())` 补 `}` 时应把下一行的 `quux();` 一起移进去）、testEnterInsideTryWithResources（资源对齐到 `(` 后）、testIdea115696（`"foo" +|)` 后应续行缩进）、testSCR1696_3（`for(;|;)` 续行缩进）、testFirstLineOfJavaDocParameterMarkdown（Java 23 的 `///` 文档注释，AS 项目一般用不到）。
