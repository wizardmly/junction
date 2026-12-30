---
id: create-variable-from-usage
title: Kotlin 里对找不到的名字按 Alt+Enter 生成局部变量 / 参数 / 属性
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/create-variable-from-usage
pr:
claimed: 2026-12-30
files: [src/domain/create_function.rs, src/index/create_variable.rs, src/index/create_function.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

AS 里在找不到的变量名上 Alt+Enter 有 “Create local variable 'x'”、“Create parameter 'x'”、“Create property 'x'”（带接收者时是成员 / 扩展属性），Junction 只有函数版本（#885）。照 Kotlin 插件 `createFromUsage/createVariable` 的测试用例做。

## 进度
