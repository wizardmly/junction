---
id: ux-structure-visibility-icons
title: 体验：Structure 工具窗口和 File Structure 弹窗的可见性图标
features: Structure 工具窗口（Alt+7，macOS ⌘7，2026-12-08）；File Structure（Ctrl+F12）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-visibility-icons
pr: 466
claimed: 2026-12-10
files: src/domain/structure_order.rs, src/ui/structure_view.rs, src/ui/navigate.rs, src/ui/workspace/navigation.rs, src/index/service.rs
---

## 要做什么

IntelliJ 的结构树元素图标带可见性（`PsiTreeElementBase.getIcon` 要 `ICON_FLAG_VISIBILITY`，图标是 RowIcon：元素图标后面跟 public / protected / 包内 / private 小图标；Kotlin 的 `KotlinIconProvider.getVisibilityIcon`：internal 用包内图标，没写修饰词就是 public）。Junction 的 Structure 工具窗口和 File Structure 弹窗都没有。

- Kotlin / Java 的声明后面画可见性图标（复用 `as_icons::VISIBILITY_*`）；
- 顺带修 Java 接口成员、枚举常量没写修饰词时被当成包内可见（影响 By Visibility 排序、Non-public 过滤和继承成员）。

## 进度
