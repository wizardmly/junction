---
id: ux-file-structure-inherited
title: 体验：File Structure 弹窗的 Inherited members 复选框（Ctrl+F12 再按一次）
features: File Structure（Ctrl+F12）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-file-structure-inherited
pr: 462
claimed: 2026-12-10
files: src/ui/navigate.rs, src/ui/workspace/navigation.rs, src/index/nav.rs, src/index/service.rs, src/settings.rs
---

## 要做什么

IntelliJ 的 File Structure 弹窗（`FileStructurePopup`）标题下面有一行工具条：左边是 `FileStructureNodeProvider` 的复选框
“Inherited members (Ctrl+F12)”（`InheritedMembersNodeProvider`，弹窗开着时再按 Ctrl+F12 也切换，选择记住），右边是齿轮。
勾上后每个类下面多出超类型里声明、这个类没声明的成员（Kotlin 的 `KotlinFirInheritedMembersNodeProvider`：`memberScope` 减去
`declaredMemberScope`，不含嵌套类），灰色显示（`NOT_USED_ELEMENT_ATTRIBUTES`），后面写 “→超类型名”。

## 进度

- 2026-12-10：做完。
  - `index::nav::inherited_members(index, path)`：文件里每个类型，沿 `Symbol::supers` 广度优先找超类型（`symbols_named` 里同语言族的第一个类型，最多 32 个），收它们 `container` 正好是那个类型的成员，按名字去掉这个类已声明的和更近的超类型已给出的，不含类型和构造函数。测试 `inherited_members_are_the_supertypes_undeclared_ones`。
  - `index::service::CodeIndex::inherited_members`：读超类型所在文件算 `member_texts` 和可见性，去掉 private，返回 `InheritedMember`。
  - `domain::structure_order::Node` 加 `inherited`；`ui/navigate.rs` 的 `reorder` 在复选框关着时去掉这些行；`render_structure_toolbar`（复选框 + 齿轮，齿轮从标题行挪到这里，和 IntelliJ 的 topPanel 一样）；`toggle_inherited`；弹窗里 Ctrl+F12（macOS ⌘F12）切换；继承的行标题灰色，`detail` 写 `→超类型`。
  - `settings.rs`：`structure_inherited`（默认关），键 `diff_structure_inherited`。
  - 没做：重载按名字比（同名不同参数的超类型方法会被当成已声明），Kotlin 的 Any / Java 的 Object 成员（库里没有它们的源码时找不到）。
