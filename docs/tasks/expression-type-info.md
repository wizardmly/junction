---
id: expression-type-info
title: View › Type Info（Ctrl+Shift+P，表达式类型）
features: [代码索引与跳转]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/expression-type-info
pr: 706
claimed: 2026-12-20
files: [src/index/type_info.rs, src/ui/file_editor/type_info.rs, src/ui/file_editor/fixes.rs, src/ui/file_editor.rs, src/ui/keymap.rs]
---

## 要做什么

Ctrl+Shift+P（View › Type Info）在 Junction 里没有实现。照 IntelliJ 的 `ShowExpressionTypeHandler`、`KotlinExpressionTypeProvider` 做：光标处的表达式（多个时先选），显示类型提示。

## 进度

### 2026-12-20

- 认领。
- 做完。`index::type_info`：`targets(lang, text, selection)` 在 `introduce::expressions_at`（Introduce Variable 的表达式列表）上按 `shouldShowType` 去掉常量、`this`、lambda；没有表达式、光标在不写类型的 Kotlin 声明名字上时给出这个声明（`property_declaration` 的初始值，for 循环变量 / lambda 参数记下循环体或 `->` 后的位置）。`type_of(lang, text, target, classes, receiver, is_function)` 依次试 `surround::expression_type`、`types::type_of`、接收者推断（`receiver(at, name)` 由 UI 在 `at` 处拼一个 `name.x` 交给 `nav::member_receivers`）；`is_function` 用索引分辨名字像类的函数（Composable），这种调用不走构造函数的猜法。
- UI：`ui::file_editor::type_info`（动作 `ExpressionTypeInfo`，Ctrl+Shift+P），提示框画在表达式开头上方（`range_to_bounds`），选区 / 文本 / 滚动变了就消失，Escape 关；多个表达式时用 `fixes.rs` 的弹窗，新加 `Choice::TypeInfo(label, type)`，标签生成抽成 `one_line_label` 和 Introduce Variable 共用。keymap 表 View 组加 Type Info（IntelliJ 的 action id `ExpressionTypeInfo`）。
- 测试 `lists_the_expressions_around_the_caret`、`types_what_the_declarations_show`。
- 剩下：推不出类型的表达式（Composable 调用应显示 Unit）现在不列；smart cast 的第二行；再按一次的详细信息；Java `var` 名字上的推断类型。
