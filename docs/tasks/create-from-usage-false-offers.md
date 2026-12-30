---
id: create-from-usage-false-offers
title: Alt+Enter Create… 在能解析的名字上误报
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/create-from-usage-false-offers
pr:
claimed: 2026-12-30
files: [src/index/create_function.rs, src/index/create_variable.rs, src/index/create_class.rs]
---

## 要做什么

#885–#887 的三个 “Create…” 功能在缺库（没配 SDK、生成代码）时会对其实能解析的名字给出建议。用 nowinandroid 全部 Kotlin 文件扫一遍，把误报降下来。

## 进度
