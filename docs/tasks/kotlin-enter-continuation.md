---
id: kotlin-enter-continuation
title: 回车缩进：二元运算、比较和中缀调用的续行和 Reformat Code 一致
features: §33
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-enter-continuation
pr: 825
claimed: 2026-12-27
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

IntelliJ 的回车缩进来自格式化器。现在编辑器里：

- Kotlin 的 `val x = a &&` 回车缩进 4，Reformat Code 是 8。
- `return a ==` 回车不缩进。
- `key to`、`a then` 这类中缀调用后回车不缩进。

改成和 Reformat Code 一致，`if (` / `while (` 条件里保持同一缩进。

## 进度

- 2026-12-27：完成，改动在 `vendor/gpui-base/src/input/base/state.rs`（标了 `Junction:`）：`binary_continues`、`ends_with_binary`，`goes_on` 认比较和中缀调用。测试 `test_enter_continues_a_binary_expression`。`vendor/gpui-base` 的全部测试里有 27 个 UI 用例在改动前后同样失败。
- 没做：`+` `-` 等算术运算符在 Kotlin 里回车和 Reformat 都续一级；按 IntelliJ 的二元表达式规则应该也是两级，但没有直接的测试数据，两处一起改之前要先确认。
