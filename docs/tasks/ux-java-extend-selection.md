---
id: ux-java-extend-selection
title: Java 的 Extend Selection（Ctrl+W）照 IntelliJ 的 PSI 和 Selectioner 逐级扩大
features: 编辑器 › 基本编辑操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-java-extend-selection
pr: 524
claimed: 2026-12-12
files: src/index/kotlin_selection.rs, src/index/java_selection.rs, src/index/select_word.rs, src/index/mod.rs, src/ui/file_editor/editing.rs, docs/FEATURES.md
---

## 要做什么

接 ux-kotlin-extend-selection：Java 文件的 Ctrl+W 也照 IntelliJ 的 `SelectWordHandler` 和 Java 的 Selectioner（`java-frontback-impl/.../wordSelection`：BasicSelectioner、ReferenceSelectioner、MethodCallSelectioner、StatementGroupSelectioner、CodeBlockOrInitializerSelectioner、MethodOrClassSelectioner、FieldSelectioner、IfStatementSelectioner、ListSelectioner、LiteralSelectioner、DocCommentSelectioner、DocTagSelectioner 等）逐级扩大，用 IntelliJ 的测试数据（`java/java-tests/testData/codeInsight/selectWordAction`，77 组）对照。和 Kotlin 共用的部分（逐级找最小候选、整行、空白、单词、注释里的句子）抽到一起。

## 进度
- 2026-12-12：做完。
  - 抽出 `src/index/select_word.rs`：`Psi<K>`（节点、空白、高亮器的词元）、`extend_with`（照 `SelectWordHandler.doSelectWord`：调整光标、空白处理、逐层问候选取最小）和平台的公共 Selectioner（整行、空白行、单词、行注释 / 块注释、注释里的句子）。Kotlin 改成用它，57 组仍全过。
  - 新的 `src/index/java_selection.rs`：tree-sitter-java 的树转成 Java PSI 的形状（`PsiReferenceExpression`、`PsiMethodCallExpression`、`PsiTypeElement`、`PsiCodeBlock` / `PsiBlockStatement`、`PsiSwitchLabelStatement`、foreach 的参数、匿名类、注释归属），`candidates` 移植 Word / JavaWord / JavaToken / 注释 / Literal / Finally / ForHeader / If / List / MethodCall / Reference / TypeCast / Field / MethodOrClass / CodeBlockOrInitializer / StatementGroup / CaseStatements 各个 Selectioner。
  - tree-sitter 遇到没闭合的字符串会整段报 ERROR：在 ERROR 里把 `"` 到行尾（`"""` 到文件尾）补成字面量，和 Java 词法器一致。
  - 光标在文件末尾的空白、往上找不到元素时，IntelliJ 交给普通的选词动作，最后是全文；`extend_with` 照此返回全文。
  - 测试：`intellij_cases`（16 组 IntelliJ 数据）、`grows_like_intellij`；`intellij_test_data`（ignored，`JAVA_WS_DIR` 指向 IntelliJ 的 `java/java-tests/testData/codeInsight/selectWordAction`）跑全部 77 组：69 过，8 组不适用（stringTemplate1–7 是已删的 STR 模板，withFolding 要折叠，stringCamelHumps 要开驼峰选词）。比较时照 `checkResultByFile` 忽略行尾空白。
  - `editing.rs` 的 `extend_selection`：Java 文件也解析后走 `java_selection::extend`。
  - Linux Xvfb 实测：`System.out.println("Hello, " + name);` 的 `println` 上按 Ctrl+W 依次是 `println` → `println(…)` → `out.println(…)` → `System.out.println(…)` → 整条语句。
  - 剩下：编辑器的光标会落到选区末尾（IntelliJ 留在原处），和 Kotlin 一样。
