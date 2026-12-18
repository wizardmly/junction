---
id: private-member-scope
title: private 成员的 Find Usages / Rename 范围按类算
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/private-member-scope
pr: 661
claimed: 2026-12-18
files: [src/index/service.rs, src/index/nav.rs, src/ui/file_editor/caret_usages.rs]
---

## 要做什么

#653 / #654 让 Kotlin / Java 的 `private` 声明只在声明它的文件里找用法、改名。IntelliJ 的使用范围更细：
类的 private 成员只在这个类里（Kotlin：声明它的类，伴生对象的成员算外面那个类；Java：最外层的类）。
同一个文件里另一个类的同名 `.count` 现在还会被列出、被改名。

## 进度

### 2026-12-18

- `service.rs`：`private_to_file` 换成 `private_scope(...) -> Option<(u32, u32)>`，返回声明文件里能用它的行范围；
  Find Usages 和 Rename 只留这个文件、这几行里的。
- `nav::private_lines(lang, symbols, lines, line, word)`：Kotlin 取包住声明的最内层类型（自己除外），是
  `companion object` 时取外面一层；Java 取最外层类型；不在类型里（顶层）时整个文件。
- `caret_usages.rs` 的 `same_symbol`：声明在本文件且是 private 时，用法高亮也只留这个范围。
- 测试：`private_members_are_used_in_their_class`（nav）、`same_name_other_symbols_are_left_out` 加了类外
  未解析接收者 `x.selected` 的情况。`cargo test` 1122 个全过，release 构建 11 个警告（没新增）。
- Linux Xvfb：Usages.kt 加 `fun k(m: Unknown) = m.count`，在 `private var count` 上 Alt+F7 只列声明和 3 处用法，
  光标停在上面时第 10 行也不再高亮。
- 没做：`protected`（子类）和 `internal`（模块）的使用范围。

