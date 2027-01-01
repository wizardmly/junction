---
id: java-field-initialize-in
title: Java 的 Introduce Field 浮层补上 “Initialize in”
features: 重构
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-field-initialize-in
pr: 931
claimed: 2027-01-01
files: [src/index/introduce.rs, src/domain/introduce_variable.rs, src/ui/file_editor.rs, src/ui/file_editor/in_place.rs, src/ui/introduce_dialog.rs, docs/FEATURES.md]
---

## 要做什么

照 IntelliJ 的 `IntroduceFieldPopupPanel`：浮层（和对话框）里的 “Initialize in:”
可选 current method / field declaration / constructor，哪些可选按初始值引用了什么决定；
`final` 按 `allowFinal` 的规则加。setUp 方法这一项这次不做。

## 进度

- 2027-01-01：做完。`domain::introduce_variable::InitializePlace` / `ConstructorSite` /
  `DefaultConstructor`，`introduce_field` 多一个 `place` 参数；`index::introduce::initialize_places`
  决定可选项、`constructor_site` 算构造函数里插哪。浮层在 `in_place.rs`（radio），对话框在
  `introduce_dialog.rs`，上次选择用 thread_local。单测 `initializes_a_field_elsewhere`；
  Xvfb 里切换三种并就地改名验证过。
  顺带修了：表达式在 `super(…)` 参数里时以前会把赋值写到 `super` 之前（编译不过）。
  剩下（未建任务）：测试类的 setUp 选项、可见性和 Declare final；表达式外面的多余括号没有一起去掉。
