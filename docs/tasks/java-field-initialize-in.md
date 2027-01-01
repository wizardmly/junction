---
id: java-field-initialize-in
title: Java 的 Introduce Field 浮层补上 “Initialize in”
features: 重构
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-field-initialize-in
pr:
claimed: 2027-01-01
files: [src/index/introduce.rs, src/domain/introduce_variable.rs, src/ui/file_editor.rs, src/ui/file_editor/in_place.rs, src/ui/introduce_dialog.rs]
---

## 要做什么

照 IntelliJ 的 `IntroduceFieldPopupPanel`：浮层（和对话框）里的 “Initialize in:”
可选 current method / field declaration / constructor，哪些可选按初始值引用了什么决定；
`final` 按 `allowFinal` 的规则加。setUp 方法这一项这次不做。

## 进度
