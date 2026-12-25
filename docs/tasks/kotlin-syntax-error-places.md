---
id: kotlin-syntax-error-places
title: "Kotlin 语法错误的波浪线画在代码没写完的地方"
features: Problems
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-syntax-error-places
pr: 757
claimed: 2026-12-25
files: [src/index/kotlin_syntax/, src/infra/tree_sitter_syntax.rs]
---

## 要做什么

syntax-error-places 的 Kotlin 部分。现在 Kotlin 的错误还是 tree-sitter 的 ERROR / MISSING 节点：方法写到一半，标在整个类的第一行；`val x =` 标在下一个声明的 `=` 上；一处没写完标出好几处。

- 照 IntelliJ 的 Kotlin 解析器（`KotlinParsing` / `KotlinExpressionParsing`）写一个只找错误的，和 `index::java_syntax` 一样，提示照它（`Expecting an element`、`Expecting a top level declaration` …）。
- 用 Kotlin 编译器 jar 里的解析器（`KtPsiFactory` 或 `PsiFileFactory`）在没写完的真实文件上给出答案，逐个核对；没有错误的文件不能有误报。

## 进度

### 2026-12-25

- 认领。
- 照 JetBrains/kotlin v2.4.0 的 `compiler/psi/parser`（Apache 2.0）写了一遍，只找错误、不建树：`index::kotlin_syntax`，`syntax_errors(text, script)` 给出位置和提示。文件对应：`lexer`（`Kotlin.flex`）、`types` 和 `declarations`（`KotlinParsing`）、`expressions`（`KotlinExpressionParsing`）。
  - 解析时记下一串 `Item`（节点开始、结束、缺东西、多东西），最后在 `finish` 里照 `PsiBuilderImpl.balanceWhiteSpaces` 算每一处在空白的前面还是后面：声明带上前面的注释（`Edge`），空的错误节点和空的 `CONSTRUCTOR_DELEGATION_CALL` 紧跟前一个 token（`left_bound`），同一处只留第一个。
  - 函数体和 lambda 先整个跳过、之后单独解析（IntelliJ 的 lazy / chameleon），里面的错误出不来；单独解析时看不到后面的换行，所以末尾没写完的字符串不算 “行尾”。
  - 软关键字先当名字，解析器问到时才当关键字（`Parser::at` 会改 `kinds`）；`?.` `?:` `!!` 按需要拆成两个 token（`join`）。
  - 名字只认字母（`\p{L}`）和数字，印度文字的元音符号不算，和 Kotlin 一样。
  - 递归太深（`DEPTH`）或重试太多（`TRIES`）返回 None，退回 tree-sitter。
- `infra::tree_sitter_syntax`：`TreeSitterSyntax::new(lang, path)`，`.kts` 按脚本解析（顶层可以写语句）。原来专门查 “硬关键字当值用” 的 `keywords_as_names` 不需要了，删掉。
- 核对（答案来自 Kotlin 编译器 jar 里 IntelliJ 用的同一个解析器）：6135 个没写完的文件、2529 个没有错误的文件（nowinandroid、compose-samples、kotlin-stdlib 等）位置和提示全部一致；随机弄坏的 25598 个（其中 5598 个 `.kts`）差 7 个，都是 KDoc 里没写完的链接（`[Foo.`、`@sample a.b.`）。每个文件约 0.05 毫秒，最大的 `_Arrays.kt` 15 毫秒。
- 在 Linux 的真实窗口里试过（`.kt` 和 `.gradle.kts`），Windows 没试。
- 没做：KDoc 链接里的错误（`Identifier expected`、`Closing bracket expected`）；非法转义、太长的字符字面量等 IntelliJ 不由解析器报的错误。代码没写完时的语法着色仍来自 tree-sitter，后面几行的关键字颜色会不对。
