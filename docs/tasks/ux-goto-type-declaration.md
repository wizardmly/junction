---
id: ux-goto-type-declaration
title: Go to Type Declaration（Ctrl+Shift+B）
features: 编辑器右键菜单 / 导航
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-goto-type-declaration
pr: 470
claimed: 2026-12-10
files: src/index/type_declaration.rs（新）, src/index/service.rs, src/index/mod.rs（一行）, src/ui/file_editor/implementations.rs, src/ui/file_editor.rs（注册、右键菜单 Go To 一行）, src/ui/keymap.rs, src/ui/workspace/search.rs, src/ui/dialogs/about.rs
---

## 要做什么

照 IntelliJ 的 GotoTypeDeclarationAction（Kotlin：KotlinTypeDeclarationProvider）补上 Navigate › Type Declaration：

- 快捷键 Ctrl+Shift+B（macOS ⇧⌘B），编辑器右键菜单 Go To、Keymap、Find Action 里都有。
- 光标在变量、参数、属性、字段、函数（声明或用处）上：跳到它的类型（函数是返回类型）的声明；`Flow<List<News>>` 跳 `Flow`（最外层）。
- 光标在类上就是类自己；枚举常量是它的枚举类。
- 没写类型时，看初始化是不是构造调用（`val repo = Repo()`、`var repo = new Repo<>()`）。
- 找不到时什么都不做（和 IntelliJ 一样）；多个时弹 “Choose Type” 列表。

## 进度

- 2026-12-10：做完。
  - `src/index/type_declaration.rs`（新）：`declared_type_at(lang, text, name_range)` 只看文字：Kotlin 等写在名字后的 `: Type`（跳过注解、`suspend`；函数先跳过参数列表；函数类型 `(A) -> B` 不算），Java 写在名字前的类型（跳过 `[]`、`...`、泛型；`var` / `void` / 基本类型不算），都没有时看 `= Repo(` / `= new Repo<>(`。返回最外层类型名最后一段的偏移。测试 `kotlin_types_after_the_name`、`java_types_before_the_name`。
  - `src/index/service.rs` `CodeIndex::type_declaration`：先用 `go_to` 找到声明（光标就在声明上时用当前文本），声明是类型就返回它自己，是枚举常量就返回它的枚举；否则在声明所在文件里对类型名做 `nav::definitions`，这样同名类按那个文件的 import 认。
  - `src/ui/file_editor/implementations.rs` `goto_type_declaration`：有目标时发 `ChooseTargets`（标题 “Choose Type”，一个时直接跳）。
  - 动作 `file_editor::GotoTypeDeclaration`，Ctrl+Shift+B / ⇧⌘B（`secondary-shift-b`）；右键菜单 Go To 第三项；Keymap Navigate 下 “Type Declaration”（IntelliJ id GotoTypeDeclaration）；Find Action “Go to Type Declaration”；Help › Keyboard Shortcuts。
  - Xvfb 实测（nowinandroid）：OfflineFirstNewsRepository.kt 第 58 行 `newsResourceDao` 用处跳到 NewsResourceDao.kt 第 35 行；第 59 行参数 `query` 的用处、NewsRepository.kt 第 45 行参数声明 `query` 都跳到 `data class NewsResourceQuery`；右键 Go To 显示 “Type Declaration  Ctrl+Shift+B”。
  - 剩下：类型要推断才知道时（`val x = repo.load()`，没写类型）不跳，可接 `types::type_of`；lambda 的 `it`、扩展函数的 `this` 没做。
