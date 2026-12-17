---
id: ux-values-lint-units
title: values 文件里的单位 Lint 提示（dimens、styles）
features: 19. Android 资源、M7 编辑器问题高亮
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-values-lint-units
pr: 624
claimed: 2026-12-17
files: src/domain/layout_inspections.rs, src/ui/file_editor/problems.rs
---

## 要做什么

接着 ux-layout-lint-units：`res/values*/` 里的 XML 也做 AS 的即时 Lint 单位检查：

- `<dimen>` 和样式 `<item name="android:…">` 的值用 px（0px、1px 除外）：PxUsage，修复 Replace with dp。
- `<item name="android:textSize">` 用 dp：SpUsage（Replace with sp）；小于 12sp：SmallSp。
- 认 `tools:ignore`（元素自己、`<style>`、`<resources>` 上），每条都有 Suppress: Add tools:ignore 修复。

## 进度

- 2026-12-17：做完。`src/domain/layout_inspections.rs`：`TAG` / `ATTR` 提到模块级，抽出 `attributes`、`ignores_of`；`units` 拆出 `unit_check(attr, start, value, …)`；新 `check_values(text)` 走同样的标签循环，`<dimen>` / `<item>` 的内容（去掉首尾空白）交给 `unit_check`（item 用 `name` 属性当属性名），再给每条加 Suppress。`src/ui/file_editor/problems.rs`：`in_values`，`update_inspections` 和 `layout_fixes` 对 values 文件走 `check_values`。新单测 `checks_units_in_values_files`。
