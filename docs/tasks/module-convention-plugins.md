---
id: module-convention-plugins
title: "约定插件里声明的模块依赖，和伴生对象成员的 import，跳转定义认得出"
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/module-convention-plugins
pr: 846
claimed: 2026-12-28
files: [src/domain/modules.rs, src/index/nav.rs]
---

## 要做什么

在 nowinandroid 上逐个名字试 Go to Declaration：`NewsFeedUiState.Success` 跳到了另一个模块的 `Result.Success`（`:core:ui` 是约定插件加的依赖，模块图不认识）；`import a.D.Companion.FORMAT` 跳不过去。

## 进度

2026-12-28：完成。`domain/modules.rs` 的 `convention_plugins`（插件 id → 依赖和它再应用的插件，id 用 `plugin_key` 归一）和 `plugin_dependencies`（按应用链传递）；`nav::definitions_until` 按包过滤时把 `…/Companion` 归到外层类。语料里原先跳不过去的项目内 import 都能跳了。剩下没做：版本目录里插件 id 和访问器名字差别较大（不只是 `.`、`-`、`_`）时对不上。
