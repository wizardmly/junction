---
id: sec39-library-theme-attrs
title: Drawable 预览：主题属性读库（AAR）里的主题和值
features: 第 39 节、第 32 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec39-library-theme-attrs
pr: https://github.com/wizardmly/junction/pull/353
claimed: 2026-12-02
files: src/domain/android_theme.rs, src/ui/file_editor/vector_preview.rs, src/index/libraries.rs
---

## 要做什么

FEATURES.md 第 39 节 ⬜ 行 “库和框架主题（MaterialComponents 等）里的属性值”：应用主题的 parent 是库里的主题（`Theme.MaterialComponents.DayNight` 等）时，`?attr/colorPrimary` 沿 parent 进到库的 values.xml 里找，值引用的 `@color/…`、`@dimen/…` 也从库里解析。框架主题（`android:Theme.*`）不在这次范围。

## 进度

- 2026-12-02：
  - AAR 里 `res/values/values.xml` 是库所有 values 合并后的结果（样式、颜色、尺寸都在），读它就够；`index::libraries::aar_values`（和 `aar_manifest` 共用 `aar_text`，按 AAR 路径和条目缓存）。
  - `domain::android_theme::LibraryValues`：`add` 解析样式（复用 `parse_styles`）和 `color` / `dimen` / `integer` / `bool` / `fraction` / `string` / `<item type=…>`，先加入的库优先；`resolve` 沿 `@type/name` 引用解析，库里没有时返回 None。
  - `vector_preview.rs` 的 `Theme`：`style` 先找工程，再找库；`library()` 第一次用到时读所有 AAR。`resource_lookups` 多一个参数 `libraries`（`index.external.libraries` 的 `aar`），颜色和值的查找在工程资源找不到时回退到库。
  - 测试：`android_theme::tests::goes_on_into_a_library_theme`。实机用 material 1.12.0 GitHub 源码里的 themes.xml、themes_base.xml、colors.xml 拼成 values.xml、加一个空 classes.jar 打成 AAR，放进 Gradle 缓存测的（google maven 在这里访问不了）。
  - 没做：框架主题（`android:Theme.*`）、库里 `res/color/` 的颜色状态列表（M3 的 `colorPrimary` 指向它们），记在 FEATURES 第 39 节。
