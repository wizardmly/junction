---
id: sec57-safe-delete-constructor-parameter
title: Safe Delete：删字段时提议删掉只给它赋值的构造方法参数
features: 第 57 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec57-safe-delete-constructor-parameter
pr: https://github.com/wizardmly/junction/pull/349
claimed: 2026-12-01
files: src/index/safe_delete.rs, src/ui/file_editor.rs
---

## 要做什么

FEATURES.md 第 57 节 ⬜ 行里的 “构造方法里只用来给被删字段赋值的参数”：照 IntelliJ，删掉 Java 字段和它的赋值后，构造方法里因此不再用到的参数，接着提议删掉（连同调用处的实参）。

## 进度

- 2026-12-01：
  - IntelliJ 删字段时，赋值语句右边是构造方法参数、且这个参数在构造方法里只用于给该字段赋值，就加一个 `SafeDeleteParameterCallHierarchyUsageInfo`，弹出方法选择框问要不要把参数也删了。
  - `index::safe_delete::freed_parameter(lang, old, new, assignments, removed)`：从删掉的赋值行找右边的标识符，在删后的文本里用 `change_signature::signature_at` 找所在构造方法和同名参数，`uses` 为空（且不是 Kotlin 的 `val` 参数）就返回它。
  - `FileEditor::safe_delete` 删完字段后调 `safe_delete_parameter`，复用删参数的确认框和改调用处的逻辑。每次只处理第一个这样的参数。
