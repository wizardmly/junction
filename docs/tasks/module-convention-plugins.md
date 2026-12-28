---
id: module-convention-plugins
title: "约定插件里声明的模块依赖，和伴生对象成员的 import，跳转定义认得出"
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/module-convention-plugins
pr:
claimed: 2026-12-28
files: [src/domain/modules.rs, src/index/nav.rs]
---

## 要做什么

在 nowinandroid 上逐个名字试 Go to Declaration：`NewsFeedUiState.Success` 跳到了另一个模块的 `Result.Success`（`:core:ui` 是约定插件加的依赖，模块图不认识）；`import a.D.Companion.FORMAT` 跳不过去。

## 进度
