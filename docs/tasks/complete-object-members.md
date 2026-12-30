---
id: complete-object-members
title: 嵌套 object 和枚举项的成员补全
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/complete-object-members
pr: 873
claimed: 2026-12-30
files: [src/infra/index_code_model.rs, src/index/nav.rs]
---

## 要做什么

语料复查发现两处 Kotlin 成员补全是空的或缺项：
- `Screen.Home.`（`object Home : Screen("home")`）不列出从 `Screen` 继承的 `route`；
- `import a.Size.Medium` 后的 `Medium.`、枚举内部的 `Small.` 什么都不列。

## 进度

- 2026-12-30：做完。`IndexCodeModel::members`：第一个类型是 `object` 时，经类型名访问的父类成员按实例成员给出（`object_value`）。`nav::member_receivers`：裸的枚举项名（导入的或在枚举里的）按枚举类型解析（`enum_of_entry`）。语料复查（tmp_completion STEP=25）MISSING 36 → 34，p99 13ms 不变。
