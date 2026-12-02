---
id: sec39-theme-color-lists
title: Drawable 预览：颜色状态列表里的主题属性和框架的颜色状态列表
features: "§39"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec39-theme-color-lists
pr: 356
claimed: 2026-12-02
files:
  - src/domain/android_theme.rs
  - src/ui/file_editor/vector_preview.rs
---

## 要做什么

Drawable 预览里，颜色是颜色状态列表（`res/color/x.xml`）时取它的默认颜色，并且：

- 默认项的颜色是 `?attr/…` 时按应用主题解析；
- 框架自己的 `res/color/` 状态列表（`?android:attr/textColorSecondary` → `@android:color/secondary_text_material_light`）也能解析，这样最常见的 `?attr/colorControlNormal` 着色能画对；
- 项目自己的 `res/color/` 状态列表也一样。

## 进度

- 2026-12-02：
  - `domain::android_theme`：`color_list_default(list)` 取状态列表的默认项（`ColorStateList.getDefaultColor` 的选法），返回写着的颜色和透明度；`with_alpha(rgba, alpha)`；`framework_value(v)` 给框架资源里的引用加 `android:` 前缀（`framework_style` 也改用它）。`LibraryValues::default_color` 改用这两个函数。
  - `vector_preview.rs` 的 `Theme`：`color(value, depth)` 递归解析颜色：`?` 走主题，`#` 直接解析，`@android:` 查 SDK 平台的值或 `res/color` 文件（没有 SDK 时退回几个固定颜色），否则查项目（值或 `res/color` 文件）、再查库的值和状态列表；`color_list` 取默认项再递归解析颜色，透明度经 `plain` 解析（`?attr/primaryContentAlpha` → `@android:dimen/…` → 0.87）。`plain` 是原来的数值查找闭包挪进来的。`resource_lookups` 的两个闭包改成直接调用它们。
  - 测试：`android_theme::tests::picks_a_color_lists_default_item`；应用里实测：项目 `res/color/half_accent.xml`（默认项 `?android:attr/colorAccent`、alpha 0.5）画成半透明的青绿色，`?android:attr/textColorPrimary` 的描边按 0.87 的黑色画出（以前是兜底的 0x8a 黑）。
