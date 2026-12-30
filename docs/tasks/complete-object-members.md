---
id: complete-object-members
title: 嵌套 object 和枚举项的成员补全
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/complete-object-members
pr:
claimed: 2026-12-30
files: [src/infra/index_code_model.rs, src/index/nav.rs]
---

## 要做什么

语料复查发现两处 Kotlin 成员补全是空的或缺项：
- `Screen.Home.`（`object Home : Screen("home")`）不列出从 `Screen` 继承的 `route`；
- `import a.Size.Medium` 后的 `Medium.`、枚举内部的 `Small.` 什么都不列。

## 进度
