---
id: ux-parameter-info-layout
title: 体验：Parameter Info 弹窗不超出编辑器、长参数换行、命名实参对不上的重载变灰
features: "Parameter Info"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-parameter-info-layout
pr: 457
claimed: 2026-12-09
files:
  - src/ui/file_editor/parameter_info.rs
  - src/domain/parameter_info.rs
---

## 要做什么

nowinandroid `ForYouScreen.kt` 里对 `ForYouScreen(isSyncing = …, onboardingUiState = …,` 按 Ctrl+P：

- 弹窗一行一个重载、不换行，长的重载比窗口还宽：被挪到左边盖住工具窗口，右边仍被切掉（`onNewsResourcesCheckedChanged: (Strin`）。IntelliJ 的弹窗在编辑器里、长参数列表换行。
- 弹窗位置按估算的高度往上放，换行后会盖住调用那一行。
- 写了 `isSyncing = ` 这样的命名实参，没有这个参数的重载（`ForYouScreen(onTopicClick, modifier, viewModel)`）没有变灰；IntelliJ 会把它画成灰色。

## 进度

- 2026-12-09：做完。
  - `ui/file_editor/parameter_info.rs::render_parameter_info`：弹窗 `max_w` 是编辑器输入区宽度减 16px（至少 240px）；每行 `flex_wrap`，每个参数和它的逗号放在一个 `h_flex` 里一起换行；`anchored().anchor(BottomLeft)` 放在 `(` 上方 2px，不再用 `20px × 行数` 估算高度。
  - `domain::parameter_info::names_fit(params, args)`：调用里写出的每个命名实参都能在参数里找到。界面上 `fits` = 原来的个数检查 && `names_fit`（实参取 `arguments(text, open)` 原文），变灰和选文档都用它；`takes_arguments` 里原来的同一段改成调它。
  - 测试 `an_overload_without_a_named_argument_does_not_fit`。Xvfb 实测：第一个重载变灰，第二个（`internal fun ForYouScreen(...)`）换成三行显示在编辑器里，`feedState: NewsFeedUiState` 加粗。
