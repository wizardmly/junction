---
id: sec39-framework-theme-attrs
title: Drawable 预览：框架主题（android:Theme.*）里的属性值
features: 第 39 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec39-framework-theme-attrs
pr: https://github.com/wizardmly/junction/pull/355
claimed: 2026-12-02
files: src/domain/android_theme.rs, src/ui/file_editor/vector_preview.rs
---

## 要做什么

FEATURES.md 第 39 节 ⬜ 行：主题的 parent 链走到框架主题（`@android:style/Theme.Material.Light`，或库主题最后的 `android:Theme.Light`）时，接着在 SDK 平台的 `data/res` 里找，`?android:attr/colorAccent` 等能画出框架主题给的颜色。

## 进度

- 2026-12-02：
  - 框架资源表已有（`CodeIndex::framework_table`，`infra::resource_scanner::FrameworkRes` 扫 SDK 平台 `data/res` 的默认 values 和文件资源，路径是绝对路径）。
  - `domain::android_theme::framework_style`：把框架样式的 parent、item 名和值改成 app 看到的写法（加 `android:` 前缀）。测试 `goes_on_into_a_framework_theme`。
  - `vector_preview.rs` 的 `Theme`：`style("android:X")` 到框架表里找 `X` 的声明、读文件解析；`framework_value` 解析 `@android:kind/name`（`ResourceTable::value` 跟随框架内部引用）。`resource_lookups` 多一个参数 `framework`；颜色和值的查找先试框架。
  - 实机用 AOSP 源码造了一个假的 SDK 平台目录测的（这里没有 Android SDK）。
  - 没做：选择器里颜色是 `?attr/…` 的项、框架 `res/color/` 的颜色状态列表（如 `?android:attr/textColorPrimary`）。
