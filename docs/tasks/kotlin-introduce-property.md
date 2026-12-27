---
id: kotlin-introduce-property
title: Kotlin 的 Introduce Property（Ctrl+Alt+F）
features: 重构
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-introduce-property
pr: 827
claimed: 2026-12-27
files: src/index/introduce_property.rs, src/domain/introduce_variable.rs, src/ui/file_editor.rs, src/ui/file_editor/in_place.rs
---

## 要做什么

Kotlin 文件里 Ctrl+Alt+F 现在只提示 “Introduce Field works in Java files”。照 IntelliJ 的 `KotlinIntroducePropertyHandler`：把表达式抽成类里（或文件顶层）的 `private val`，可选带初始值、带 getter、`by lazy` 三种写法，就地改名。

## 进度

- 2026-12-27：做完。`index::introduce_property::property` 定目标类 / 文件、检查表达式只读到属性看得见的东西、找出现处；`domain::introduce_variable::introduce_property` 按三种写法生成；浮层复用就地引入（`InPlaceIntroduce::kinds`）。测试照 IntelliJ `introduceProperty` 的用例；Xvfb 实测初始值 / getter / lazy 切换和改名。顺带按 `KotlinNameSuggester` 改了 Kotlin 起名：按类型起名、重名从 1 编号。
- 没做：选目标代码块的弹窗、分支代码块整体抽取、扩展函数里的隐式接收者成员。
