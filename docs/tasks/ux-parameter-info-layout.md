---
id: ux-parameter-info-layout
title: 体验：Parameter Info 弹窗不超出编辑器、长参数换行、命名实参对不上的重载变灰
features: "Parameter Info"
status: claimed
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
