---
id: sec39-library-color-lists
title: Drawable 预览：库里 res/color 的颜色状态列表
features: 第 39 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec39-library-color-lists
pr: https://github.com/wizardmly/junction/pull/354
claimed: 2026-12-02
files: src/domain/android_theme.rs, src/ui/file_editor/vector_preview.rs, src/index/libraries.rs
---

## 要做什么

#353 的后续：主题属性解析到库里 `res/color/` 下的颜色状态列表（如 Material 3 的 `android:textColorSecondary` → `@color/m3_default_color_secondary_text`）时，照 `ColorStateList.getDefaultColor` 取默认项的颜色，带上 `android:alpha`。

## 进度

- 2026-12-02：
  - 先查了 Material 3：`colorPrimary` 等指向 tokens.xml 里的 `<color>`（`m3_sys_color_light_primary` → `m3_ref_palette_primary40` → #6750A4），#353 已能解析；真正落到 `res/color/` 选择器的是文字颜色（`android:textColorPrimary` / `textColorSecondary` → `m3_default_color_*_text`）。
  - `index::libraries::aar_color_lists`：列出 AAR 里 `res/color/*.xml`（只取默认配置）。
  - `LibraryValues::add_color_list`、`default_color`：`resolve` 遇到 values 里没有的 `@color/x` 时找选择器，按 `ColorStateList.getDefaultColor` 取项，`android:alpha`（或 `app:alpha`）可以是引用，结果写成 `#AARRGGBB`。
  - 测试在 `android_theme::tests::goes_on_into_a_library_theme`。
  - 没做：选择器项的颜色是 `?attr/…`（需要把主题传进来）、框架主题。
