---
id: editor-unused-declarations
title: "没用到的局部变量、private 成员像 AS 一样置灰"
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/editor-unused-declarations
pr: 908
claimed: 2026-12-31
files: [src/index/unused_declarations.rs, src/index/mod.rs, src/ui/file_editor/unused.rs, src/ui/file_editor.rs, src/ui/file_editor/problems.rs, src/ui/file_editor/reference_colors.rs, src/ui/file_editor/fixes.rs, src/ui/file_editor/hover_fix.rs, src/domain/diagnostics.rs]
---

## 要做什么

AS 里 Kotlin / Java 中没用到的局部变量、private 函数 / 属性 / 字段 / 方法的名字置灰，算警告，悬停说明原因。
只做文件内看得全、不会误报的：带注解的（`@Preview`、`@Inject` 等）都不算。

## 进度

- 2026-12-31：做完。`index::unused_declarations` 用语法树找声明，名字在作用域里（注释除外的全部文字里按整词数）只出现一次才算没用，所以不会把用到的标灰，代价是同名的重载、遮蔽不标。`ui/file_editor/unused_imports.rs` 改名 `unused.rs`，import 和声明一起在后台算；`Origin::Unused` 拆成 `UnusedImport` / `UnusedDeclaration`；声明的修复是 `Choice::SafeDeleteUnused`（走现有 Safe Delete）。
- 坑：Kotlin `do { val x } while (x)` 的条件在语句块外，作用域要放到 `do_while_statement`。
- 剩下：private 类、没用到的参数、“assigned but never accessed”、Inspect Code 里列出这些。
