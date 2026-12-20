---
id: function-call-type
title: Type Info / Quick Doc：函数调用按声明给出返回类型（含 Unit）
features: [代码索引与跳转]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/function-call-type
pr:
claimed: 2026-12-20
files: [src/index/type_info.rs, src/index/service.rs, src/ui/file_editor/type_info.rs]
---

## 要做什么

Type Info（Ctrl+Shift+P）在调用工程里的函数时（`NiaTopicTag(…)`、`load()`）显示 “Type is unknown”，局部变量 `val x = load()` 的 Quick Documentation 也推不出类型。IntelliJ 按函数声明的返回类型显示，块函数体没写返回类型时是 `Unit`。

## 进度

### 2026-12-20

- 认领。
