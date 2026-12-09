---
id: ux-completion-type-icons
title: 体验：补全里的类型用 Kotlin / 抽象类 / object / 注解等各自的图标
features: "代码补全"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-type-icons
pr: 441
claimed: 2026-12-09
files:
  - vendor/gpui-component/src/input/popovers/completion_menu.rs
  - src/ui/completion.rs
  - src/ui/project_view.rs
---

## 要做什么

Android Studio 补全列表里的类型图标和 Project 窗口一样分得很细：Kotlin 的类带 Kotlin 角标，抽象类、`object`、注解类、枚举、接口各有图标（IntelliJ 的 `KotlinIconProvider`，Java 类用 Java 的图标）。Junction 的补全里所有类都是同一个普通类图标，`object` 也画成类。

## 进度

- 2026-12-09：vendor 的 `CompletionKindIcons` 改成按整个 `CompletionItem` 取图标（以前只看 kind）。`ui/completion.rs` 在索引补全时（持锁的同一段里）给类、接口、枚举、构造函数候选用 `ProjectIndex::symbols_named` 找到声明（先按 owner 对上容器，找不到取第一个同名类型），用 Project 窗口的 `project_view::class_kind` 得到种类（普通 / 抽象 / 接口 / 枚举 / 注解 / object），连同声明文件是不是 Kotlin 存进 item 的 `data`（键 `junction_type_icon`）；`item_icon` 有这个就画 `project_view::class_icon`，否则照 kind。`ClassIcon` 改成 `pub(crate)` 并可序列化，`class_kind` / `class_icon` 改成 `pub(crate)`。Xvfb 实测 nowinandroid：`Nia` 里 NiaAppState 是 Kotlin 类图标，NiaIcons 是 object 图标，NiaDatabase 是 Kotlin 抽象类；`Abs` 里 kotlin.collections 的 AbstractMap 等是 Kotlin 抽象类，Java 的 AbstractBundle 是 Java 抽象类，AbsenceBehavior 是 Kotlin 枚举。
- 剩下：函数、属性也有 Kotlin 自己的图标（扩展函数、val / var），还没区分。
