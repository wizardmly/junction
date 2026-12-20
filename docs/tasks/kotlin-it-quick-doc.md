---
id: kotlin-it-quick-doc
title: Quick Documentation 里 Kotlin 隐式 it 照 K2 显示类型
features: [代码索引与跳转]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-it-quick-doc
pr: 708
claimed: 2026-12-20
files: [src/index/type_info.rs, src/index/service.rs]
---

## 要做什么

Kotlin lambda 里的隐式 `it` 上按 Ctrl+Q，Junction 找不到它（没有声明，局部变量解析不到，按名字在索引里也找不到）。IntelliJ K2 显示 `it: Int`（testData `editor/quickDoc/AtImplicitLambdaParameter.kt`、`AtImplicitLambdaParametEnd.kt`）。

## 进度

### 2026-12-20

- 认领。
- 做完。`index::type_info::kotlin_implicit_it`：光标处的词是 `it`、`special::classify` 认为它是某个没有参数的 lambda 的隐式参数时，返回 `it: Type`（类型用 `receiver_type` 在 `it` 后面探 `.x` 得到，同 Type Info），推断不出时返回 `it`。`index::service` 的 Quick Documentation 在局部变量解析之前先试它，位置写 `parameter · Kotlin · 文件`（同其他参数）。
- 测试 `renders_the_implicit_it_as_k2_quick_doc`（有显式参数的 lambda 里的 `it` 不算）；Linux Xvfb 实测 nowinandroid。
