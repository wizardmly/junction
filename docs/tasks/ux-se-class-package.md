---
id: ux-se-class-package
title: Search Everywhere 的类结果显示包名，不显示文件路径
features: [Search Everywhere]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-se-class-package
pr:
claimed: 2026-12-08
files: [src/ui/search_everywhere.rs]
---

## 要做什么

IntelliJ 的 Search Everywhere 里，类结果名字后面的灰字是 `SearchEverywherePsiRenderer.getContainerTextForLeftComponent()`：类不是文件，用 `SymbolPresentationUtil.getSymbolContainerText()`，也就是包名（嵌套类是外层类的全名），右边是模块或库名（`ModuleRendererFactory`）。这里类结果后面显示的是整条文件路径 `core/model/src/main/kotlin/…/UserData.kt`，和 Files 组看起来一样。

## 进度
