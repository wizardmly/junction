---
id: ux-layout-lint-units
title: 布局 XML 的更多 Lint 即时提示：ContentDescription、SpUsage、SmallSp、PxUsage，认 tools:ignore
features: 19. Android 资源、M7 编辑器问题高亮
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-layout-lint-units
pr: 622
claimed: 2026-12-17
files: src/domain/layout_inspections.rs
---

## 要做什么

照 AS 在布局编辑器里即时显示的几个常见 Lint 检查：

- `ContentDescription`：`ImageView` / `ImageButton` 没有 `android:contentDescription` 时在标签名上警告 “Missing contentDescription attribute on image”，快速修复 “Set contentDescription”；写了空串时警告 “Empty contentDescription attribute on image”。`importantForAccessibility="no"` 不报。
- `SpUsage`：`android:textSize` 用 dp 时警告 “Should use "sp" instead of "dp" for text sizes”，修复 “Replace with sp”。
- `SmallSp`：`textSize` 小于 12sp 时警告 “Avoid using sizes smaller than 12sp: 10sp”。
- `PxUsage`：属性值用 px（0px、1px 除外）时警告 “Avoid using "px" as units; use "dp" instead”，修复 “Replace with dp”（textSize 改成 sp）。
- 这些和 HardcodedText 都认 `tools:ignore`（元素自己或祖先上的 `tools:ignore="HardcodedText,…"`、`all`）。

## 进度

- 2026-12-17：做完。`src/domain/layout_inspections.rs`：开标签栈改成 `(tag, ignores)`，`lint(issue)` 看自己和祖先的 `tools:ignore`；`value_of` 取引号里的值；`units` 做 SpUsage / SmallSp / PxUsage（修复只换单位）；ContentDescription 复用 `insert_attribute`，标题改成 “Set contentDescription”。空 `contentDescription` 的警告画在属性名上（值是空的，画不出线）。新单测 `checks_images_and_units_as_lint_does`、`keeps_quiet_where_tools_ignore_says`。
- 剩下：values 文件里的单位检查（dimens.xml、styles.xml 的 `<item name="android:textSize">`）。
