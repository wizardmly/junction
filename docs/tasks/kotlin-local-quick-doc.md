---
id: kotlin-local-quick-doc
title: Quick Documentation 里 Kotlin 局部变量 / 循环变量照 K2 显示类型
features: [代码索引与跳转]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-local-quick-doc
pr: 707
claimed: 2026-12-20
files: [src/index/type_info.rs, src/index/service.rs, src/ui/file_editor/type_info.rs]
---

## 要做什么

Kotlin 的局部变量、for 循环变量、lambda 参数上按 Ctrl+Q，Junction 显示的是声明所在的源码（`followableTopic in topics`、`val x = …`），没有类型。IntelliJ K2 显示 `local val v: Type` / `local var v: Type` 和 `name: Type`（testData `plugins/kotlin/idea/tests/testData/editor/quickDoc/misc/locals`），类型没写时推断。

## 进度

### 2026-12-20

- 认领。
- 做完。`index::type_info::kotlin_local_definition` 把 Kotlin 的 `property_declaration` 渲染成 `local val|var name[: Type]`（关键字取 `binding_pattern_kind`），`for_statement` / `lambda_parameters` 里的变量渲染成 `name[: Type]`；没写类型时用 Type Info 的 `declaration` + `type_of` 推断。函数参数等别的返回 None，仍用原来的 `quick_doc::binding`。
- `index::service::binding_doc` 现在带上索引和工程根目录，Kotlin 时调它（类文本按 `symbols_named` 读，接收者用 `type_info::receiver_type`）；Type Info 的 UI 也改用 `type_info::receiver_type` / `type_info::is_function`，不再各写一份。
- 测试 `renders_kotlin_locals_as_k2_quick_doc`；Linux Xvfb 实测 nowinandroid NewsResourceCard.kt：循环变量 `followableTopic: FollowableTopic`、`local val contentDescription`（右边是库函数 `stringResource`，没有库源码推断不出 String）。
- 剩下：隐式 `it` 的 Quick Documentation（IntelliJ 显示 `it: Int`）。
