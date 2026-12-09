---
id: ux-completion-kotlin-property-icons
title: 体验：补全里 Kotlin 的 val / var 属性和局部变量用 Android Studio 的图标
features: "代码补全"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-kotlin-property-icons
pr: 442
claimed: 2026-12-09
files:
  - src/index/symbols.rs
  - src/index/locals.rs
  - src/domain/completion.rs
  - src/infra/index_code_model.rs
  - src/ui/completion.rs
  - assets/as-icons/src/
---

## 要做什么

Android Studio 补全列表里 Kotlin 属性按 `val` / `var` 画不同图标（IntelliJ `KotlinIconProvider`：属性 `val` 用紫色圆圈 v 的 `FIELD_VAL`，`var` 用紫色方块 v 的 `FIELD_VAR`；局部 `val` 用橙色方块 v 的 `VAL`，局部 `var` 用平台的 Variable 图标）。Junction 把 Kotlin 属性都画成 Java 的 Property（圆圈 p），局部变量都画成 Variable，和 AS 对不上。

## 进度

- 2026-12-09：做完。
  - 图标：从 IntelliJ 的 Kotlin 插件（`plugins/kotlin/base/resources/.../icons/expui/`）拷了 `fieldValue`、`fieldVariable`、`value`（含 `_dark`）到 `assets/as-icons/src/field-value`、`field-variable`、`value`，`tools/as_icons.py` 生成 `as_icons::FIELD_VALUE` / `FIELD_VARIABLE` / `VALUE`。
  - 索引：`index/symbols.rs` 给 Kotlin 属性（`property_declaration`、构造器里的 `val x`）的 `Symbol.detail` 记 `"val"` / `"var"`（新函数 `binding_keyword`）。`detail` 别的读者只看类（`object` / `abstract` / `annotation`），不受影响。项目索引和库索引的 `CACHE_VERSION` 都加了一（升级后第一次打开会重建索引）。
  - 局部变量：`index/locals.rs` 的 `visible` 改为返回 `Visible { name, param, read_only }`，Kotlin 的 `val` / `var` 从声明的关键字取，解构往上找两层，`for` 循环变量算 `val`。
  - 补全：`domain::completion::Candidate` 加 `read_only`，`infra/index_code_model.rs` 的局部、本文件、成员、声明几条路都填上；`ui/completion.rs` 把它放进补全项的 `data`（`junction_read_only`），`item_icon` 照 KotlinIconProvider 画：属性 val → FIELD_VALUE、var → FIELD_VARIABLE，局部 val → VALUE，局部 var 仍是 Variable。
  - 测试：`kotlin_properties_keep_val_or_var`（symbols）、`kotlin_locals_keep_val_or_var`（locals）。
  - 没做：语言服务器给的候选（装了 kotlin-lsp 时）还是按 LSP 的种类画；扩展函数、`suspend` 函数的图标也还没分。
