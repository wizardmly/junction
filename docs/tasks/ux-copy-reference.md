---
id: ux-copy-reference
title: Copy Reference（Ctrl+Alt+Shift+C）
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-copy-reference
pr: 646
claimed: 2026-12-18
files: [src/domain/copy_reference.rs, src/index/reference.rs, src/ui/file_editor/editing.rs, src/ui/copy_path.rs, src/ui/workspace/files.rs, src/ui/keymap.rs]
---

## 要做什么

照 IntelliJ 的 CopyReferenceAction（Edit › Copy Path/Reference › Copy Reference，Ctrl+Alt+Shift+C）：
编辑器里光标在声明名或引用上时复制它的限定名（Java / Kotlin：`pkg.Outer.Inner`、`pkg.Cls#member`，
Kotlin 属性用 getter 名、顶层函数用文件 facade `FileKt`），否则复制 `项目相对路径:行号`；
状态提示 “Reference to 'X' has been copied”。Copy Path/Reference 弹窗里加一行 “Copy Reference”。

## 进度

- 2026-12-18：做完。
  - `domain::copy_reference`：`Scope` / `Decl`，`qualified_name` 按 IntelliJ 的两个 QualifiedNameProvider 拼名字（类型用 `.`，成员用 `#`；Kotlin 属性 `getter_name`，无 getter 的 `private` / `const` / `@JvmField` 用字段名，companion 的字段挂到外层类；顶层声明用 `kotlin_facade`，认 `@file:JvmName`）。
  - `index::reference`：`qualified_name_at` 用 tree-sitter 找 offset 处的标识符是不是某个声明的名字（Kotlin：class / object / companion / typealias / enum_entry / function / property / 带 val、var 的 class_parameter；Java：类型、方法、构造函数、注解元素、枚举常量、字段），往上收集外层类；中间隔着函数体、lambda、匿名类、枚举项的类体就是局部，返回 None。`qualified_name_of` 对 Go to Declaration 的目标读文件再算。
  - `FileEditor::reference`（editing.rs）：先看光标处是不是声明，不是就 `CodeIndex::go_to` 取第一个目标，都不行就 `copy_path::file_fqn(路径):行号`（照 `JavaVirtualFileQualifiedNameProvider`：从源码根算，没有源码根时项目相对路径）。动作 `editing::CopyReference`，Ctrl+Alt+Shift+C / ⌘⌥⇧C，提示用通知。
  - 编辑器右键 Copy / Paste Special 第一项；工作区处理 `FileEditorEvent::CopyPathReference` 时等 `reference` 算完再开弹窗，最后一行 `copy_path::reference_entry`。
  - 没做：重载方法的参数类型（要解析类型全名）、匿名类成员按父类命名、引用高亮；标签右键 / Project 视图的弹窗里没有这行；Find Action 只列有缩写的 keymap 动作，所以搜不到（下一步可以让 Find Action 列出全部 keymap 动作）。
  - 测试：`domain::copy_reference` 3 个、`index::reference` 2 个、`copy_path` 的 `file_fqn`；Linux Xvfb 实测声明、引用（companion 常量）、空行、构造函数属性和弹窗。
