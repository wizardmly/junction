---
id: kotlin-java-private-in-file
title: 补全不列同一个文件里别的类的 private 成员
features: 编辑器 › 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-java-private-in-file
pr: 755
claimed: 2026-12-24
files:
  - src/infra/index_code_model.rs
  - src/domain/completion.rs
---

## 要做什么

- 一个文件里有几个类时，在类外面写 `Half().`，补全列出了 `Half` 的 `private val x`，选了编译不过。2026-12-19 做的只管别的文件里的 private 成员，同一个文件里照旧都列。
- 照 IntelliJ（`completion/testData/basic/common/visibility`）：Kotlin 的 private 成员只在声明它的类里面列出，伴生对象的算外面那个类的；protected 在不相关的类和顶层函数里也不列，同一个文件也一样。Java 的 private 在同一个顶层类里都能用，另一个顶层类里不列。

## 进度

### 2026-12-24

- 认领。
- `CodeContext::classes`：光标外面的类（`Outer.Inner` 这样的全路径，从正在编辑的文本取）；`IndexCodeModel::in_reach_of_private` 用它判断同一个文件里的 private 成员，Java 只比顶层类。protected 原来跳过同一个文件，现在一样看 `CodeContext::inherited`。
- 测试 `a_class_of_the_file_keeps_its_private_members`（照 IntelliJ 的 visibility 用例）、`a_java_files_private_members_are_its_top_level_classes`；原来断言“自己文件里都列”的用例按 IntelliJ 改了。
- 核对：真实代码里 3333 处补全只有 2 处变少，都是同一个 Java 文件里另一个顶层类的 private 成员；耗时不变。Linux 单测 + Xvfb 实测，Windows / macOS 需真机验证。
- 没做：IntelliJ 连按两次 Ctrl+Space 会把够不着的也列出来，Junction 没有第二次补全。
