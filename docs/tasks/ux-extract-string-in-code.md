---
id: ux-extract-string-in-code
title: Kotlin / Java 字符串上的 Extract string resource
features: 19. Android 资源、M7 Intentions
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-extract-string-in-code
pr: 621
claimed: 2026-12-17
files: src/index/extract_string.rs, src/index/mod.rs, src/index/types.rs, src/ui/file_editor/fixes.rs
---

## 要做什么

接着 ux-extract-string-resource：Android 模块的 Kotlin / Java 代码里，光标在字符串字面量上按 Alt+Enter 给 “Extract string resource”，照 AS 的 `AndroidAddStringResourceAction`（Java）和 `KotlinAndroidAddStringResource`：

- 复用 Extract Resource 对话框，写进 `strings.xml`。
- 字面量换成：所在类是 Context（Activity、Service、Application……）或 Fragment 的子类时 `getString(R.string.x)`；View 的子类时 Kotlin `context.getString(R.string.x)`、Java `getContext().getString(R.string.x)`；其他地方 `context.getString(R.string.x)` 并选中 `context` 让用户改（AS 在这里起一个模板变量）。
- 文件包名不是模块的 namespace 时补 `import <namespace>.R`。
- Kotlin 带 `$` 模板的字符串、Java 文本块、注解里的字符串、空串不给。

## 进度

- 2026-12-17：做完。
  - `src/index/extract_string.rs`：`literal_at(lang, text, offset, classes)` 找光标处的 `string_literal`（不要文本块、Kotlin 模板、注解参数、空串），读出取值（只读 `\"` `\'` `\\` `\$`，`\n` 原样留着，strings.xml 也这么写）；`receiver` 从所在类的父类出发、沿项目里的类往上找，碰到 `CONTEXTS` 里的名字是 `Receiver::Context`，以 View / Layout / Button 结尾的是 `Receiver::View`。`reference(kotlin, receiver, name)` 给出替换文字和要选中的 `context`。`types::super_names` 改成 `pub(super)` 复用。
  - `src/ui/file_editor/fixes.rs`：`android_module`（往上找带 Gradle 构建文件且有 `src/main/res` 的模块，namespace 用 `merged_manifest::build_values`，否则读 manifest 的 `package`）；`Choice::ExtractString` 打开 Extract Resource 对话框，确定后用 `with_imports` 换掉字面量并补 `import <namespace>.R`。
  - 和 AS 不同：Java 的 Fragment 也写 `getString`（AS 的 Java 版只认 Context，会起模板）；没有 Context 时 AS 起模板变量、列出作用域里的 Context 变量，这里只选中 `context`。
