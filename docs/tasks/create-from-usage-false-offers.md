---
id: create-from-usage-false-offers
title: Alt+Enter Create… 在能解析的名字上误报
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/create-from-usage-false-offers
pr: 888
claimed: 2026-12-30
files: [src/index/create_function.rs, src/index/create_variable.rs, src/index/create_class.rs]
---

## 要做什么

#885–#887 的三个 “Create…” 功能在缺库（没配 SDK、生成代码）时会对其实能解析的名字给出建议。用 nowinandroid 全部 Kotlin 文件扫一遍，把误报降下来。

## 进度

- 2026-12-30：nowinandroid 全部 Kotlin 名字扫一遍，误报 894 → 7；注入的真缺失名字仍有约 74% 能给建议（其余在继承 Activity / Application 的类里，扫描环境没有 Android SDK）。关键函数 `create_function::{is_the_class, receivers_known, lambdas_known, is_from_proto, member_taken}`。
- 剩下的类型推断问题（可单开任务）：在 `Flow<T>` 的扩展函数里直接写 `combine(other) { a, b -> }`，`a` 被推成 `other` 的元素类型（应是 `this` 的），见 nowinandroid `GetSearchContentsUseCase.kt`；`metricsHolder.state` 选错了同名的 `Holder`。
