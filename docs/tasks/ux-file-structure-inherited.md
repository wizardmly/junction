---
id: ux-file-structure-inherited
title: 体验：File Structure 弹窗的 Inherited members 复选框（Ctrl+F12 再按一次）
features: File Structure（Ctrl+F12）
status: claimed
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
